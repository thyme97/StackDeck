//! 窗口位置/尺寸记忆：关闭或退出时保存到 window.json，下次启动恢复。
//! 使用物理像素坐标（多显示器 DPI 场景以最近一次所在屏幕为准）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 1200,
            height: 780,
        }
    }
}

pub fn bounds_path(data_dir: &Path) -> PathBuf {
    data_dir.join("window.json")
}

pub fn load_bounds(data_dir: &Path) -> Option<WindowBounds> {
    std::fs::read_to_string(bounds_path(data_dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

pub fn save_bounds(data_dir: &Path, bounds: &WindowBounds) -> Result<(), String> {
    let json = serde_json::to_string_pretty(bounds).map_err(|e| e.to_string())?;
    std::fs::write(bounds_path(data_dir), json).map_err(|e| e.to_string())
}

/// 更新主窗口标题（如实时显示运行中服务数）
#[tauri::command]
pub fn set_window_title(app: tauri::AppHandle, title: String) -> Result<(), String> {
    use tauri::Manager;
    if let Some(win) = app.get_webview_window("main") {
        win.set_title(&title).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let dir = std::env::temp_dir().join(format!("stackdeck_wb_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let b = WindowBounds {
            x: 100,
            y: -50,
            width: 1440,
            height: 900,
        };
        save_bounds(&dir, &b).unwrap();
        let loaded = load_bounds(&dir).unwrap();
        assert_eq!(loaded, b);
        // 空目录返回 None
        assert!(load_bounds(Path::new("/nonexistent_dir_xyz_wb")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
