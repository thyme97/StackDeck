//! 托盘菜单：运行状态标记（●/○）与动态重建。
//! 注：#[tauri::command] 必须放在子模块（crate 根定义会触发 tauri 宏的宏名冲突）。

use std::path::Path;

use tauri::menu::{MenuBuilder, MenuItem, SubmenuBuilder};
use tauri::Manager;

/// 托盘展示的服务：与 catalog 自动同步，遵循可见性（None = 全部）与自定义排序
fn tray_services(
    enabled: &Option<Vec<String>>,
    order: &[String],
) -> Vec<&'static crate::catalog::ServiceDef> {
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
/// MAC-T2：剪贴板菜单 label（换行/制表折空格，截 50 字符）
fn clip_label(text: &str) -> String {
    let flat = text.replace(['\r', '\n', '\t'], " ");
    let flat = flat.trim();
    if flat.chars().count() > 50 {
        let cut: String = flat.chars().take(50).collect();
        format!("{cut}…")
    } else {
        flat.to_string()
    }
}

fn label(locale: &str, key: &str) -> &'static str {
    if locale == "en" {
        match key {
            "open" => "Open StackDeck",
            "checkupNow" => "Run Health Check",
            "quit" => "Quit",
            "start" => "Start",
            "stop" => "Stop",
            "restart" => "Restart",
            "proxyOn" => "System Proxy: ON (click to disable)",
            "proxyOff" => "System Proxy: OFF (click to enable)",
            "proxySetup" => "System Proxy: OFF (configure in Toolbox first)",
            "recentClips" => "Recent Clips",
            "bookmarks" => "Bookmarks",
            "projects" => "Projects",
            _ => "",
        }
    } else {
        match key {
            "open" => "打开 StackDeck",
            "checkupNow" => "立即体检",
            "quit" => "退出",
            "start" => "启动",
            "stop" => "停止",
            "proxyOn" => "系统代理：已开启（点击关闭）",
            "proxyOff" => "系统代理：未开启（点击打开）",
            "proxySetup" => "系统代理：未开启（先在工具箱配置）",
            "recentClips" => "最近剪贴板",
            "bookmarks" => "书签",
            "projects" => "项目",
            _ => "重启",
        }
    }
}

/// 从应用数据目录的 settings.json 读语言设置（复用 settings::load_locale）
fn read_locale(data_dir: &Path) -> String {
    crate::settings::load_locale(data_dir)
}

