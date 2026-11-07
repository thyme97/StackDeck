//! Homebrew 维护（P2，FlyEnv 清理工具 / brew 生态）：
//! - outdated：`brew outdated --json=v2` → 可升级列表
//! - upgrade：`brew upgrade <names...>`（阻塞执行，返回完整输出）
//! - cleanup：`brew cleanup -n` 预估可回收空间（解析 "Would remove" 行）→ `brew cleanup` 执行
//!
//! 均为只读或用户显式触发的常规 brew 操作，不做任何 force/危险 flag。

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutdatedFormula {
    pub name: String,
    pub installed: String,
    pub current: String,
}

fn brew() -> Result<String, String> {
    crate::util::brew_path()
        .map(|p| p.to_string_lossy().into_owned())
        .ok_or_else(|| "未找到 Homebrew".to_string())
}

fn run(args: &[&str]) -> Result<String, String> {
    let bp = brew()?;
    let out = std::process::Command::new(&bp)
        .args(args)
        .output()
        .map_err(|e| format!("brew 执行失败: {e}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if out.status.success() {
        Ok(text)
    } else {
        let t = text.trim();
        Err(if t.is_empty() {
            "命令执行失败".into()
        } else {
            t.to_string()
        })
    }
}

/// 解析 `brew outdated --json=v2`（纯函数）
pub fn parse_outdated(text: &str) -> Vec<OutdatedFormula> {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.get("formulas").cloned())
        .and_then(|f| serde_json::from_value::<Vec<serde_json::Value>>(f).ok())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| {
            let name = f.get("name")?.as_str()?.to_string();
            let installed = f
                .get("installed_versions")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|s| s.as_str())
                .unwrap_or("?")
                .to_string();
            let current = f
                .get("current_version")
                .and_then(|v| v.as_str())
                .unwrap_or("?")
                .to_string();
            Some(OutdatedFormula {
                name,
                installed,
                current,
            })
        })
        .collect()
}

/// 可升级列表
pub fn outdated() -> Result<Vec<OutdatedFormula>, String> {
    let text = run(&["outdated", "--json=v2"])?;
    Ok(parse_outdated(&text))
}

/// 升级指定 formula（阻塞执行；空列表 = 全部升级）
pub fn upgrade(names: &[String]) -> Result<String, String> {
    if names.is_empty() {
        run(&["upgrade"]).map(|s| s.trim().to_string())
    } else {
        let owned: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let mut args = vec!["upgrade"];
        args.extend(owned);
        run(&args).map(|s| s.trim().to_string())
    }
}

/// 从 `brew cleanup -n` 输出解析可回收空间（纯函数）
/// 典型行：`Would remove: /opt/homebrew/Cellar/redis/7.2.4 (10.2 MB)` 或无大小路径行
pub fn parse_cleanup(text: &str) -> (Vec<String>, f64) {
    let mut items = vec![];
    let mut total = 0.0f64;
    for line in text.lines() {
        let l = line.trim();
        let Some(rest) = l.strip_prefix("Would remove:").or_else(|| {
            if l.starts_with("/opt/homebrew") || l.starts_with("/usr/local") {
                Some(l)
            } else {
                None
            }
        }) else {
            continue;
        };
        let (path, size_mb) = extract_size(rest.trim());
        if !path.is_empty() {
            items.push(path);
            total += size_mb;
        }
    }
    (items, total)
}

/// 提取行尾 "(10.2 MB)" 尺寸并归一为 MB
fn extract_size(s: &str) -> (String, f64) {
    if let (Some(open), Some(close)) = (s.rfind('('), s.rfind(')')) {
        if open < close {
            let inner = &s[open + 1..close];
            let mut it = inner.split_whitespace();
            let (Some(num), Some(unit)) = (it.next(), it.next()) else {
                return (s.trim().to_string(), 0.0);
            };
            if let Ok(n) = num.parse::<f64>() {
                let mb = match unit.to_uppercase().as_str() {
                    "GB" | "GIB" => n * 1024.0,
                    "KB" | "KIB" => n / 1024.0,
                    "B" => n / 1024.0 / 1024.0,
                    _ => n, // MB / MIB
                };
                return (s[..open].trim().to_string(), mb);
            }
        }
    }
    (s.trim().to_string(), 0.0)
}

/// 预估清理：返回 (路径列表, 总 MB)
pub fn cleanup_dry() -> Result<(Vec<String>, f64), String> {
    let text = run(&["cleanup", "-n"])?;
    Ok(parse_cleanup(&text))
}

