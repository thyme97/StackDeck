//! 告警外送（E 批）：webhook 推送，飞书/钉钉/Slack 三格式。
//! 零新依赖：curl 子进程 POST（5s 超时，失败静默——通知不阻塞主流程）。

/// 构造 webhook 请求体（纯函数，单测覆盖三格式）
pub fn build_payload(kind: &str, title: &str, text: &str) -> String {
    let esc = |v: &str| {
        let mut out = String::with_capacity(v.len() + 8);
        for c in v.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => {}
                c => out.push(c),
            }
        }
        out
    };
    let (t, x) = (esc(title), esc(text));
    match kind {
        "dingtalk" => format!("{{\"msgtype\":\"text\",\"text\":{{\"content\":\"{t}\\n{x}\"}}}}"),
        "slack" => format!("{{\"text\":\"{t}\\n{x}\"}}"),
        // 默认飞书
        _ => format!("{{\"msg_type\":\"text\",\"content\":{{\"text\":\"{t}\\n{x}\"}}}}"),
    }
}

/// 自定义 webhook 推送（H13）：端口关注等前端事件外送；未配置 URL 返回 disabled（静默）
#[tauri::command(async)]
pub fn notify_custom(kind: String, title: String, text: String) -> Result<String, String> {
    let (url, default_kind) = crate::settings::load_notify(&crate::mcp_data_dir());
    let url = url.trim().to_string();
    if url.is_empty() {
        return Ok("disabled".into());
    }
    // M99：仅失败筛选——watch 端口恢复（watch-up）类事件在开关开启时静默
    if kind.starts_with("watch-up") {
        let only_failures = std::fs::read_to_string(crate::mcp_data_dir().join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<crate::settings::Settings>(&s).ok())
            .map(|s| s.notify_only_failures)
            .unwrap_or(false);
        if only_failures {
            return Ok("filtered".into());
        }
    }
    let k = if kind.trim().is_empty() {
        default_kind
    } else {
        kind
    };
    post_webhook(&url, &k, &title, &text)?;
    Ok("sent".into())
}

/// Webhook 测试发送（H10）：验证 URL/格式配置，成功返回渠道名
#[tauri::command(async)]
pub fn webhook_test() -> Result<String, String> {
    let (url, kind) = crate::settings::load_notify(&crate::mcp_data_dir());
    let url = url.trim().to_string();
    if url.is_empty() {
        return Err("未配置 webhook URL——请先填写并保存".into());
    }
    post_webhook(
        &url,
        &kind,
        "StackDeck 测试消息",
        "这是一条测试推送：webhook 配置正常 ✅",
    )?;
    Ok(kind)
}

/// POST webhook（curl 子进程；失败返回 Err 但调用方一般静默）
pub fn post_webhook(url: &str, kind: &str, title: &str, text: &str) -> Result<(), String> {
    if url.is_empty() {
        return Ok(());
    }
    let body = build_payload(kind, title, text);
    let out = std::process::Command::new(crate::util::curl_bin())
        .args([
            "-sS",
            "-m",
            "5",
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "-d",
            &body,
            url,
        ])
        .output()
        .map_err(|e| format!("curl 启动失败: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// 组合：从设置读配置并发送（异步线程调用；全部失败静默）
pub fn notify_async(data_dir: &std::path::Path, title: &str, text: &str) {
    let (url, kind) = crate::settings::load_notify(data_dir);
    if url.is_empty() {
        return;
    }
    let title = title.to_string();
    let text = text.to_string();
    std::thread::spawn(move || {
        let _ = post_webhook(&url, &kind, &title, &text);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_payload() {
        let p = build_payload("feishu", "自动体检告警", "健康分 80\n第二行");
        assert!(p.contains("\"msg_type\":\"text\""));
        assert!(p.contains("自动体检告警\\n健康分 80\\n第二行"));
        let d = build_payload("dingtalk", "t", "x");
        assert!(d.contains("\"msgtype\":\"text\""));
        let s = build_payload("slack", "t", "x");
        assert!(s.starts_with("{\"text\":"));
        // 引号转义
        let q = build_payload("slack", "a\"b", "x");
        assert!(q.contains("a\\\"b"));
        // 未知 kind 回退飞书
        assert!(build_payload("other", "t", "x").contains("msg_type"));
        // QUIET-1：勿扰时段边界
        assert!(in_quiet_hours(23));
        assert!(in_quiet_hours(0));
        assert!(in_quiet_hours(7));
        assert!(!in_quiet_hours(8));
        assert!(!in_quiet_hours(22));
    }
}

/// 桌面系统通知统一入口（desktop_notify 命令与托盘立即体检共用）：
/// desktop_notify 开关 + QUIET-1 勿扰时段（23:00–08:00 桌面静音，时间线/webhook 照常）收口；
/// force=true 绕过两者（设置页测试通知用）
pub fn system_notify(
    app: &tauri::AppHandle,
    title: &str,
    text: &str,
    force: bool,
) -> Result<(), String> {
    use chrono::Timelike;
    use tauri_plugin_notification::NotificationExt;
    let dir = crate::projects::app_data_dir(app);
    let s = std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<crate::settings::Settings>(&s).ok());
    let on = s.as_ref().map(|s| s.desktop_notify).unwrap_or(true);
    let quiet = s.as_ref().map(|s| s.quiet_hours).unwrap_or(false);
    if !on && !force {
        return Ok(());
    }
    if quiet && !force && in_quiet_hours(chrono::Local::now().hour()) {
        return Ok(());
    }
    app.notification()
        .builder()
        .title(title)
        .body(text)
        .show()
        .map_err(|e| e.to_string())
}

/// QUIET-1：勿扰时段判断（纯函数）——23:00–08:00 静音
pub fn in_quiet_hours(hour: u32) -> bool {
    !(8..23).contains(&hour)
}

/// 桌面系统通知（M82）：受设置 desktop_notify 开关控制；插件渲染原生通知
#[tauri::command(async)]
pub fn desktop_notify(
    app: tauri::AppHandle,
    title: String,
    text: String,
    force: Option<bool>,
) -> Result<(), String> {
    system_notify(&app, &title, &text, force.unwrap_or(false))
}
