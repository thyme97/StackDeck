//! 配置文件变更监听（P2，独创：外部改动审计）——notify 6 看护已知配置文件。
//!
//! - 目标：catalog 各服务 configs（存在的文件/目录）+ /etc/hosts，启动时收集
//! - 防抖：同路径 2s 内的连续事件只记一条
//! - 外部改动写入事件时间线（source=watch），总览「最近动态」可见
//! - settings.watchConfigChanges（默认开）总开关，看护线程每轮从盘上读

use notify::{RecommendedWatcher, Watcher};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::catalog::SERVICES;

/// 收集看护目标（纯函数）：服务 configs 展开为存在路径 + /etc/hosts，去重
pub fn collect_watch_targets(home: &str) -> Vec<String> {
    let mut out = vec![crate::util::platform::hosts_path().display().to_string()];
    for def in SERVICES {
        for pat in def.configs {
            let expanded = crate::util::expand_home(pat).replace('~', home);
            if expanded.contains('*') {
                if let Ok(entries) = glob::glob(&expanded) {
                    for e in entries.flatten().take(8) {
                        push_unique(&mut out, e.to_string_lossy().as_ref());
                    }
                }
            } else if std::path::Path::new(&expanded).exists() {
                push_unique(&mut out, &expanded);
            }
        }
    }
    out
}

fn push_unique(out: &mut Vec<String>, p: &str) {
    if !out.iter().any(|x| x == p) {
        out.push(p.to_string());
    }
}

/// 事件是否值得记录（纯函数）：Modify/Create/Rename 命中且路径在名单内
pub fn event_matches(kind: &str, path: &str, targets: &HashSet<String>) -> bool {
    matches!(kind, "Modify" | "Create" | "Rename") && targets.contains(path)
}

/// 看护主循环（阻塞，供 lib.rs spawn）：
/// notify 事件 → mpsc → 防抖表过滤 → record_service_event(source=watch)
pub fn watch_loop(app_handle: tauri::AppHandle) -> ! {
    use notify::EventKind as K;
    let dir = crate::projects::app_data_dir(&app_handle);
    let home = dirs::home_dir()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    let targets: HashSet<String> = collect_watch_targets(&home).into_iter().collect();

    let (tx, rx) = mpsc::channel::<notify::Event>();
    let mut watcher: Option<RecommendedWatcher> = notify::recommended_watcher(move |res| {
        if let Ok(ev) = res {
            let _ = tx.send(ev);
        }
    })
    .ok();

    if let Some(w) = watcher.as_mut() {
        for t in &targets {
            // 目录递归看护，文件单点；失败静默（权限等）
            let _ = w.watch(std::path::Path::new(t), notify::RecursiveMode::Recursive);
        }
    }

    let mut last_seen: HashMap<String, Instant> = HashMap::new();
    loop {
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(ev) => {
                // 总开关每轮事件时读盘
                let settings: crate::settings::Settings =
                    std::fs::read_to_string(dir.join("settings.json"))
                        .ok()
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default();
                if !settings.watch_config_changes {
                    continue;
                }
                let kind = match ev.kind {
                    K::Modify(_) => "Modify",
                    K::Create(_) => "Create",
                    K::Remove(_) => "Remove",
                    K::Other => "Other",
                    K::Any => "Any",
                    K::Access(_) => "Access",
                };
                for path in ev.paths {
                    let p = path.to_string_lossy().into_owned();
                    if !event_matches(kind, &p, &targets) {
                        continue;
                    }
                    // 防抖：同路径 2s
                    if last_seen
                        .get(&p)
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
                    {
                        continue;
                    }
                    last_seen.insert(p.clone(), Instant::now());
                    // 归属服务：目标路径反查 catalog id
                    let svc = SERVICES
                        .iter()
                        .find(|d| {
                            d.configs.iter().any(|c| {
                                crate::util::expand_home(c).replace('~', &home) == p
                                    || p.starts_with(&expand_dir(c, &home))
                            })
                        })
                        .map(|d| d.id.to_string())
                        .unwrap_or_else(|| "hosts".into());
                    crate::settings::record_service_event(
                        &dir,
                        &svc,
                        &format!("配置变更 {}", short_path(&p)),
                        "watch",
                        true,
                    );
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // 周期性唤醒：仅为了读最新开关状态（上面事件驱动路径已检查）
            }
            Err(_) => {
                // 通道断开（watcher 被回收）：事件流不可恢复，低频等待进程退出
                std::thread::sleep(Duration::from_secs(60));
            }
        }
    }
}

fn expand_dir(pattern: &str, home: &str) -> String {
    let e = crate::util::expand_home(pattern).replace('~', home);
    if e.ends_with('/') {
        e
    } else {
        format!("{e}/")
    }
}

fn short_path(p: &str) -> String {
    p.rsplit('/').next().unwrap_or(p).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn test_collect_watch_targets_includes_hosts_and_existing() {
        let home = dirs::home_dir()
            .map(|h| h.to_string_lossy().into_owned())
            .unwrap_or_default();
        let targets = collect_watch_targets(&home);
        assert!(targets.contains(&crate::util::platform::hosts_path().display().to_string()));
        // 本机存在的配置进名单（my.cnf / redis.conf 至少其一）
        assert!(
            targets
                .iter()
                .any(|t| t.ends_with("my.cnf") || t.ends_with("redis.conf")),
            "{targets:?}"
        );
        // 去重
        let unique: HashSet<&String> = targets.iter().collect();
        assert_eq!(unique.len(), targets.len());
    }

    /// W2b per-OS：Windows 上候选路径（scoop 布局/MSI 布局）未装服务时全部过滤 → 只剩 hosts；
    /// 装了 scoop 服务则命中 ~/scoop/apps/... —— 两种状态都不应出现 mac 路径残留
    #[test]
    #[cfg(windows)]
    fn test_collect_watch_targets_windows_layouts() {
        let home = dirs::home_dir()
            .map(|h| h.to_string_lossy().into_owned())
            .unwrap_or_default();
        let targets = collect_watch_targets(&home);
        assert!(targets.contains(&crate::util::platform::hosts_path().display().to_string()));
        assert!(
            targets
                .iter()
                .all(|t| t.ends_with("hosts") || t.contains("scoop") || t.ends_with(".npmrc")),
            "{targets:?}"
        );
        // 去重
        let unique: HashSet<&String> = targets.iter().collect();
        assert_eq!(unique.len(), targets.len());
    }

    #[test]
    fn test_event_matches() {
        let set: HashSet<String> = ["/opt/homebrew/etc/redis.conf".to_string()].into();
        assert!(event_matches(
            "Modify",
            "/opt/homebrew/etc/redis.conf",
            &set
        ));
        assert!(event_matches(
            "Create",
            "/opt/homebrew/etc/redis.conf",
            &set
        ));
        assert!(!event_matches(
            "Access",
            "/opt/homebrew/etc/redis.conf",
            &set
        ));
        assert!(!event_matches("Modify", "/tmp/other.conf", &set));
    }
}

/// 当前看护目标（设置页展示）
#[tauri::command]
pub fn watch_targets() -> Vec<String> {
    let home = dirs::home_dir()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    collect_watch_targets(&home)
}