/// 执行清理
pub fn cleanup_run() -> Result<String, String> {
    run(&["cleanup"]).map(|s| s.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_outdated() {
        let json = r#"{"formulas":[{"name":"redis","installed_versions":["7.2.4"],"current_version":"7.4.1"},{"name":"sqlite","installed_versions":["3.45.0"],"current_version":"3.46.0"}],"casks":[]}"#;
        let list = parse_outdated(json);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "redis");
        assert_eq!(list[0].installed, "7.2.4");
        assert_eq!(list[0].current, "7.4.1");
        assert!(parse_outdated("garbage").is_empty());
    }

    #[test]
    fn test_parse_cleanup() {
        let text = "Would remove: /opt/homebrew/Cellar/redis/7.2.4 (10.2 MB)\nWould remove: /opt/homebrew/Cellar/old/1.0 (512 KB)\n/opt/homebrew/var/log/x.log\nWould remove: /opt/homebrew/Cellar/nosize/2.0\n";
        let (items, mb) = parse_cleanup(text);
        assert_eq!(items.len(), 4);
        assert!(items[0].contains("redis/7.2.4"));
        assert!((mb - (10.2 + 0.5)).abs() < 0.01, "{mb}");
    }

    #[test]
    fn test_extract_size_units() {
        assert_eq!(extract_size("p (1 GB)").1, 1024.0);
        assert_eq!(extract_size("p (2 B)").1, 2.0 / 1024.0 / 1024.0);
        assert_eq!(extract_size("p (3 MB)").1, 3.0);
        assert_eq!(extract_size("p no-size").1, 0.0);
    }
}

#[tauri::command(async)]
pub fn brew_outdated() -> Result<Vec<OutdatedFormula>, String> {
    outdated()
}

#[tauri::command(async)]
pub fn brew_upgrade(names: Vec<String>) -> Result<String, String> {
    upgrade(&names)
}

/// 卸载 formula（M111）：catalog 白名单校验（防任意卸载系统依赖），返回完整输出
/// formula 安装目录（M117）：brew --prefix <name>（/opt/homebrew/opt/<name>）
#[tauri::command(async)]
pub fn brew_prefix(name: String) -> Result<String, String> {
    run(&["--prefix", &name]).map(|s| s.trim().to_string())
}

#[tauri::command(async)]
pub fn brew_uninstall(name: String) -> Result<String, String> {
    let catalog = crate::services::build_catalog(&crate::services::AppState::default());
    let allowed: Vec<String> = catalog
        .iter()
        .flat_map(|g| g.services.iter().filter_map(|s| s.brew_name.clone()))
        .collect();
    if !allowed.iter().any(|a| a == &name) {
        return Err(format!(
            "「{name}」不在服务目录中，拒绝卸载（仅允许卸载 StackDeck 管理的服务）"
        ));
    }
    // 运行中服务由 brew 原生拒绝（uninstall 会报依赖/服务错误），这里不做重复判定
    run(&["uninstall", &name]).map(|s| s.trim().to_string())
}

#[tauri::command(async)]
pub fn brew_cleanup_dry() -> Result<(Vec<String>, f64), String> {
    cleanup_dry()
}

#[tauri::command(async)]
pub fn brew_cleanup_run() -> Result<String, String> {
    cleanup_run()
}

// ---------------------------------------------------------------------------
// 环境快照恢复（E 批）：Brewfile-* 一键 bundle install
// ---------------------------------------------------------------------------

/// 列出 reports/ 下的 Brewfile 快照（文件名倒序）
#[tauri::command(async)]
pub fn list_env_snapshots() -> Vec<String> {
    let dir = crate::mcp_data_dir().join("reports");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return vec![];
    };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with("Brewfile-") && !n.ends_with(".md"))
        .collect();
    names.sort();
    names.reverse();
    names
}

/// brew bundle install 恢复（同步执行，可能数分钟；校验文件名防路径注入）
#[tauri::command(async)]
pub fn brew_restore(file: String) -> Result<String, String> {
    if !file.starts_with("Brewfile-") || file.contains('/') || file.contains("..") {
        return Err("非法快照名".into());
    }
    let path = crate::mcp_data_dir().join("reports").join(&file);
    if !path.is_file() {
        return Err(format!("快照不存在: {file}"));
    }
    let brew = crate::util::brew_path().ok_or("未找到 Homebrew")?;
    let out = std::process::Command::new(&brew)
        .args(["bundle", "install", "--file", &path.to_string_lossy()])
        .output()
        .map_err(|e| format!("brew bundle 启动失败: {e}"))?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // 输出尾部（进度行多，取最后 40 行足够）
    let tail: Vec<&str> = text.lines().collect();
    let start = tail.len().saturating_sub(40);
    if out.status.success() {
        Ok(format!("恢复完成 ✓\n{}", tail[start..].join("\n")))
    } else {
        Err(format!(
            "恢复失败（部分包可能已装/名称变更）：\n{}",
            tail[start..].join("\n")
        ))
    }
}
