//! ROADMAP A1（r17-60）：服务诊断
//! 聚合：安装态 / 运行态 / SCM 状态 / 端口占用 / 日志尾 / 最近事件 / 托管 pid → 规则建议
//! 出口：GUI（服务详情 🩺 面板）+ MCP（stackdeck_service_diagnose）双出口

use serde_json::{json, Value};

/// 建议规则引擎（纯函数，可断言）
/// installed/running = 四源判定；scm_state = Some("RUNNING"/"STOPPED"/"DISABLED"...) 或 None（未注册）
/// port_conflicts = (端口, 占用者)；log_tail 做关键词扫描；orphan_managed = 托管 pid 失效但映像仍活
pub fn build_suggestions(
    installed: bool,
    running: bool,
    scm_state: Option<&str>,
    port_conflicts: &[(u16, String)],
    log_tail: &str,
    orphan_managed: bool,
) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    if orphan_managed {
        out.push(
            "托管 pid 记录已失效但进程仍在运行——可能由应用外启动；可在端口页结束，或在服务详情登记程序路径后管理".into(),
        );
    }
    if !installed {
        out.push("服务未安装——先在服务页安装（或 scoop install），再启动".into());
        return out;
    }
    if running {
        if out.is_empty() {
            out.push("服务运行中，未见异常信号——如有问题可查看日志与端口归属".into());
        }
        return out;
    }
    // 未运行：端口占用提示
    for (p, owner) in port_conflicts.iter().take(3) {
        out.push(format!(
            "端口 {p} 正被 {owner} 占用——启动可能失败；可在端口页结束该进程，或调整服务端口"
        ));
    }
    // SCM 启动类型禁用
    if let Some(st) = scm_state {
        if st.contains("DISABLED") {
            out.push("SCM 启动类型为「已禁用」——先在服务详情切换启动类型（自动/手动）".into());
        }
    }
    // 日志关键词扫描（首个命中即止——避免刷屏）
    let low = log_tail.to_ascii_lowercase();
    let rules: [(&str, &str); 8] = [
        (
            "address already in use",
            "日志显示端口被占用——结束占用进程或改端口后重启",
        ),
        (
            "permission denied",
            "日志显示权限不足——尝试管理员运行或检查文件权限",
        ),
        ("access denied", "日志显示拒绝访问——检查文件/端口权限"),
        ("bind", "日志含绑定失败——检查端口与监听地址配置"),
        ("no such file", "日志显示文件缺失——检查配置路径与安装完整性"),
        (
            "can't open",
            "日志显示无法打开文件——检查配置/数据目录是否存在",
        ),
        ("fatal", "日志含致命错误——建议打开完整日志定位"),
        ("error", "日志含 error 字样——查看日志详情定位"),
    ];
    for (kw, tip) in rules {
        if low.contains(kw) {
            out.push(tip.into());
            break;
        }
    }
    if out.is_empty() {
        out.push("服务已安装且未运行——可直接尝试启动；若启动失败再回来诊断".into());
    }
    out
}

