//! 设置持久化：存放在应用数据目录 settings.json。

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServiceGroup {
    pub id: String,
    pub name: String,
    pub services: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,   // dark | light | system
    pub locale: String,  // zh | en
    pub refresh_sec: u32,
    /// 应用级环境变量覆盖：注入到项目 dev server 启动进程（不动 shell profile）
    pub env_overrides: std::collections::HashMap<String, String>,
    /// 服务可见性：None = 全部显示；Some(list) = 只显示列出的服务
    pub enabled_services: Option<Vec<String>>,
    /// 自定义启动组（总览页一键启停）
    pub service_groups: Vec<ServiceGroup>,
    /// 默认启动组 id（标记用途）
    pub default_group_id: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            locale: "zh".into(),
            refresh_sec: 5,
            env_overrides: std::collections::HashMap::new(),
            enabled_services: None,
            service_groups: vec![],
            default_group_id: None,
        }
    }
}

pub struct SettingsState {
    pub path: std::path::PathBuf,
    pub value: Mutex<Settings>,
}

fn settings_path(app: &AppHandle) -> std::path::PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    dir.join("settings.json")
}

pub fn init(app: &AppHandle) -> SettingsState {
    let path = settings_path(app);
    let mut value: Settings = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    // 旧版本用「空数组 = 全部显示」，统一迁移为 None，避免升级后全隐藏
    if value.enabled_services.as_ref().map(|v| v.is_empty()).unwrap_or(false) {
        value.enabled_services = None;
    }
    SettingsState {
        path,
        value: Mutex::new(value),
    }
}

/// 从数据目录读启动组定义（MCP 等非前端场景使用）
pub fn load_groups(data_dir: &std::path::Path) -> Vec<ServiceGroup> {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.service_groups)
        .unwrap_or_default()
}

/// 从数据目录读语言设置（托盘等非前端场景使用）
pub fn load_locale(data_dir: &std::path::Path) -> String {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.locale)
        .unwrap_or_else(|| "zh".into())
}

#[tauri::command]
pub fn get_settings(state: tauri::State<'_, SettingsState>) -> Settings {
    state.value.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_settings(
    state: tauri::State<'_, SettingsState>,
    settings: Settings,
) -> Result<(), String> {
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(&state.path, json).map_err(|e| e.to_string())?;
    *state.value.lock().unwrap() = settings;
    Ok(())
}

/// 打开应用数据目录（Finder）
#[tauri::command]
pub fn open_data_dir(app: AppHandle) -> Result<(), String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(&dir);
    std::process::Command::new("/usr/bin/open")
        .arg(dir.to_string_lossy().as_ref())
        .output()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_roundtrip() {
        let s = Settings {
            theme: "light".into(),
            locale: "en".into(),
            refresh_sec: 10,
            env_overrides: std::collections::HashMap::new(),
            enabled_services: Some(vec!["redis".into()]),
            service_groups: vec![ServiceGroup {
                id: "g1".into(),
                name: "dev".into(),
                services: vec!["redis".into(), "mysql".into()],
            }],
            default_group_id: Some("g1".into()),
        };
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.theme, "light");
        assert_eq!(back.refresh_sec, 10);
    }

    #[test]
    fn test_settings_default_on_partial_json() {
        let s: Settings = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(s.locale, "zh");
        assert_eq!(s.refresh_sec, 5);
    }
}
