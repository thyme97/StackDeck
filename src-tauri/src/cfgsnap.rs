//! ROADMAP B3（r17-61）：配置文件版本化
//! 触发：write_file 覆盖「配置类」已存在文件时自动快照旧内容（另暴露手动快照命令）
//! 存储：mcp_data_dir()/config-snapshots/<fnv16>/<毫秒时间戳>.cfg，每文件保留最近 20 份
//! 回滚：恢复前对当前内容自动再快照（可回退到恢复前状态）

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const KEEP: usize = 20;
const CONFIG_EXTS: [&str; 9] = [
    "conf",
    "ini",
    "yaml",
    "yml",
    "toml",
    "json",
    "xml",
    "properties",
    "cfg",
];

/// FNV-1a 64 → 16 hex（路径→安全目录名；无新依赖）
fn fnv16(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn snap_dir(path: &str) -> PathBuf {
    crate::mcp_data_dir()
        .join("config-snapshots")
        .join(fnv16(path))
}

/// 是否配置类文件（扩展名白名单 + .env* 前缀）
/// r17-63（mac 修复）：平台无关——Windows 反斜杠路径（测试样例/登记数据）归一为 / 再解析
/// （Unix 上 Path 不认 \ 分隔符，"D:\proj\.env" 被当成单文件名 → .env 前缀判定失败）
pub fn is_config_like(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let p = Path::new(&normalized);
    let name = p
        .file_name()
        .map(|f| f.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name.starts_with(".env") {
        return true;
    }
    p.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .map(|e| CONFIG_EXTS.contains(&e.as_str()))
        .unwrap_or(false)
}

fn snapshot_path(path: &str, ts_ms: u128) -> PathBuf {
    snap_dir(path).join(format!("{ts_ms}.cfg"))
}

/// 快照当前内容（文件须存在且非空；返回快照文件路径）
pub fn snapshot_file(path: &str) -> Result<String, String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err(format!("源文件不存在: {path}"));
    }
    let old = std::fs::read_to_string(p).unwrap_or_default();
    if old.is_empty() {
        return Err("文件为空，跳过快照".into());
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let sp = snapshot_path(path, ts);
    std::fs::create_dir_all(sp.parent().unwrap()).map_err(|e| format!("创建快照目录失败: {e}"))?;
    std::fs::write(&sp, &old).map_err(|e| format!("写入快照失败: {e}"))?;
    prune(path);
    Ok(sp.to_string_lossy().into_owned())
}

/// 编辑保存触发：配置类 + 已存在 + 新旧内容不同 → 自动快照旧内容
pub fn snapshot_if_config(path: &str, new_content: &str) -> Option<String> {
    if !is_config_like(path) {
        return None;
    }
    let p = Path::new(path);
    if !p.is_file() {
        return None;
    }
    let old = std::fs::read_to_string(p).unwrap_or_default();
    if old.is_empty() || old == new_content {
        return None;
    }
    snapshot_file(path).ok()
}

/// 历史清单（新→旧；保留 KEEP 份）
pub fn snapshots_list(path: &str) -> Vec<Value> {
    let dir = snap_dir(path);
    let mut list: Vec<(u128, u64)> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let ts: u128 = name.strip_suffix(".cfg")?.parse().ok()?;
                    let size = e.metadata().ok()?.len();
                    Some((ts, size))
                })
                .collect()
        })
        .unwrap_or_default();
    list.sort_by_key(|e| std::cmp::Reverse(e.0));
    list.into_iter()
        .take(KEEP)
        .map(|(ts, size)| json!({ "ts": ts, "size": size }))
        .collect()
}

fn prune(path: &str) {
    let dir = snap_dir(path);
    let mut list: Vec<(u128, PathBuf)> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let ts: u128 = name.strip_suffix(".cfg")?.parse().ok()?;
                    Some((ts, e.path()))
                })
                .collect()
        })
        .unwrap_or_default();
    if list.len() <= KEEP {
        return;
    }
    list.sort_by_key(|e| std::cmp::Reverse(e.0));
    for (_, p) in list.into_iter().skip(KEEP) {
        std::fs::remove_file(p).ok();
    }
}

/// 快照内容读取
pub fn snapshot_read(path: &str, ts_ms: u128) -> Result<String, String> {
    let sp = snapshot_path(path, ts_ms);
    std::fs::read_to_string(&sp).map_err(|e| format!("快照读取失败: {e}"))
}

/// 回滚：当前内容自动快照（可回退）→ 写入目标快照内容
pub fn snapshot_restore(path: &str, ts_ms: u128) -> Result<String, String> {
    let content = snapshot_read(path, ts_ms)?;
    let _ = snapshot_file(path); // 恢复前留存当前状态（失败不阻塞）
    std::fs::write(Path::new(path), &content).map_err(|e| format!("回滚写入失败: {e}"))?;
    Ok(format!(
        "已回滚到快照 {ts_ms}（当前状态已先快照，可再次回滚撤销）"
    ))
}

// ---------------- 命令 ----------------

#[tauri::command(async)]
pub fn cfg_snapshots_list(path: String) -> Result<Vec<Value>, String> {
    Ok(snapshots_list(&path))
}

#[tauri::command(async)]
pub fn cfg_snapshot_read(path: String, ts: u128) -> Result<String, String> {
    snapshot_read(&path, ts)
}

#[tauri::command(async)]
pub fn cfg_snapshot_restore(path: String, ts: u128) -> Result<String, String> {
    snapshot_restore(&path, ts)
}

#[tauri::command(async)]
pub fn cfg_snapshot_take(path: String) -> Result<String, String> {
    snapshot_file(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_config_like() {
        assert!(is_config_like("C:\\x\\nginx.conf"));
        assert!(is_config_like("/opt/homebrew/etc/nginx/nginx.conf"));
        assert!(is_config_like("D:\\proj\\.env"));
        assert!(is_config_like("D:\\proj\\.env.staging"));
        assert!(is_config_like("C:\\x\\app.yaml"));
        assert!(!is_config_like("C:\\x\\access.log"));
        assert!(!is_config_like("C:\\x\\app.exe"));
        assert!(!is_config_like("C:\\x\\notes.txt"));
    }

    #[test]
    fn test_fnv16_stable() {
        assert_eq!(fnv16("C:\\a\\b.conf"), fnv16("C:\\a\\b.conf"));
        assert_ne!(fnv16("C:\\a\\b.conf"), fnv16("C:\\a\\c.conf"));
    }
}
