//! 端口监听变更事件流（F6，独创）：后端 30s 线程对 scan_listening 快照 diff，
//! 端口新增/消失记入事件时间线（复用 record_service_event，service="ports"）。
//! 同端口 10 分钟内不重复记录（去抖），首次运行只建基线不记事件。

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// 快照 diff（纯函数）：返回 (新增端口, 消失端口)
pub fn diff_ports(
    old: &HashMap<u16, (String, u32)>,
    new: &HashMap<u16, (String, u32)>,
) -> (Vec<u16>, Vec<u16>) {
    let added: Vec<u16> = new
        .keys()
        .filter(|p| !old.contains_key(p))
        .copied()
        .collect();
    let removed: Vec<u16> = old
        .keys()
        .filter(|p| !new.contains_key(p))
        .copied()
        .collect();
    (added, removed)
}

/// 最近通知去抖窗口
const DEDUP: Duration = Duration::from_secs(600);

pub fn spawn_watcher() {
    std::thread::spawn(|| {
        let mut last: HashMap<u16, (String, u32)>;
        // 首扫：建基线（避免每次启动都灌一屏事件）
        loop {
            last = crate::services::scan_listening();
            if !last.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_secs(5));
        }
        let dir = crate::mcp_data_dir();
        let mut last_notified: HashMap<u16, Instant> = HashMap::new();
        loop {
            std::thread::sleep(Duration::from_secs(30));
            let cur = crate::services::scan_listening();
            if cur.is_empty() {
                continue; // lsof 异常空结果不当代 diff
            }
            let (added, removed) = diff_ports(&last, &cur);
            for p in added {
                if last_notified.get(&p).is_some_and(|t| t.elapsed() < DEDUP) {
                    continue;
                }
                last_notified.insert(p, Instant::now());
                let who = cur
                    .get(&p)
                    .map(|(cmd, pid)| format!("{} (pid {})", cmd, pid))
                    .unwrap_or_default();
                crate::settings::record_service_event(
                    &dir,
                    "ports",
                    &format!("listen +{p} {who}"),
                    "port_watch",
                    true,
                );
            }
            for p in removed {
                if last_notified.get(&p).is_some_and(|t| t.elapsed() < DEDUP) {
                    continue;
                }
                last_notified.insert(p, Instant::now());
                crate::settings::record_service_event(
                    &dir,
                    "ports",
                    &format!("listen -{p}"),
                    "port_watch",
                    true,
                );
            }
            last = cur;
            if last_notified.len() > 512 {
                last_notified.clear();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(pairs: &[(u16, &str, u32)]) -> HashMap<u16, (String, u32)> {
        pairs
            .iter()
            .map(|(p, c, pid)| (*p, (c.to_string(), *pid)))
            .collect()
    }

    #[test]
    fn test_diff_ports() {
        let old = m(&[
            (80, "nginx", 100),
            (3000, "node", 200),
            (5432, "postgres", 300),
        ]);
        let new = m(&[
            (80, "nginx", 100),
            (3306, "mysqld", 400),
            (5432, "postgres", 300),
        ]);
        let (added, removed) = diff_ports(&old, &new);
        assert_eq!(added, vec![3306]);
        assert_eq!(removed, vec![3000]);
        // 无变化
        let (a, r) = diff_ports(&new, &new);
        assert!(a.is_empty() && r.is_empty());
        // 空 → 有
        let (a, r) = diff_ports(&HashMap::new(), &new);
        assert_eq!(a.len(), 3);
        assert!(r.is_empty());
    }
}
