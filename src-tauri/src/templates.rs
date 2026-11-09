//! ROADMAP B1（r17-58）：一键环境模板
//! 模板 = 服务清单（按启动顺序）；应用 = 未装则装（复用统一安装脚本助手）→ 按序启动（复用 service_action_inner 全形态路由）
//! 模板名为静态数据表；名字/描述 i18n 在前端（tpl.<id>.name / .desc）

use serde_json::{json, Value};
use tauri::Emitter;

#[derive(Debug)]
pub struct EnvTemplate {
    pub id: &'static str,
    pub icon: &'static str,
    /// 按启动顺序排列
    pub services: &'static [&'static str],
}

pub static TEMPLATES: &[EnvTemplate] = &[
    EnvTemplate {
        id: "web",
        icon: "🌐",
        services: &["nginx"],
    },
    EnvTemplate {
        id: "cache",
        icon: "⚡",
        services: &["redis", "memcached"],
    },
    EnvTemplate {
        id: "storage",
        icon: "📦",
        services: &["minio"],
    },
    EnvTemplate {
        id: "api",
        icon: "🛠",
        services: &["nginx", "redis", "minio"],
    },
];

fn find(id: &str) -> Option<&'static EnvTemplate> {
    TEMPLATES.iter().find(|t| t.id == id)
}

/// 模板清单（含逐服务安装状态——与 catalog 四源判定同源）
pub fn env_templates_list_inner() -> Vec<Value> {
    TEMPLATES
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "icon": t.icon,
                "services": t.services.iter().map(|s| json!({
                    "id": s,
                    "installed": crate::services::service_installed_bool(s),
                })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// 一键应用：逐服务 未装则装（同步安装核心）→ 按序启动；单步失败即停（结果逐步返回）
pub fn env_template_apply_inner(app: &tauri::AppHandle, id: &str) -> Result<Value, String> {
    let Some(t) = find(id) else {
        return Err(format!("未知模板: {id}"));
    };
    let mut steps: Vec<Value> = vec![];
    let mut all_ok = true;
    for svc in t.services {
        // 1) 安装（已装跳过）
        if !crate::services::service_installed_bool(svc) {
            let _ = app.emit(
                "template://progress",
                json!({"template": id, "service": svc, "step": "install", "line": "开始安装", "done": false}),
            );
            match crate::services::install_service_sync(svc) {
                Ok((ok, out)) => {
                    steps.push(
                        json!({"service": svc, "action": "install", "ok": ok, "output": out}),
                    );
                    if !ok {
                        all_ok = false;
                        break;
                    }
                }
                Err(e) => {
                    steps.push(
                        json!({"service": svc, "action": "install", "ok": false, "output": e}),
                    );
                    all_ok = false;
                    break;
                }
            }
        } else {
            steps.push(
                json!({"service": svc, "action": "install", "ok": true, "output": "已安装，跳过"}),
            );
        }
        // 2) 启动（全形态路由：SCM / scoop 托管 / 登记托管；已在运行由去重返回「已在运行」）
        match crate::services::service_action_inner(svc, "start") {
            Ok(r) => {
                let ok = r["ok"].as_bool().unwrap_or(false);
                steps.push(json!({
                    "service": svc,
                    "action": "start",
                    "ok": ok,
                    "output": r["output"].as_str().unwrap_or("").to_string(),
                }));
                if !ok {
                    all_ok = false;
                    break;
                }
            }
            Err(e) => {
                steps.push(json!({"service": svc, "action": "start", "ok": false, "output": e}));
                all_ok = false;
                break;
            }
        }
    }
    Ok(json!({"template": id, "ok": all_ok, "steps": steps}))
}

#[tauri::command(async)]
pub async fn env_templates_list() -> Result<Vec<Value>, String> {
    Ok(env_templates_list_inner())
}

/// 应用模板（AppHandle 用于进度事件；State 用于应用后失效 catalog 缓存）
#[tauri::command(async)]
pub async fn env_template_apply(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::services::AppState>,
    id: String,
) -> Result<Value, String> {
    let app2 = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || env_template_apply_inner(&app2, &id))
        .await
        .map_err(|e| format!("模板应用任务失败: {e}"))?;
    if result.as_ref().map(|v| v["ok"].as_bool().unwrap_or(false)) == Ok(true) {
        crate::services::invalidate_catalog_cache(&state);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 模板表完整性：id 唯一、服务全部存在于 catalog、非空清单
    #[test]
    fn test_templates_integrity() {
        let mut ids: Vec<&str> = vec![];
        for t in TEMPLATES {
            assert!(!t.services.is_empty(), "{}: services 空", t.id);
            assert!(ids.iter().all(|x| *x != t.id), "id 重复: {}", t.id);
            ids.push(t.id);
            for s in t.services {
                assert!(
                    crate::catalog::find(s).is_some(),
                    "{} 引用了不存在于 catalog 的服务: {}",
                    t.id,
                    s
                );
            }
        }
        assert!(TEMPLATES.len() >= 3);
    }
}
