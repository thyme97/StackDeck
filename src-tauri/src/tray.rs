//! 托盘菜单：运行状态标记（●/○）与动态重建。
//! 注：#[tauri::command] 必须放在子模块（crate 根定义会触发 tauri 宏的宏名冲突）。

use std::path::Path;

use tauri::menu::{MenuBuilder, MenuItem, SubmenuBuilder};

/// 托盘展示的服务：与 catalog 自动同步，遵循可见性（None = 全部）与自定义排序
fn tray_services(enabled: &Option<Vec<String>>, order: &[String]) -> Vec<&'static crate::catalog::ServiceDef> {
    let ids: Vec<&str> = crate::catalog::SERVICES
        .iter()
        .filter(|s| s.kind == crate::catalog::Kind::Service)
        .filter(|s| match enabled {
            None => true,
            Some(list) => list.iter().any(|e| e == s.id),
        })
        .map(|s| s.id)
        .collect();
    crate::settings::order_services(ids, order)
        .into_iter()
        .filter_map(|id| crate::catalog::find(id))
        .collect()
}

/// 读取设置中的可见服务列表（None = 全部显示；空数组按旧存档迁移为 None）
pub fn read_enabled_pub(data_dir: &Path) -> Option<Vec<String>> {
    read_enabled(data_dir)
}

fn read_enabled(data_dir: &Path) -> Option<Vec<String>> {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("enabledServices").cloned())
        .and_then(|a| a.as_array().cloned())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
}

/// 托盘文案双语表（跟随设置里的 locale）
fn label(locale: &str, key: &str) -> &'static str {
    if locale == "en" {
        match key {
            "open" => "Open StackDeck",
            "quit" => "Quit",
            "start" => "Start",
            "stop" => "Stop",
            "restart" => "Restart",
            _ => "",
        }
    } else {
        match key {
            "open" => "打开 StackDeck",
            "quit" => "退出",
            "start" => "启动",
            "stop" => "停止",
            "proxyOn" => "系统代理：已开启（点击关闭）",
            "proxyOff" => "系统代理：未开启（点击打开）",
            "proxySetup" => "系统代理：未开启（先在工具箱配置）",
            _ => "重启",
        }
    }
}

/// 从应用数据目录的 settings.json 读语言设置（复用 settings::load_locale）
fn read_locale(data_dir: &Path) -> String {
    crate::settings::load_locale(data_dir)
}

/// 构建托盘菜单；运行中的服务标题带 ●，未运行带 ○
pub fn build_tray_menu(
    app: &tauri::AppHandle<tauri::Wry>,
    running: &[String],
    locale: &str,
    enabled: &Option<Vec<String>>,
    order: &[String],
    proxy_on: bool,
    proxy_has_last: bool,
) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", label(locale, "open"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", label(locale, "quit"), true, None::<&str>)?;
    let proxy_label = if proxy_on {
        label(locale, "proxyOn")
    } else if proxy_has_last {
        label(locale, "proxyOff")
    } else {
        label(locale, "proxySetup")
    };
    let proxy_item = MenuItem::with_id(app, "proxy:toggle", proxy_label, true, None::<&str>)?;
    let mut builder = MenuBuilder::new(app).item(&open).item(&proxy_item).separator();
    for def in tray_services(enabled, order) {
        let id = def.id;
        let marker = if running.iter().any(|r| r == id) { "●" } else { "○" };
        let mut sub = SubmenuBuilder::new(app, format!("{marker} {}", def.id));
        for action in ["start", "stop", "restart"] {
            let item = MenuItem::with_id(
                app,
                format!("svc:{action}:{id}"),
                label(locale, action),
                true,
                None::<&str>,
            )?;
            sub = sub.item(&item);
        }
        let submenu = sub.build()?;
        builder = builder.item(&submenu);
    }
    builder.separator().item(&quit).build()
}

/// 前端轮询目录后回传运行中服务 id 列表，刷新托盘菜单状态（含语言跟随）
#[tauri::command]
pub fn update_tray_menu(app: tauri::AppHandle, running: Vec<String>) -> Result<(), String> {
    let Some(tray) = app.tray_by_id("main-tray") else {
        return Ok(()); // 无托盘环境（如无头测试）直接忽略
    };
    let data_dir = crate::projects::app_data_dir(&app);
    let locale = read_locale(&data_dir);
    let enabled = read_enabled(&data_dir);
    let order = crate::settings::load_service_order(&data_dir);
    let (proxy_on, proxy_has_last) = crate::netproxy::tray_proxy_state();
    let menu = build_tray_menu(&app, &running, &locale, &enabled, &order, proxy_on, proxy_has_last)
        .map_err(|e| e.to_string())?;
    tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
    Ok(())
}
