//! 应用内剪贴板历史（F2，Maccy 精简版）：后端线程 1s 采样 pbpaste，
//! 变化时追加 ring buffer（cap 30）落盘 clipboard.json；仅本地，明文。
//! 隐私保护：空串跳过、>10KB 跳过、与上一条相同跳过；开关关闭时只读不采。

use serde::Serialize;

const CAP: usize = 30;
const MAX_LEN: usize = 10_000;

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct ClipItem {
    pub text: String,
    pub ts: u64,
}

fn store_path() -> std::path::PathBuf {
    crate::mcp_data_dir().join("clipboard.json")
}

/// 读取历史（新在前；文件损坏返回空）
pub fn load_items() -> Vec<ClipItem> {
    load_items_at(&store_path())
}

fn load_items_at(path: &std::path::Path) -> Vec<ClipItem> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<ClipboardStore>(&text)
            .map(|s| {
                s.items
                    .into_iter()
                    .filter(|i| is_clean_text(&i.text))
                    .collect()
            })
            .unwrap_or_default(),
        Err(_) => vec![],
    }
}

/// 文本洁净度（FB3）：含 U+FFFD（历史 lossy 乱码）或控制字符占比 >20% 视为非文本
fn is_clean_text(s: &str) -> bool {
    if s.contains('\u{FFFD}') {
        return false;
    }
    let total = s.chars().count();
    if total == 0 {
        return true;
    }
    let ctrl = s
        .chars()
        .filter(|c| c.is_control() && *c != '\n' && *c != '\t')
        .count();
    (ctrl as f64) / (total as f64) <= 0.2
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct ClipboardStore {
    items: Vec<ClipItem>,
}

fn save_items(items: &[ClipItem]) {
    save_items_at(&store_path(), items)
}

fn save_items_at(path: &std::path::Path, items: &[ClipItem]) {
    if let Ok(json) = serde_json::to_string_pretty(&ClipboardStore {
        items: items.to_vec(),
    }) {
        let _ = std::fs::write(path, json);
    }
}

/// 开关（settings.json，默认开；线程每秒从盘读，改设置即时生效）
pub fn watch_enabled() -> bool {
    crate::settings::load_clipboard_watch(&crate::mcp_data_dir())
}

/// 采样一步（路径注入版，测试隔离用）：返回是否追加了新条目
pub fn sample_once_at(path: &std::path::Path, text: &str, now_ts: u64) -> bool {
    let t = text.trim_end_matches('\n');
    if t.is_empty() || t.len() > MAX_LEN || !is_clean_text(t) {
        return false;
    }
    let mut items = load_items_at(path);
    if items.first().map(|i| i.text.as_str()) == Some(t) {
        return false;
    }
    items.insert(
        0,
        ClipItem {
            text: t.to_string(),
            ts: now_ts,
        },
    );
    items.truncate(CAP);
    save_items_at(path, &items);
    true
}

/// 后台采样线程（setup 时启动；非 macOS/Windows 静默退出）
pub fn spawn_watcher() {
    #[cfg(target_os = "macos")]
    spawn_watcher_macos();
    #[cfg(target_os = "windows")]
    spawn_watcher_windows();
}

#[cfg(target_os = "macos")]
fn spawn_watcher_macos() {
    std::thread::spawn(|| {
        let mut last = String::new();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if !watch_enabled() {
                continue;
            }
            let text = match crate::util::run_capture("/usr/bin/pbpaste", &[]) {
                // FB3：二进制剪贴板内容（图片/文件引用等）不是合法 UTF-8 → 严格解码失败直接跳过，
                // 不再用 from_utf8_lossy 生成 U+FFFD 乱码落盘
                Ok(out) => match String::from_utf8(out.stdout) {
                    Ok(s) => s,
                    Err(_) => continue,
                },
                Err(_) => continue,
            };
            if text != last {
                last = text.clone();
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let _ = sample_once_at(&store_path(), &text, ts);
            }
        }
    });
}

#[cfg(target_os = "windows")]
fn spawn_watcher_windows() {
    std::thread::spawn(|| {
        // WIN-C1：PowerShell Get-Clipboard -Raw（文本剪贴板）；严格 UTF-8，非文本跳过（FB3 同策略）
        // WIN-PERF：采样间隔 5s（mac 的 pbpaste ~1ms 可 1s；PowerShell 冷启动 ~0.3-0.8s CPU +
        // 瞬态 50-150MB 内存——1s 节奏在低配机上等于每分钟 60 次进程风暴，是卡顿首因）
        const INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);
        let mut last = String::new();
        loop {
            std::thread::sleep(INTERVAL);
            if !watch_enabled() {
                continue;
            }
            let out = match crate::util::run_capture_timeout(
                "powershell",
                &["-NoProfile", "-Command", "Get-Clipboard -Raw"],
                std::time::Duration::from_secs(4),
            ) {
                Some(o) => o,
                None => continue,
            };
            let Ok(text) = String::from_utf8(out.stdout) else {
                continue;
            };
            let text = text
                .trim_end_matches('\r')
                .trim_end_matches('\n')
                .to_string();
            if text != last {
                last = text.clone();
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let _ = sample_once_at(&store_path(), &text, ts);
            }
        }
    });
}

// ---------- 命令 ----------

#[tauri::command(async)]
pub fn clipboard_list() -> Vec<ClipItem> {
    load_items()
}

#[tauri::command(async)]
pub fn clipboard_clear() -> Result<(), String> {
    save_items(&[]);
    Ok(())
}

#[cfg(test)]
mod fb3_tests {
    use super::*;

    #[test]
    fn test_is_clean_text() {
        assert!(is_clean_text("hello 世界"));
        assert!(is_clean_text("line1\nline2\t"));
        assert!(!is_clean_text("bad\u{FFFD}lossy"));
        let binary = "a\u{0}b\u{1}c\u{2}d\u{3}e";
        assert!(!is_clean_text(binary));
        assert!(is_clean_text(""));
    }

    #[test]
    fn test_sample_rejects_unclean() {
        let dir = std::env::temp_dir().join("stackdeck-clip-fb3");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("clip.json");
        assert!(!sample_once_at(&path, "bad\u{FFFD}text", 1));
        assert!(!sample_once_at(&path, "a\u{0}b\u{0}c\u{0}d\u{0}", 2));
        // 正常文本仍可入
        assert!(sample_once_at(&path, "clean text", 3));
        let items = load_items_at(&path);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "clean text");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sample_once_rules() {
        // 临时文件隔离（不污染真实剪贴板历史）
        let dir = std::env::temp_dir().join(format!("sd_clip_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = dir.join("clipboard.json");
        let _ = std::fs::remove_file(&store);

        assert!(sample_once_at(&store, "hello", 1000));
        assert!(sample_once_at(&store, "world", 2000));
        // 重复相同文本跳过
        assert!(!sample_once_at(&store, "world", 3000));
        // 空串跳过
        assert!(!sample_once_at(&store, "", 4000));
        // 超长跳过
        let big = "x".repeat(MAX_LEN + 1);
        assert!(!sample_once_at(&store, &big, 5000));
        // cap 30
        for i in 0..40 {
            sample_once_at(&store, &format!("item-{i}"), 6000 + i);
        }
        let items = load_items_at(&store);
        assert_eq!(items.len(), CAP);
        assert_eq!(items[0].text, "item-39");
        let _ = std::fs::remove_file(&store);
    }
}