/// 单服务诊断聚合（GUI/MCP 共用核心）
pub fn service_diagnose_inner(id: &str) -> Result<Value, String> {
    let def = crate::catalog::find(id).ok_or_else(|| format!("未知服务: {id}"))?;
    let installed = crate::services::service_installed_bool(id);
    let task_images = crate::services::tasklist_images_pub();
    let running = def
        .processes
        .iter()
        .any(|p| task_images.contains(&p.trim_end_matches(".exe").to_ascii_lowercase()));

    // SCM 状态（win）：sc query → STATE 码 → 文案
    #[cfg(windows)]
    let scm_state: Option<String> = {
        let name = crate::catalog::win_scm_name(def.id)
            .or_else(|| def.brew.first().copied())
            .unwrap_or(def.id);
        let q = crate::services::run_sc_pub(&["query", name]).unwrap_or_default();
        let code = crate::services::parse_sc_query(&q);
        code.map(|c| match c {
            4 => "RUNNING".to_string(),
            1 => "STOPPED".to_string(),
            2 => "START_PENDING".to_string(),
            3 => "STOP_PENDING".to_string(),
            5 => "PAUSED".to_string(),
            _ => format!("STATE_{c}"),
        })
    };
    #[cfg(not(windows))]
    let scm_state: Option<String> = None;

    // 端口占用：本服务声明的端口上，谁在监听（running=false 时即冲突方）
    let all_ports = crate::ports::get_ports();
    let mut port_conflicts: Vec<(u16, String)> = vec![];
    let mut port_rows: Vec<Value> = vec![];
    for p in def.ports {
        let hit = all_ports.iter().find(|e| e.port == *p);
        match hit {
            Some(e) => {
                let owner = e.command.trim();
                port_rows.push(json!({"port": p, "listening": true, "owner": owner, "pid": e.pid}));
                if !running {
                    port_conflicts.push((*p, owner.to_string()));
                }
            }
            None => port_rows.push(json!({"port": p, "listening": false, "owner": "", "pid": 0})),
        }
    }

    // 日志尾（首个存在的日志文件，尾 10 行——M26 同款语义）
    let mut log_tail = String::new();
    let mut log_path = String::new();
    for l in def.logs {
        let p = crate::util::expand_home(l);
        if std::path::Path::new(&p).is_file() {
            log_path = p.clone();
            log_tail = crate::files::tail_file(p, Some(10)).unwrap_or_default();
            break;
        }
    }

    // 托管 pid 信息 + 失效判定（win）
    #[cfg(windows)]
    let (managed_pid, orphan_managed): (Option<Value>, bool) = {
        match crate::services::managed_pid_info(id) {
            Some((pid, image, started_at)) => {
                let alive =
                    task_images.contains(&image.trim_end_matches(".exe").to_ascii_lowercase());
                (
                    Some(
                        json!({"pid": pid, "image": image, "startedAt": started_at, "alive": alive}),
                    ),
                    !alive && !running && false, // 记录失效且映像不在 → 仅记录陈旧，不算孤儿
                )
            }
            None => {
                // 无记录但映像在跑 = 应用外启动（scoop/SCM 之外的形态由各层兜底）
                (None, false)
            }
        }
    };
    #[cfg(not(windows))]
    let (managed_pid, orphan_managed): (Option<Value>, bool) = (None, false);

    // 最近事件（该服务，最近 8 条）
    let events: Vec<Value> = crate::settings::load_service_events(&crate::mcp_data_dir(), 50)
        .into_iter()
        .filter(|e| e.service == id)
        .take(8)
        .map(|e| {
            json!({
                "timeMs": e.timestamp_ms,
                "action": e.action,
                "source": e.source,
                "ok": e.ok,
            })
        })
        .collect();

    let suggestions = build_suggestions(
        installed,
        running,
        scm_state.as_deref(),
        &port_conflicts,
        &log_tail,
        orphan_managed,
    );

    Ok(json!({
        "service": id,
        "installed": installed,
        "running": running,
        "scmState": scm_state,
        "ports": port_rows,
        "logPath": log_path,
        "logTail": log_tail,
        "managedPid": managed_pid,
        "orphanManaged": orphan_managed,
        "events": events,
        "suggestions": suggestions,
        "ok": true,
    }))
}

#[tauri::command(async)]
pub async fn service_diagnose(id: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || service_diagnose_inner(&id))
        .await
        .map_err(|e| format!("诊断任务失败: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_suggestions_rules() {
        // 未安装 → 安装引导
        let s = build_suggestions(false, false, None, &[], "", false);
        assert!(s[0].contains("未安装"));
        // 运行中 → 正常提示
        let s = build_suggestions(true, true, Some("RUNNING"), &[], "", false);
        assert!(s[0].contains("运行中"));
        // 未运行 + 端口冲突 → 占用提示（最多 3 条）
        let s = build_suggestions(
            true,
            false,
            None,
            &[
                (80, "httpd".into()),
                (80, "iis".into()),
                (80, "x".into()),
                (80, "y".into()),
            ],
            "",
            false,
        );
        assert_eq!(s.len(), 3);
        assert!(s[0].contains("80") && s[0].contains("httpd"));
        // 日志关键词：address already in use
        let s = build_suggestions(
            true,
            false,
            None,
            &[],
            "bind() to 0.0.0.0:80 failed\nAddress already in use",
            false,
        );
        assert!(s.iter().any(|x| x.contains("端口被占用")));
        // SCM 禁用
        let s = build_suggestions(true, false, Some("DISABLED"), &[], "", false);
        assert!(s.iter().any(|x| x.contains("已禁用")));
        // 兜底建议
        let s = build_suggestions(true, false, Some("STOPPED"), &[], "", false);
        assert!(s[0].contains("尝试启动"));
        // 孤儿托管
        let s = build_suggestions(true, false, None, &[], "", true);
        assert!(s[0].contains("应用外启动"));
    }
}
