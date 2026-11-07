//! 服务日志错误关键字告警（M7，独创）：60s 轮询运行中服务的日志尾，
//! 命中错误模式 → 事件时间线（record_service_event）+ webhook 外送（notify_async）。
//! 同服务同模式 10 分钟去抖；日志文件首次出现只建基线不告警（重启后不翻旧账）。

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// 错误模式（真实日志惯用语，区分大小写）
pub const ERROR_PATTERNS: &[&str] = &[
    "[error]",
    "[emerg]",
    "[crit]",
    "ERROR",
    "FATAL",
    "panic:",
    "Segmentation fault",
    "Address already in use",
];

const TAIL_LINES: u32 = 50;
const DEBOUNCE_GAP: Duration = Duration::from_secs(10 * 60);
const SCAN_INTERVAL: Duration = Duration::from_secs(60);

/// 命中记录：行号、模式、截断行内容
pub struct Hit {
    pub line_no: usize,
    pub pattern: &'static str,
    pub snippet: String,
}

/// 扫描文本（取尾 max_lines 行）→ 命中列表（纯函数）
pub fn scan_hits(text: &str, max_lines: u32) -> Vec<Hit> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines as usize);
    let mut out = vec![];
    for (i, l) in lines.iter().enumerate().skip(start) {
        if let Some(p) = ERROR_PATTERNS.iter().find(|p| l.contains(**p)) {
            let snippet: String = l.trim().chars().take(120).collect();
            out.push(Hit {
                line_no: i + 1,
                pattern: p,
                snippet,
            });
        }
    }
    out
}

/// 去抖判定（纯函数）：key 距上次告警不足 min_gap 则静默；否则记账并放行
pub fn should_alert(
    map: &mut HashMap<String, Instant>,
    key: &str,
    now: Instant,
    min_gap: Duration,
) -> bool {
    match map.get(key) {
        Some(t) if now.duration_since(*t) < min_gap => false,
        _ => {
            map.insert(key.to_string(), now);
            true
        }
    }
}

static SEEN: std::sync::Mutex<Option<HashMap<String, (u64, bool)>>> = std::sync::Mutex::new(None);
static DEBOUNCE: std::sync::Mutex<Option<HashMap<String, Instant>>> = std::sync::Mutex::new(None);

pub fn spawn_watcher() {
    std::thread::spawn(|| loop {
        std::thread::sleep(SCAN_INTERVAL);
        let _ = run_once();
    });
}

/// 单轮扫描：运行中服务 → 存在的日志文件 → 尾部命中即告警
fn run_once() -> Result<(), String> {
    let dir = crate::mcp_data_dir();
    if !crate::settings::load_log_alert(&dir) {
        return Ok(());
    }
    let catalog = crate::services::build_catalog(&crate::services::AppState::default());
    let mut seen = SEEN.lock().unwrap().take().unwrap_or_default();
    let mut deb = DEBOUNCE.lock().unwrap().take().unwrap_or_default();
    let now = Instant::now();
    for g in &catalog {
        for s in &g.services {
            if !s.running {
                continue;
            }
            let Some(log) = s.logs.iter().find(|l| l.exists) else {
                continue;
            };
            let key_mtime = mtime_secs(&log.path);
            let entry = seen.entry(log.path.clone()).or_insert((key_mtime, false));
            if entry.0 == key_mtime {
                continue; // 未变更
            }
            let first_sight = !entry.1;
            entry.0 = key_mtime;
            entry.1 = true;
            if first_sight {
                continue; // 基线：首次见到该文件不告警
            }
            let Ok(text) = crate::files::tail_file(log.path.clone(), Some(TAIL_LINES)) else {
                continue;
            };
            for h in scan_hits(&text, TAIL_LINES) {
                let deb_key = format!("{}|{}", s.id, h.pattern);
                if !should_alert(&mut deb, &deb_key, now, DEBOUNCE_GAP) {
                    continue;
                }
                let title = format!("{} 日志告警", s.id);
                let text = format!("[{}] 第 {} 行：{}", h.pattern, h.line_no, h.snippet);
                crate::settings::record_service_event(&dir, &s.id, &text, "log-alert", false);
                crate::notify::notify_async(&dir, &title, &text);
            }
        }
    }
    *SEEN.lock().unwrap() = Some(seen);
    *DEBOUNCE.lock().unwrap() = Some(deb);
    Ok(())
}

fn mtime_secs(path: &str) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_hits() {
        let log = "ok line\n2026-11-03 nginx: [error] 12 connect() failed\nINFO ready\nmysql: ERROR 1045 access\npanic: runtime error\n";
        let hits = scan_hits(log, 50);
        assert_eq!(hits.len(), 3);
        assert_eq!(hits[0].pattern, "[error]");
        assert_eq!(hits[0].line_no, 2);
        assert_eq!(hits[1].pattern, "ERROR");
        assert_eq!(hits[2].pattern, "panic:");
        // 尾部窗口：只看最后 2 行 → ERROR 与 panic: 两条命中
        let tail = scan_hits(log, 2);
        assert_eq!(tail.len(), 2);
        assert_eq!(tail[0].pattern, "ERROR");
        assert_eq!(tail[1].pattern, "panic:");
        // 尾部窗口：只看最后 1 行 → 仅 panic:
        let last = scan_hits(log, 1);
        assert_eq!(last.len(), 1);
        assert_eq!(last[0].pattern, "panic:");
        // 干净日志零命中
        assert!(scan_hits("all good\neverything fine\n", 50).is_empty());
    }

    #[test]
    fn test_should_alert_debounce() {
        let mut map = HashMap::new();
        let t0 = Instant::now();
        assert!(should_alert(
            &mut map,
            "nginx|[error]",
            t0,
            Duration::from_secs(600)
        ));
        assert!(!should_alert(
            &mut map,
            "nginx|[error]",
            t0,
            Duration::from_secs(600)
        ));
        assert!(should_alert(
            &mut map,
            "php|FATAL",
            t0,
            Duration::from_secs(600)
        )); // 不同 key 互不影响
    }
}