/// 构建托盘菜单；运行中的服务标题带 ●，未运行带 ○
#[allow(clippy::too_many_arguments)] // 菜单数据平铺比 builder 更直观（同 catalog::def 惯例）
pub fn build_tray_menu(
    app: &tauri::AppHandle<tauri::Wry>,
    running: &[String],
    locale: &str,
    enabled: &Option<Vec<String>>,
    order: &[String],
    proxy_on: bool,
    proxy_has_last: bool,
    clips: &[String],
    bookmarks: &[(String, String)],
    projects: &[(String, String, bool)],
) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", label(locale, "open"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", label(locale, "quit"), true, None::<&str>)?;
    let checkup = MenuItem::with_id(
        app,
        "checkup",
        label(locale, "checkupNow"),
        true,
        None::<&str>,
    )?;
    let proxy_label = if proxy_on {
        label(locale, "proxyOn")
    } else if proxy_has_last {
        label(locale, "proxyOff")
    } else {
        label(locale, "proxySetup")
    };
    let proxy_item = MenuItem::with_id(app, "proxy:toggle", proxy_label, true, None::<&str>)?;
    let mut builder = MenuBuilder::new(app)
        .item(&open)
        .item(&checkup)
        .item(&proxy_item)
        .separator();
    // MAC-T2：最近剪贴板（前 3 条，点击复制回写）
    if !clips.is_empty() {
        let mut sub = SubmenuBuilder::new(app, label(locale, "recentClips"));
        for (i, c) in clips.iter().enumerate().take(3) {
            let item =
                MenuItem::with_id(app, format!("clip:{i}"), clip_label(c), true, None::<&str>)?;
            sub = sub.item(&item);
        }
        let sm = sub.build()?;
        builder = builder.item(&sm);
    }
    // MAC-T2：书签快捷（一键 open_url）
    if !bookmarks.is_empty() {
        let mut sub = SubmenuBuilder::new(app, label(locale, "bookmarks"));
        for (i, (blabel, _)) in bookmarks.iter().enumerate() {
            let item =
                MenuItem::with_id(app, format!("bm:{i}"), blabel.clone(), true, None::<&str>)?;
            sub = sub.item(&item);
        }
        let sm = sub.build()?;
        builder = builder.item(&sm);
    }
    // MAC-T3：项目 dev server 快捷启停（前 5 个）
    if !projects.is_empty() {
        let mut sub = SubmenuBuilder::new(app, label(locale, "projects"));
        for (name, id, running) in projects.iter().take(5) {
            let marker = if *running { "●" } else { "○" };
            let mut psub = SubmenuBuilder::new(app, format!("{marker} {name}"));
            for (verb, key) in [("start", "start"), ("stop", "stop")] {
                let item = MenuItem::with_id(
                    app,
                    format!("prj:{verb}:{id}"),
                    label(locale, key),
                    true,
                    None::<&str>,
                )?;
                psub = psub.item(&item);
            }
            let psm = psub.build()?;
            sub = sub.item(&psm);
        }
        let sm = sub.build()?;
        builder = builder.item(&sm);
    }
    for def in tray_services(enabled, order) {
        let id = def.id;
        let marker = if running.iter().any(|r| r == id) {
            "●"
        } else {
            "○"
        };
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
/// FB：菜单内容按签名去重——前端每 2~5s 轮询一次 set_menu，Windows 上用户正打开
/// 右键菜单时被重建会导致点击事件丢失（实测「右键无法完全退出」），内容未变不重建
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
    let clips: Vec<String> = crate::clipboard_watch::load_items()
        .into_iter()
        .take(3)
        .map(|i| i.text)
        .collect();
    let bookmarks: Vec<(String, String)> = std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<crate::settings::Settings>(&s).ok())
        .map(|s| s.bookmarks.into_iter().map(|b| (b.label, b.url)).collect())
        .unwrap_or_default();
    let projects = crate::projects::list_projects(&app.state::<crate::projects::ProjectsState>())
        .into_iter()
        .take(5)
        .map(|p| {
            (
                p.project.name.clone(),
                p.project.id.clone(),
                p.running.is_some(),
            )
        })
        .collect::<Vec<_>>();
    // FB：签名去重——全部菜单入参拼接，内容未变不重建（前端 2~5s 轮询一次，
    // Windows 上用户正打开右键菜单时 set_menu 会打断点击 →「右键无法完全退出」）
    let mut sig = running.join(",");
    sig.push('|');
    sig.push_str(&locale);
    sig.push('|');
    sig.push_str(&enabled.clone().unwrap_or_default().join(","));
    sig.push('|');
    sig.push_str(&order.join(","));
    sig.push('|');
    sig.push_str(&format!("{proxy_on}{proxy_has_last}"));
    sig.push('|');
    sig.push_str(&clips.join("\u{1}"));
    sig.push('|');
    sig.push_str(
        &bookmarks
            .iter()
            .map(|(l, u)| format!("{l}\u{2}{u}"))
            .collect::<Vec<_>>()
            .join("\u{1}"),
    );
    sig.push('|');
    sig.push_str(
        &projects
            .iter()
            .map(|(n, i, r)| format!("{n}\u{2}{i}\u{2}{r}"))
            .collect::<Vec<_>>()
            .join("\u{1}"),
    );
    if let Ok(mut last) = TRAY_MENU_SIG.lock() {
        if last.as_deref() == Some(sig.as_str()) {
            return Ok(());
        }
        *last = Some(sig);
    }
    let menu = build_tray_menu(
        &app,
        &running,
        &locale,
        &enabled,
        &order,
        proxy_on,
        proxy_has_last,
        &clips,
        &bookmarks,
        &projects,
    )
    .map_err(|e| e.to_string())?;
    tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
    Ok(())
}

/// 上次托盘菜单内容签名（update_tray_menu 跨调用去重用）
static TRAY_MENU_SIG: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

#[cfg(test)]
mod tray_tests {
    use super::*;

    #[test]
    fn test_clip_label() {
        assert_eq!(clip_label("hello"), "hello");
        assert_eq!(clip_label("a\nb\tc\rd"), "a b c d");
        let long = "x".repeat(80);
        let cut = clip_label(&long);
        assert!(cut.chars().count() == 51 && cut.ends_with('…'));
    }
}
