//! StackDeck 应用入口：窗口、托盘、命令注册。

mod aesmodes;
mod brew_maintain;
mod catalog;
mod certs;
mod cfgsnap;
mod clipboard_watch;
mod config_check;
mod config_watch;
mod cron_expr;
mod crontab;
mod data;
mod db;
mod db_backup;
mod db_browser;
mod db_reset;
mod devcache;
mod diagnostics;
mod diff_tool;
mod disk_scan;
mod dnsmasq;
mod docker_cli;
mod env_tool;
mod envfiles;
mod envs;
mod files;
mod hostprofile;
mod hosts;
mod http_tool;
mod httpshare;
mod jwt_tool;
mod launchd_list;
mod log_alert;
pub mod mcp;
mod mock_server;
mod mongo_browser;
mod national;
mod netproxy;
mod netutil;
mod notify;
mod php_ext;
mod port_watch;
mod ports;
mod probe;
mod projects;
mod qr_tool;
mod redis_browser;
mod rsa_tool;
mod s3_browser;
mod services;
mod settings;
mod sites;
mod sqlite_tool;
mod svc_diagnose;
mod svcport;
mod sysinfo;
mod templates;
mod tools;
mod tray;
mod util;
mod window_bounds;
mod yamltoml_tool;

/// MCP 数据目录与 GUI 共用（macOS: ~/Library/Application Support/com.stackdeck.app）
pub fn mcp_data_dir() -> std::path::PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("com.stackdeck.app")
}

pub fn mcp_sites_path() -> Option<std::path::PathBuf> {
    Some(mcp_data_dir().join("sites.json"))
}

pub fn mcp_projects_path() -> std::path::PathBuf {
    mcp_data_dir().join("projects.json")
}

use tauri::{
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};

fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let data_dir = projects::app_data_dir(app);
    let locale = settings::load_locale(&data_dir);
    let enabled = tray::read_enabled_pub(&data_dir);
    let (proxy_on, proxy_has_last) = crate::netproxy::tray_proxy_state();
    let menu = tray::build_tray_menu(
        app,
        &[],
        &locale,
        &enabled,
        &[],
        proxy_on,
        proxy_has_last,
        &[],
        &[],
        &[],
    )?;

    TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().expect("missing app icon").clone())
        .tooltip("StackDeck")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref().to_string();
            match id.as_str() {
                "open" => show_main(app),
                "quit" => app.exit(0),
                "checkup" => {
                    // TRAY-CHECKUP：托盘立即体检（后台跑完系统通知健康分与 error 数，并写入时间线）
                    let app = app.clone();
                    std::thread::spawn(move || {
                        let dir = crate::projects::app_data_dir(&app);
                        match crate::diagnostics::run_diagnostics() {
                            Ok(report) => {
                                crate::settings::record_service_event(
                                    &dir,
                                    "checkup",
                                    "托盘立即体检",
                                    "manual",
                                    true,
                                );
                                let errors = report
                                    .issues
                                    .iter()
                                    .filter(|i| i.severity == "error")
                                    .count() as u32;
                                let text = format!("健康分 {}，{} 个 error", report.score, errors);
                                let _ = crate::notify::system_notify(
                                    &app,
                                    "StackDeck 立即体检",
                                    &text,
                                    false,
                                );
                                crate::notify::notify_async(&dir, "StackDeck 立即体检", &text);
                            }
                            Err(e) => {
                                let _ = crate::notify::system_notify(
                                    &app,
                                    "StackDeck 体检失败",
                                    &e,
                                    false,
                                );
                                crate::notify::notify_async(&dir, "StackDeck 体检失败", &e);
                            }
                        }
                    });
                }
                "proxy:toggle" => {
                    // MAC-T1：托盘代理开关（菜单 label 由前端轮询 update_tray_menu 刷新）
                    std::thread::spawn(|| {
                        let _ = crate::netproxy::toggle_from_tray();
                    });
                }
                arm_id if arm_id.starts_with("clip:") => {
                    // MAC-T2：剪贴板条目复制回写
                    if let Ok(idx) = arm_id.trim_start_matches("clip:").parse::<usize>() {
                        std::thread::spawn(move || {
                            let items = crate::clipboard_watch::load_items();
                            if let Some(item) = items.get(idx) {
                                let _ = crate::files::copy_text(item.text.clone());
                            }
                        });
                    }
                }
                arm_id if arm_id.starts_with("prj:") => {
                    // MAC-T3：项目 dev server 启停（start_project_inner 独立进程组，非阻塞）
                    let rest = arm_id.trim_start_matches("prj:").to_string();
                    let mut parts = rest.splitn(2, ':');
                    let (verb, id) = (
                        parts.next().unwrap_or("").to_string(),
                        parts.next().unwrap_or("").to_string(),
                    );
                    if !id.is_empty() {
                        let app = app.clone();
                        std::thread::spawn(move || {
                            let state = app.state::<crate::projects::ProjectsState>();
                            let dir = crate::projects::app_data_dir(&app);
                            let r = match verb.as_str() {
                                "start" => crate::projects::start_project_inner(&state, &dir, &id)
                                    .map(|_| ()),
                                "stop" => crate::projects::stop_inner(&state, &id).map(|_| ()),
                                _ => Ok(()),
                            };
                            let _ = r;
                        });
                    }
                }
                arm_id if arm_id.starts_with("bm:") => {
                    // MAC-T2：书签一键打开
                    if let Ok(idx) = arm_id.trim_start_matches("bm:").parse::<usize>() {
                        let app = app.clone();
                        std::thread::spawn(move || {
                            let dir = crate::projects::app_data_dir(&app);
                            let list: Vec<crate::settings::Bookmark> =
                                std::fs::read_to_string(dir.join("settings.json"))
                                    .ok()
                                    .and_then(|s| {
                                        serde_json::from_str::<crate::settings::Settings>(&s).ok()
                                    })
                                    .map(|s| s.bookmarks)
                                    .unwrap_or_default();
                            if let Some(b) = list.get(idx) {
                                let _ = crate::services::open_url(b.url.clone());
                            }
                        });
                    }
                }
                _ => {
                    if let Some(rest) = id.strip_prefix("svc:") {
                        let parts: Vec<&str> = rest.splitn(3, ':').collect();
                        if parts.len() == 2 {
                            // svc:action:id
                            let (action, svc) = (parts[0], parts[1]);
                            run_service_action(app, action, svc);
                        }
                    }
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// 托盘动作在后台线程执行 brew 命令，完成后广播刷新事件
fn run_service_action(app: &tauri::AppHandle, action: &str, id: &str) {
    let app = app.clone();
    let action = action.to_string();
    let id = id.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let ok = services::service_action_inner(&id, &action)
            .map(|v| v["ok"].as_bool().unwrap_or(false))
            .unwrap_or(false);
        if let Some(state) = app.try_state::<services::AppState>() {
            services::invalidate_catalog_cache(&state);
        }
        let _ = app.emit(
            "services://changed",
            serde_json::json!({ "id": id, "action": action, "ok": ok }),
        );
    });
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // FB：单实例锁——必须最先注册（Windows 实测可同时开两个进程：双托盘图标 +
        // 旧实例图标残留致「右键退出不干净」；二次启动改为唤起已有窗口）
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_main(app);
        }))
        .plugin(tauri_plugin_notification::init())
        // ⬆ updater 插件（v2）注册已暂缓：无 plugins.updater 配置时插件 setup 失败导致进程启动即退（r_260 观察）。
        // 启用步骤：①GitHub Secrets 配 TAURI_SIGNING_PRIVATE_KEY/PASSWORD ②tauri.conf.json 加 plugins.updater 段（pubkey 见 build.yml 注释）③此处恢复两行注册 ④Windows 测试机构建时也需签名密钥环境（届时与用户确认私钥分发方式）
        // （依赖 tauri-plugin-updater/process 已在 Cargo.toml；前端「检查更新」UI 已就绪，未启用时点击提示「更新服务未就绪」）
        .plugin(tauri_plugin_dialog::init())
        // AUTOSTART-APP：登录自启（mac=LaunchAgent / win=注册表 Run；无配置依赖，无 updater 式启动风险）
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .setup(|app| {
            app.manage(settings::init(app.handle()));
            app.manage(services::AppState::default());
            app.manage(sites::init(app.handle()));
            app.manage(projects::init(app.handle()));
            // 恢复上次的窗口位置/尺寸
            if let Some(win) = app.get_webview_window("main") {
                if let Some(b) = window_bounds::load_bounds(&projects::app_data_dir(app.handle())) {
                    use tauri::PhysicalPosition;
                    let _ = win.set_position(PhysicalPosition::new(b.x, b.y));
                }
            }
            setup_tray(app.handle())?;

            // WIN-IO 暖场（r17-67）：Get-Counter 首查注册表预热（后台线程 5s 后执行，免总览 IO 卡启动空白）
            #[cfg(windows)]
            sysinfo::warm_disk_counter();

            // 剪贴板历史采样线程（F2，开关在设置页）
            clipboard_watch::spawn_watcher();
            // 端口监听变更事件流（F6）
            port_watch::spawn_watcher();
            // 服务日志错误关键字告警（M7）
            log_alert::spawn_watcher();
            // 数据库定时备份（M12）
            db_backup::spawn_watcher();

            // 「默认组自动启动」：应用启动 3 秒后按组成员顺序启动（可选开关，默认关）
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    let dir = projects::app_data_dir(&handle);
                    let (enabled, gid) = settings::load_auto_start(&dir);
                    if !enabled {
                        return;
                    }
                    let Some(gid) = gid else { return };
                    let Some(group) = settings::load_groups(&dir).into_iter().find(|g| g.id == gid)
                    else {
                        return;
                    };
                    for sid in group.services {
                        let _ = services::service_action_inner(&sid, "start");
                        std::thread::sleep(std::time::Duration::from_millis(400));
                    }
                    crate::settings::record_service_event(&dir, &group.name, "auto-start", "auto", true);
                });
            }
            // 「配置文件变更监听」：notify 看护已知配置（含 /etc/hosts），外部改动入时间线
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    config_watch::watch_loop(handle);
                });
            }
            // 「每日自动体检」：启动 20s 后首查（当天未跑则跑一次落盘 reports/），此后每 30min 检查一次
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(20));
                    loop {
                        // 周一自动生成健康周报（L6，失败静默——非关键路径）
                        if let Ok(Some(weekly)) = diagnostics::auto_weekly_if_monday() {
                            let dir = projects::app_data_dir(&handle);
                            settings::record_service_event(&dir, "checkup", "weekly-report", "auto", true);
                            let _ = weekly;
                        }
                        if let Ok(Some((path, score, errors))) = diagnostics::auto_checkup_daily() {
                            let dir = projects::app_data_dir(&handle);
                            settings::record_service_event(&dir, "checkup", "auto-checkup", "auto", true);
                            // 告警：健康分低或存在 error 时通知前端（toast + 系统通知）并入时间线
                            if diagnostics::should_alert(score, errors) {
                                settings::record_service_event(&dir, "checkup", "auto-checkup 告警", "auto", true);
                                let _ = handle.emit(
                                    "checkup://alert",
                                    serde_json::json!({ "score": score, "errors": errors, "path": path }),
                                );
                                let dir2 = dir.clone();
                                let text = format!("健康分 {score}，{errors} 个 error\n报告：{path}");
                                notify::notify_async(&dir2, "StackDeck 自动体检告警", &text);
                            }
                        }
                        // 环境快照：每日导出 Brewfile（重装/迁移重建环境用）；与上次 diff 有增减则入时间线
                        if let Ok(Some((path, change))) = diagnostics::brew_snapshot_daily() {
                            let dir = projects::app_data_dir(&handle);
                            let action = if change.is_empty() {
                                "环境快照".to_string()
                            } else {
                                format!("环境快照 {change}")
                            };
                            settings::record_service_event(&dir, "brew", &action, "auto", true);
                            let _ = path;
                        }
                        std::thread::sleep(std::time::Duration::from_secs(30 * 60));
                    }
                });
            }
            // 「服务健康历史采样」：每 30s 后端采样 running 落盘 health.json（窗口隐藏/最小化也不断档；
            // 前端 poll 有 document.hidden 省电门槛，跨 Space 时会停摆，故采样不走前端）
            // 同线程每第 2 轮（60s）顺带采 CPU/内存写 metrics.json（cap 120 ≈2h，总览跨重启趋势）
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    let mut tick: u64 = 0;
                    loop {
                        if let Some(state) = handle.try_state::<services::AppState>() {
                            let dir = projects::app_data_dir(&handle);
                            let mut map = settings::load_health_from(&dir);
                            for group in services::build_catalog(&state) {
                                for svc in group.services {
                                    // FB：只采样「常驻且已安装」的服务——runtime（python/java 等
                                    // 非常驻）与未安装服务恒为 false，曾把健康条带污染成
                                    // 「近期停机 40 次」假数据；同时清掉历史误采样
                                    if svc.kind != "service" || !svc.installed {
                                        map.remove(&svc.id);
                                        continue;
                                    }
                                    map.entry(svc.id).or_default().push(svc.running);
                                }
                            }
                            let _ = settings::save_health_to(&dir, &map);
                            if tick.is_multiple_of(2) {
                                let (cpu, mem) = crate::sysinfo::cpu_mem_snapshot();
                                let load1 = crate::sysinfo::read_loadavg().map(|l| l.0);
                                // 网络速率（H11）：与上次采样的差值 / 间隔
                                let net_rate = (|| -> Option<(f64, f64)> {
                                    static LAST_NET: std::sync::Mutex<Option<(u64, u64, std::time::Instant)>> =
                                        std::sync::Mutex::new(None);
                                    let totals = crate::sysinfo::read_net_totals()?;
                                    let mut prev = LAST_NET.lock().ok()?;
                                    let dt = match *prev {
                                        Some((_, _, t)) => t.elapsed().as_secs_f64(),
                                        None => 0.0,
                                    };
                                    let rate = if dt > 1.0 {
                                        Some((
                                            (totals.0.saturating_sub(prev.map(|p| p.0).unwrap_or(totals.0))) as f64 / dt / 1024.0,
                                            (totals.1.saturating_sub(prev.map(|p| p.1).unwrap_or(totals.1))) as f64 / dt / 1024.0,
                                        ))
                                    } else {
                                        None
                                    };
                                    *prev = Some((totals.0, totals.1, std::time::Instant::now()));
                                    rate
                                })();
                                let mut list = settings::load_metrics_from(&dir);
                                list.push(settings::MetricsSample {
                                    ts_ms: std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map(|d| d.as_millis() as u64)
                                        .unwrap_or(0),
                                    cpu,
                                    mem,
                                    load1,
                                    net_rx: net_rate.map(|n| n.0),
                                    net_tx: net_rate.map(|n| n.1),
                                    // IO-1：磁盘 IO（iostat 采样窗口 MB/s → KB/s；Windows None）
                                    io_kb: crate::sysinfo::read_disk_io().map(|mb| mb * 1024.0),
                                });
                                settings::save_metrics_to(&dir, &mut list);

                                // 服务级资源历史持久化（I2）：运行中服务每 60s 采样
                                let catalog2 = services::build_catalog(&state);
                                let res = services::sample_running_resources(&catalog2);
                                if !res.is_empty() {
                                    let ts = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map(|d| d.as_millis() as u64)
                                        .unwrap_or(0);
                                    let mut rmap = settings::load_res_metrics_from(&dir);
                                    for (id, cpu, mb) in res {
                                        rmap.entry(id).or_default().push(settings::ResEntry { ts, cpu, mb });
                                    }
                                    settings::save_res_metrics_to(&dir, &mut rmap);
                                }
                            }
                        }
                        tick += 1;
                        std::thread::sleep(std::time::Duration::from_secs(30));
                    }
                });
            }
            // 「服务自动恢复看护」：30s 巡检，brew 标记 started 但进程死亡 → 连续两轮确认后自动 restart。
            // 防抖：连续 2 次（≈60s）异常才动作，避免正常启动过程被误判；同一服务 5 分钟冷却防止反复拉起。
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    use std::collections::{HashMap, HashSet};
                    const INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);
                    const COOLDOWN: std::time::Duration = std::time::Duration::from_secs(300);
                    let mut strikes: HashMap<String, u32> = HashMap::new();
                    let mut last_restart: HashMap<String, std::time::Instant> = HashMap::new();
                    loop {
                        std::thread::sleep(INTERVAL);
                        let dir = projects::app_data_dir(&handle);
                        let watch: HashSet<String> =
                            settings::load_auto_restart(&dir).into_iter().collect();
                        if watch.is_empty() {
                            continue;
                        }
                        let Some(state) = handle.try_state::<services::AppState>() else {
                            continue;
                        };
                        for group in services::build_catalog(&state) {
                            for svc in group.services {
                                if !watch.contains(&svc.id) {
                                    continue;
                                }
                                let broken = svc.brew_state == "started" && !svc.running;
                                if !broken {
                                    strikes.remove(&svc.id);
                                    continue;
                                }
                                let n = strikes.entry(svc.id.clone()).or_insert(0);
                                *n += 1;
                                if *n < 2 {
                                    continue;
                                }
                                // 冷却期内不再拉起（上次重启没救活，避免每 60s 反复重启）
                                if last_restart
                                    .get(&svc.id)
                                    .is_some_and(|t| t.elapsed() < COOLDOWN)
                                {
                                    continue;
                                }
                                strikes.insert(svc.id.clone(), 0);
                                last_restart.insert(svc.id.clone(), std::time::Instant::now());
                                let r = services::service_action_inner(&svc.id, "restart");
                                let ok = r.is_ok();
                                services::invalidate_catalog_cache(&state);
                                crate::settings::record_service_event(
                                    &dir,
                                    &svc.id,
                                    "auto restart",
                                    "watchdog",
                                    ok,
                                );
                                let _ = handle.emit(
                                    "watchdog://restart",
                                    serde_json::json!({ "id": svc.id, "ok": ok }),
                                );

                                notify::notify_async(
                                    &dir,
                                    "StackDeck 看护自动恢复",
                                    &format!("服务 {} 已自动重启（{}）", svc.id, if ok { "成功" } else { "失败" }),
                                );
                            }
                        }
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            services::get_catalog,
            services::service_action,
            services::install_service,
            services::scoop_uninstall,
            services::scoop_launch_suggestion,
            envfiles::dotenv_list,
            envfiles::dotenv_read,
            envfiles::dotenv_set,
            envfiles::dotenv_delete,
            envfiles::dotenv_apply,
            templates::env_templates_list,
            svc_diagnose::service_diagnose,
            cfgsnap::cfg_snapshots_list,
            cfgsnap::cfg_snapshot_read,
            cfgsnap::cfg_snapshot_restore,
            cfgsnap::cfg_snapshot_take,
            templates::env_template_apply,
            services::refresh_versions,
            services::app_info,
            services::list_versions,
            services::switch_version,
            services::service_resources,
            services::service_process_detail,
            services::open_url,
            ports::get_ports,
            ports::check_port,
            ports::kill_port,
            hosts::read_hosts,
            hosts::write_hosts,
            hosts::restore_hosts_backup,
            files::read_path,
            files::write_file,
            files::backup_file,
            config_check::service_config_check,
            diagnostics::selfheal_report_export,
            files::tail_file,
            files::reveal_path,
            files::open_text,
            files::copy_text,
            notify::webhook_test,
            notify::desktop_notify,
            diagnostics::reports_list,
            diagnostics::cleanup_old_reports,
            diagnostics::reports_delete,
            notify::notify_custom,
            settings::storage_usage,
            settings::res_metrics_load,
            sysinfo::get_sysinfo,
            settings::get_settings,
            settings::settings_reset,
            settings::check_release_latest,
            settings::first_run_check,
            settings::finish_first_run,
            settings::save_settings,
            settings::settings_export,
            settings::settings_import,
            settings::health_load,
            settings::metrics_load,
            settings::events_export,
            settings::list_backups,
            settings::delete_backup,
            settings::events_clear,
            settings::res_metrics_export_csv,
            settings::open_data_dir,
            probe::probe_port,
            sites::get_sites,
            sites::sites_reorder,
            sites::save_site,
            sites::delete_site,
            sites::toggle_site,
            sites::get_site_conf,
            sites::reload_nginx,
            sites::mkcert_info,
            sites::mkcert_install_ca,
            sites::mkcert_generate,
            sites::open_site_url,
            sites::sync_sites_hosts_cmd,
            sites::nginx_test,
            sites::site_conf_test,
            sites::nginx_log_dir,
            sites::analyze_access_log,
            crontab::get_crontab,
            crontab::schtasks_list,
            crontab::schtasks_task_action,
            services::scoop_setup,
            services::custom_path_set,
            services::custom_paths_list,
            services::service_qc_detail,
            services::service_config_start,
            services::win_group_script,
            crontab::schtasks_task_create,
            crontab::cron_snapshot_manual,
            crontab::cron_snapshots_list,
            crontab::crontab_validate,
            crontab::cron_snapshot_content,
            crontab::cron_snapshot_restore,
            crontab::save_crontab,
            crontab::describe_cron,
            crontab::cron_next_batch,
            projects::get_projects,
            projects::projects_git_status,
            projects::scan_projects,
            projects::save_project,
            projects::delete_project,
            projects::start_project,
            projects::stop_project,
            projects::project_log,
            envs::get_env_info_cmd,
            envs::env_var_set,
            envs::env_var_delete,
            envs::env_path_get,
            envs::env_path_set,
            envs::env_path_get_system,
            envs::env_path_set_system,
            envs::registry_current_cmd,
            envs::registry_set_cmd,
            settings::get_recent_events,
            data::export_data,
            data::import_data,
            netutil::ping_host,
            netutil::service_stats,
            netutil::dns_lookup,
            sysinfo::net_sample,
            sysinfo::disk_io_sample,
            files::shell_profiles,
            tools::hash_text,
            tools::hmac_text,
            tools::aes_gcm_encrypt,
            tools::aes_gcm_decrypt,
            tools::fake_data,
            tools::password_gen,
            tools::random_bytes,
            tools::snowflake_gen,
            tools::snowflake_parse,
            tools::file_hash,
            tools::file_base64,
            tools::files_hash_batch,
            tools::save_png_base64,
            diagnostics::run_diagnostics,
            diagnostics::diagnostic_bundle,
            diagnostics::health_weekly_export,
            diagnostics::support_bundle,
            redis_browser::redis_scan,
            redis_browser::redis_keyspace,
            redis_browser::redis_bigkeys,
            redis_browser::redis_get_value,
            redis_browser::redis_delete_key,
            redis_browser::redis_expire,
            php_ext::php_ext_list,
            db::db_health,
            db_backup::db_backup_run_now,
            db_backup::db_restore,
            projects::project_quick_create,
            projects::open_in_terminal,
            db_backup::db_backup_list,
            db_backup::db_backup_last_run,
            db_backup::db_backup_prune_preview,
            diagnostics::support_bundle_save_to,
            diagnostics::checkup_trend_export_csv,
            db::db_list,
            db::db_create,
            db::db_drop,
            svcport::svc_port_edit_info,
            svcport::svc_port_edit_save,
            certs::certs_list,
            aesmodes::aes_cbc_encrypt,
            aesmodes::aes_cbc_decrypt,
            aesmodes::aes_ecb_encrypt,
            national::sm3_text,
            national::sm4_cbc_encrypt,
            national::sm4_cbc_decrypt,
            national::jasypt_encrypt_text,
            national::jasypt_decrypt_text,
            national::json_field_encrypt,
            national::json_field_decrypt,
            national::sm2_keygen,
            national::sm2_sign,
            national::sm2_verify,
            aesmodes::aes_ecb_decrypt,
            aesmodes::random_key_hex,
            rsa_tool::rsa_generate,
            rsa_tool::rsa_encrypt,
            rsa_tool::rsa_decrypt,
            rsa_tool::rsa_sign,
            rsa_tool::rsa_verify,
            qr_tool::qr_decode_file,
            netproxy::proxy_status,
            netproxy::proxy_services,
            netproxy::proxy_enable,
            netproxy::proxy_disable,
            dnsmasq::dnsmasq_status,
            dnsmasq::dns_wildcard_save,
            dnsmasq::dnsmasq_install,
            dnsmasq::dns_resolver_wire,
            db_reset::db_reset_root_password,
            sqlite_tool::sqlite_list_tables,
            sqlite_tool::sqlite_table_count,
            sqlite_tool::sqlite_preview_rows,
            sqlite_tool::sqlite_table_schema,
            sqlite_tool::sqlite_backup,
            sqlite_tool::sqlite_query,
            env_tool::env_parse_text,
            env_tool::env_file_save,
            brew_maintain::brew_outdated,
            brew_maintain::brew_uninstall,
            brew_maintain::brew_prefix,
            brew_maintain::list_env_snapshots,
            brew_maintain::brew_restore,
            brew_maintain::brew_upgrade,
            brew_maintain::brew_cleanup_dry,
            brew_maintain::brew_cleanup_run,
            devcache::devcache_scan,
            devcache::devcache_clean,
            http_tool::http_request,
            jwt_tool::jwt_decode,
            jwt_tool::jwt_sign,
            diff_tool::text_diff,
            files::quick_look,
            yamltoml_tool::convert_format,
            envs::npm_globals_cmd,
            envs::npm_globals_upgrade,
            envs::composer_globals_cmd,
            diagnostics::save_checkup_report,
            diagnostics::list_checkup_reports,
            diagnostics::checkup_scores,
            diagnostics::checkup_diff_report,
            cron_expr::cron_next_times,
            clipboard_watch::clipboard_list,
            clipboard_watch::clipboard_clear,
            docker_cli::docker_containers,
            docker_cli::docker_logs,
            docker_cli::compose_projects,
            docker_cli::compose_project_containers,
            docker_cli::docker_container_action,
            docker_cli::docker_container_detail,
            docker_cli::docker_compose_action,
            docker_cli::docker_compose_logs,
            docker_cli::docker_daemon_status,
            docker_cli::docker_container_stats,
            mock_server::mock_server_start,
            mock_server::mock_server_stop,
            mock_server::mock_server_list,
            mock_server::mock_server_requests,
            mock_server::mock_server_clear,
            mock_server::mock_rule_add,
            mock_server::mock_rule_del,
            mock_server::mock_rule_list,
            launchd_list::launch_agents,
            disk_scan::disk_overview,
            disk_scan::disk_trash,
            cron_expr::cron_describe_expr,
            config_watch::watch_targets,
            httpshare::http_share_start,
            httpshare::http_share_stop,
            httpshare::http_share_status,
            httpshare::lan_urls,
            db_browser::db_tables,
            db_browser::db_table_count,
            db_browser::db_table_rows,
            db_browser::db_table_rows_export,
            db_browser::db_table_schema,
            db_browser::db_backup,
            db_browser::db_query,
            mongo_browser::mongo_dbs,
            mongo_browser::mongo_collections,
            mongo_browser::mongo_count,
            mongo_browser::mongo_docs,
            s3_browser::s3_buckets,
            s3_browser::s3_objects,
            s3_browser::s3_presign,
            hostprofile::hosts_profiles,
            hostprofile::hosts_profile_content,
            hostprofile::hosts_profile_import,
            hostprofile::hosts_profile_save,
            hostprofile::hosts_profile_read,
            hostprofile::hosts_profile_delete,
            php_ext::php_tuning_get,
            php_ext::php_tuning_set,
            php_ext::php_ext_toggle,
            tray::update_tray_menu,
            window_bounds::set_window_title,
        ])
        .on_window_event(|window, event| {
            // 点击关闭 = 隐藏到托盘（FlyEnv 同款行为），退出走托盘菜单
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // 保存窗口位置/尺寸，供下次启动恢复
                if let Ok(b) = window.outer_position() {
                    let size = window.outer_size().unwrap_or_default();
                    let bounds = window_bounds::WindowBounds {
                        x: b.x,
                        y: b.y,
                        width: size.width,
                        height: size.height,
                    };
                    let dir = projects::app_data_dir(window.app_handle());
                    let _ = window_bounds::save_bounds(&dir, &bounds);
                }
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            // 应用退出时终止全部项目 dev 进程（独立进程组，整组 TERM）
            if let tauri::RunEvent::Exit = event {
                if let Some(state) = _app.try_state::<projects::ProjectsState>() {
                    projects::kill_all(&state);
                }
            }
            // macOS：点叉隐藏后点 Dock 图标重新显示主窗口（Reopen 事件，应用仍在运行）
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { has_visible_windows, .. } = event {
                if !has_visible_windows {
                    if let Some(w) = _app.get_webview_window("main") {
                        let _ = w.unminimize();
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
            }
        });
}
