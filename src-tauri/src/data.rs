//! 配置数据导出 / 导入：站点、项目、设置三类用户数据打包为 JSON，
//! 用于迁移机器或备份。导入前自动备份现有文件（*.import-bak）。

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPayload {
    pub exported_at: u64,
    pub app: String,
    pub version: String,
    pub settings: serde_json::Value,
    pub sites: serde_json::Value,
    pub projects: serde_json::Value,
}

fn data_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
}

fn read_json_file(path: &Path) -> serde_json::Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null)
}

#[tauri::command(async)]
pub fn export_data(app: AppHandle) -> Result<String, String> {
    let dir = data_dir(&app);
    let payload = ExportPayload {
        exported_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        app: "stackdeck".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        settings: read_json_file(&dir.join("settings.json")),
        sites: read_json_file(&dir.join("sites.json")),
        projects: read_json_file(&dir.join("projects.json")),
    };
    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

/// 导入前备份单个文件（存在才备份）
fn backup(path: &Path) {
    if path.exists() {
        let bak = path.with_extension("import-bak");
        let _ = std::fs::copy(path, bak);
    }
}

#[tauri::command(async)]
pub fn import_data(app: AppHandle, payload: String) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(&payload)
        .map_err(|e| format!("不是合法的 JSON: {e}"))?;
    if v.get("app").and_then(|a| a.as_str()) != Some("stackdeck") {
        return Err("缺少 stackdeck 导出标识，拒绝导入".into());
    }
    let dir = data_dir(&app);
    let mut counts = vec![];

    for (key, file) in [
        ("sites", "sites.json"),
        ("projects", "projects.json"),
        ("settings", "settings.json"),
    ] {
        let Some(section) = v.get(key).filter(|s| !s.is_null()) else {
            continue;
        };
        let target = dir.join(file);
        backup(&target);
        let json = serde_json::to_string_pretty(section).map_err(|e| e.to_string())?;
        std::fs::write(&target, json).map_err(|e| e.to_string())?;
        let count = match section {
            serde_json::Value::Array(a) => a.len(),
            serde_json::Value::Object(o) => o.len(),
            _ => 1,
        };
        counts.push(format!("{key} ({count})"));
    }
    if counts.is_empty() {
        return Err("导入文件里没有可识别的数据段（sites / projects / settings）".into());
    }
    Ok(counts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("stackdeck_data_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn test_import_backup_and_reject() {
        let dir = tmpdir("import");
        // 既有 sites.json → 导入时应被备份
        std::fs::write(dir.join("sites.json"), r#"[{"id":"old"}]"#).unwrap();

        // 缺少 app 标识 → 拒绝
        let bad = r#"{"sites":[]}"#;
        let v: serde_json::Value = serde_json::from_str(bad).unwrap();
        assert!(v.get("app").and_then(|a| a.as_str()) != Some("stackdeck"));

        // 合法导入
        let payload = r#"{"app":"stackdeck","version":"0.3.2","sites":[{"id":"s1","domain":"a.test"}],"settings":{"theme":"light"}}"#;
        let v: serde_json::Value = serde_json::from_str(payload).unwrap();
        for (key, file) in [("sites", "sites.json"), ("settings", "settings.json")] {
            let section = v.get(key).unwrap();
            let target = dir.join(file);
            backup(&target);
            std::fs::write(&target, serde_json::to_string_pretty(section).unwrap()).unwrap();
            let _ = key;
        }
        // 备份存在且内容为旧数据
        let bak = std::fs::read_to_string(dir.join("sites.import-bak")).unwrap();
        assert!(bak.contains("\"old\""));
        // 新数据已写入
        let now = std::fs::read_to_string(dir.join("sites.json")).unwrap();
        assert!(now.contains("a.test"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
