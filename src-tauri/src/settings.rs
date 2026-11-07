//! 设置持久化：存放在应用数据目录 settings.json。

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// 自定义服务定义（B4）：binary 支持绝对路径；process 空 = binary 文件名
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomServiceDef {
    pub id: String,
    pub name: String,
    pub binary: String,
    pub process: String,
    pub ports: Vec<u16>,
    pub data_dir: String,
    pub log_file: String,
}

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
    pub theme: String,  // dark | light | system
    pub locale: String, // zh | en
    pub refresh_sec: u32,
    /// 应用级环境变量覆盖：注入到项目 dev server 启动进程（不动 shell profile）
    pub env_overrides: std::collections::HashMap<String, String>,
    /// 服务可见性：None = 全部显示；Some(list) = 只显示列出的服务
    pub enabled_services: Option<Vec<String>>,
    /// 自定义启动组（总览页一键启停）
    pub service_groups: Vec<ServiceGroup>,
    /// 默认启动组 id（标记用途）
    pub default_group_id: Option<String>,
    /// 端口关注列表（星标端口，Ports 页置顶显示状态）
    pub watched_ports: Vec<u16>,
    /// 常用入口书签（总览页一键打开）
    pub bookmarks: Vec<Bookmark>,
    /// 应用启动时自动启动默认启动组（默认关闭）
    #[serde(default)]
    pub auto_start_group: bool,
    /// 界面缩放：small | standard | large
    #[serde(default = "default_ui_scale")]
    pub ui_scale: String,
    /// 服务自动恢复看护名单（watchdog：brew 标记 started 但进程死亡时自动重启；空 = 关闭）
    #[serde(default)]
    pub auto_restart: Vec<String>,
    /// 剪贴板历史采样开关（F2）
    #[serde(default = "default_true_watch")]
    pub clipboard_watch: bool,
    /// 配置文件变更监听（外部改动入事件时间线；默认开）
    #[serde(default = "default_true_watch")]
    pub watch_config_changes: bool,
    /// 服务卡片自定义排序（id 顺序表，未列出的排末尾）
    #[serde(default)]
    pub service_order: Vec<String>,
    /// 目录分享：上次分享的目录（连续性）
    #[serde(default)]
    pub share_dir: String,
    /// 服务自定义覆盖（id → 字段名 → 值；schema 见 catalog::override_schema）
    #[serde(default)]
    pub service_overrides:
        std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    /// 服务备注（id → 文本；详情信息 tab 编辑）
    #[serde(default)]
    pub service_notes: std::collections::HashMap<String, String>,
    /// 项目收藏置顶（J1：id 列表，Projects 页置顶排序）
    #[serde(default)]
    pub pinned_projects: Vec<String>,
    /// 主题色（L2：空 = 默认 accent；#RRGGBB 覆盖 --accent）
    #[serde(default)]
    pub accent_color: String,
    /// 桌面系统通知（watchdog 恢复/体检告警等；默认开）
    #[serde(default = "default_true_watch")]
    pub desktop_notify: bool,
    /// webhook 触发筛选：仅推送失败类事件（watch 端口恢复等 up 类事件静默；默认 false = 全推）
    #[serde(default)]
    pub notify_only_failures: bool,
    /// 勿扰时段（QUIET-1：23:00–08:00 桌面系统通知静音——时间线/webhook 照常；默认关）
    #[serde(default)]
    pub quiet_hours: bool,
    /// 通知 webhook URL（空 = 关闭；告警外送）
    #[serde(default)]
    pub notify_webhook: String,
    /// webhook 消息格式：feishu | dingtalk | slack
    #[serde(default)]
    pub notify_webhook_kind: String,
    /// 日志错误关键字告警开关（M7，默认开）
    #[serde(default = "default_true_watch")]
    pub log_alert_enabled: bool,
    /// 首次启动向导已完成（M45：serde 缺省 true=老用户跳过；Default 新装=false 触发）
    #[serde(default = "default_true_watch")]
    pub onboarded: bool,
    /// 数据库定时备份（M12）：开关 / 每日执行小时(0-23) / 每 family 保留份数
    #[serde(default)]
    pub db_backup_enabled: bool,
    #[serde(default = "default_db_backup_hour")]
    pub db_backup_hour: u32,
    #[serde(default = "default_db_backup_keep")]
    pub db_backup_keep: u32,
    /// 自定义服务（B4：用户注册的任意服务，只读纳管）
    #[serde(default)]
    pub custom_services: Vec<CustomServiceDef>,
}

fn default_true_watch() -> bool {
    true
}

fn default_ui_scale() -> String {
    "standard".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub id: String,
    pub label: String,
    pub url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            locale: "zh".into(),
            refresh_sec: 5,
            env_overrides: std::collections::HashMap::new(),
            clipboard_watch: true,
            desktop_notify: true,
            notify_only_failures: false,
            quiet_hours: false,
            enabled_services: None,
            service_groups: vec![],
            default_group_id: None,
            watched_ports: vec![],
            bookmarks: vec![],
            auto_start_group: false,
            ui_scale: "standard".into(),
            auto_restart: vec![],
            watch_config_changes: true,
            service_order: vec![],
            share_dir: String::new(),
            service_overrides: std::collections::HashMap::new(),
            service_notes: std::collections::HashMap::new(),
            pinned_projects: Vec::new(),
            accent_color: String::new(),
            notify_webhook: String::new(),
            notify_webhook_kind: "feishu".into(),
            log_alert_enabled: true,
            onboarded: false,
            db_backup_enabled: false,
            db_backup_hour: 3,
            db_backup_keep: 7,
            custom_services: vec![],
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
    if value
        .enabled_services
        .as_ref()
        .map(|v| v.is_empty())
        .unwrap_or(false)
    {
        value.enabled_services = None;
    }
    SettingsState {
        path,
        value: Mutex::new(value),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceEvent {
    pub timestamp_ms: u64,
    pub service: String,
    pub action: String,
    pub source: String,
    pub ok: bool,
}

fn events_path(data_dir: &std::path::Path) -> std::path::PathBuf {
    data_dir.join("events.json")
}

pub fn record_service_event(
    data_dir: &std::path::Path,
    service: &str,
    action: &str,
    source: &str,
    ok: bool,
) {
    let mut events: Vec<ServiceEvent> = std::fs::read_to_string(events_path(data_dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    events.push(ServiceEvent {
        timestamp_ms: ts,
        service: service.into(),
        action: action.into(),
        source: source.into(),
        ok,
    });
    let len = events.len();
    if len > 200 {
        events = events.split_off(len - 200);
    }
    if let Ok(json) = serde_json::to_string_pretty(&events) {
        let _ = std::fs::write(events_path(data_dir), json);
    }
}

pub fn load_service_events(data_dir: &std::path::Path, count: usize) -> Vec<ServiceEvent> {
    let mut events: Vec<ServiceEvent> = std::fs::read_to_string(events_path(data_dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    events.reverse();
    events.into_iter().take(count).collect()
}

/// 事件 → CSV（纯函数；ISO 时间列便于表格排序，值内逗号/引号/换行转义）
pub fn events_to_csv(events: &[ServiceEvent]) -> String {
    let mut out = String::from("time,service,action,source,ok\n");
    for e in events {
        let secs = (e.timestamp_ms / 1000) as i64;
        let (y, m, d, h, mi, sec) = crate::diagnostics::ymd_hms(secs.max(0) as u64);
        let esc = |v: &str| {
            if v.contains(',') || v.contains('"') || v.contains('\n') {
                format!("\"{}\"", v.replace('"', "\"\""))
            } else {
                v.to_string()
            }
        };
        out.push_str(&format!(
            "{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{sec:02},{},{},{},{}\n",
            esc(&e.service),
            esc(&e.action),
            esc(&e.source),
            e.ok
        ));
    }
    out
}

/// 导出事件时间线 CSV 到 dest，返回路径
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub mtime_ms: u64,
}

/// 备份目录（MCP 自动命名与手动导入共用）
pub fn backups_dir() -> std::path::PathBuf {
    crate::mcp_data_dir().join("backups")
}

/// 列出 backups/ 下的 .sql/.db 备份（mtime 倒序）
#[tauri::command(async)]
pub fn list_backups() -> Vec<BackupEntry> {
    list_backups_in(&backups_dir())
}

pub fn list_backups_in(dir: &std::path::Path) -> Vec<BackupEntry> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut out: Vec<BackupEntry> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if !(name.ends_with(".sql") || name.ends_with(".db")) {
                return None;
            }
            let md = e.metadata().ok()?;
            let mtime_ms = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            Some(BackupEntry {
                name,
                path: e.path().to_string_lossy().into_owned(),
                size: md.len(),
                mtime_ms,
            })
        })
        .collect();
    out.sort_by(|a, b| b.mtime_ms.cmp(&a.mtime_ms).then(b.name.cmp(&a.name)));
    out
}

/// 删除备份（路径必须位于 backups/ 目录内，防误删任意文件）
#[tauri::command(async)]
pub fn delete_backup(path: String) -> Result<usize, String> {
    let dir = backups_dir();
    let p = std::path::Path::new(&path);
    let canonical = p.canonicalize().map_err(|e| format!("文件不存在: {e}"))?;
    let dir_canonical = std::fs::create_dir_all(&dir)
        .map(|_| dir.canonicalize().unwrap_or(dir.clone()))
        .map_err(|e| e.to_string())?;
    if !canonical.starts_with(&dir_canonical) {
        return Err("只允许删除 backups/ 目录内的文件".into());
    }
    let size = std::fs::metadata(&canonical).map(|m| m.len()).unwrap_or(0);
    std::fs::remove_file(&canonical).map_err(|e| format!("删除失败: {e}"))?;
    Ok(size as usize)
}

#[tauri::command(async)]
pub fn events_export(dest: String) -> Result<String, String> {
    let dir = crate::mcp_data_dir();
    let events = load_service_events(&dir, 200);
    let csv = events_to_csv(&events);
    std::fs::write(&dest, csv).map_err(|e| format!("写入失败: {e}"))?;
    Ok(format!("{dest}（{} 条）", events.len()))
}

/// 清空事件时间线，返回删除条数
#[tauri::command(async)]
pub fn events_clear() -> Result<usize, String> {
    let dir = crate::mcp_data_dir();
    let events: Vec<ServiceEvent> = std::fs::read_to_string(events_path(&dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let n = events.len();
    std::fs::write(events_path(&dir), "[]").map_err(|e| format!("写入失败: {e}"))?;
    record_service_event(&dir, "events", "已清空", "config", true);
    Ok(n)
}

/// 从数据目录读启动组定义（MCP 等非前端场景使用）
/// UPD-2：查 GitHub 最新 Release tag（curl_bin 跨平台；匿名 API 60 次/时足够手动检查）
#[tauri::command(async)]
pub fn check_release_latest() -> Result<String, String> {
    let out = std::process::Command::new(crate::util::curl_bin())
        .args([
            "-s",
            "--max-time",
            "8",
            "-H",
            "Accept: application/vnd.github+json",
            "https://api.github.com/repos/thyme97/StackDeck/releases/latest",
        ])
        .output()
        .map_err(|e| format!("请求失败: {e}"))?;
    if !out.status.success() {
        return Err(format!("GitHub API 响应异常（{}）", out.status));
    }
    crate::util::parse_tag_name(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| "响应中未找到 tag_name".into())
}

/// 恢复默认设置（M105）：备份当前 settings.json 后移除，下次加载走 Default；返回备份路径
#[tauri::command(async)]
pub fn settings_reset(app: tauri::AppHandle) -> Result<String, String> {
    let dir = crate::projects::app_data_dir(&app);
    let path = dir.join("settings.json");
    if !path.exists() {
        return Ok("already-default".into());
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let bak = dir.join(format!("settings-backup-{ts}.json"));
    std::fs::rename(&path, &bak).map_err(|e| format!("备份失败: {e}"))?;
    Ok(bak.to_string_lossy().into_owned())
}

pub fn load_groups(data_dir: &std::path::Path) -> Vec<ServiceGroup> {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.service_groups)
        .unwrap_or_default()
}

/// 从数据目录读语言设置（托盘等非前端场景使用）
/// 读取「默认组自动启动」配置：auto_start_group && defaultGroupId
pub fn load_auto_start(data_dir: &std::path::Path) -> (bool, Option<String>) {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| (s.auto_start_group, s.default_group_id))
        .unwrap_or((false, None))
}

fn default_db_backup_hour() -> u32 {
    3
}

fn default_db_backup_keep() -> u32 {
    7
}

/// 数据库定时备份配置（M12）：(enabled, hour, keep)
pub fn load_db_backup(data_dir: &std::path::Path) -> (bool, u32, u32) {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| (s.db_backup_enabled, s.db_backup_hour, s.db_backup_keep))
        .unwrap_or((false, 3, 7))
}

/// 日志错误关键字告警开关（M7；缺省开启）
pub fn load_log_alert(data_dir: &std::path::Path) -> bool {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.log_alert_enabled)
        .unwrap_or(true)
}

pub fn load_locale(data_dir: &std::path::Path) -> String {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.locale)
        .unwrap_or_else(|| "zh".into())
}

/// 从数据目录读服务覆盖表（build_catalog / MCP 共用）
pub fn load_service_overrides(
    data_dir: &std::path::Path,
) -> std::collections::HashMap<String, std::collections::HashMap<String, String>> {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.service_overrides)
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// 服务健康历史持久化（跨重启条带不断档）：health.json，id → 采样布尔表（最新在右）
// ---------------------------------------------------------------------------

/// 每服务采样上限（前端展示 40，落盘多留余量）
pub const HEALTH_CAP: usize = 120;

/// 采样表裁剪：每服务只留最近 cap 条（纯函数）
pub fn trim_health(
    mut map: std::collections::HashMap<String, Vec<bool>>,
    cap: usize,
) -> std::collections::HashMap<String, Vec<bool>> {
    for v in map.values_mut() {
        if v.len() > cap {
            let keep = v.split_off(v.len() - cap);
            *v = keep;
        }
    }
    map
}

pub fn load_health_from(dir: &std::path::Path) -> std::collections::HashMap<String, Vec<bool>> {
    std::fs::read_to_string(dir.join("health.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_health_to(
    dir: &std::path::Path,
    map: &std::collections::HashMap<String, Vec<bool>>,
) -> Result<(), String> {
    let trimmed = trim_health(map.clone(), HEALTH_CAP);
    let json = serde_json::to_string(&trimmed).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("health.json"), json).map_err(|e| format!("写入失败: {e}"))
}

#[tauri::command]
pub fn health_load() -> std::collections::HashMap<String, Vec<bool>> {
    load_health_from(&crate::mcp_data_dir())
}

/// 系统指标历史（cpu%, mem%）：metrics.json，最新在右，cap 120（≈2h @60s）
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
pub struct MetricsSample {
    pub ts_ms: u64,
    pub cpu: Option<f64>,
    pub mem: f64,
    /// 系统负载 1 分钟（G6，旧数据缺省）
    #[serde(default)]
    pub load1: Option<f64>,
    /// 网络下行/上行速率 KB/s（H11，旧数据缺省）
    #[serde(default)]
    pub net_rx: Option<f64>,
    #[serde(default)]
    pub net_tx: Option<f64>,
    /// 磁盘 IO 速率 KB/s（IO-1，旧数据缺省）
    #[serde(default)]
    pub io_kb: Option<f64>,
}

pub const METRICS_CAP: usize = 120;

pub fn load_metrics_from(dir: &std::path::Path) -> Vec<MetricsSample> {
    std::fs::read_to_string(dir.join("metrics.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_metrics_to(dir: &std::path::Path, list: &mut Vec<MetricsSample>) {
    if list.len() > METRICS_CAP {
        let keep = list.split_off(list.len() - METRICS_CAP);
        *list = keep;
    }
    if let Ok(json) = serde_json::to_string(list) {
        let _ = std::fs::write(dir.join("metrics.json"), json);
    }
}

/// 系统指标历史（总览跨重启趋势）
#[tauri::command]
pub fn metrics_load() -> Vec<MetricsSample> {
    load_metrics_from(&crate::mcp_data_dir())
}

/// 端口合并纯函数：def 在前，override 追加去重（单测）
pub fn merge_ports(def_ports: &[u16], extra: &[u16]) -> Vec<u16> {
    let mut out = def_ports.to_vec();
    for p in extra {
        if *p != 0 && !out.contains(p) {
            out.push(*p);
        }
    }
    out
}

/// 服务排序纯函数：按 order 索引排，未列出的保尾随原相对顺序（单测）
pub fn order_services<'a>(mut list: Vec<&'a str>, order: &[String]) -> Vec<&'a str> {
    list.sort_by_key(|id| order.iter().position(|o| o == id).unwrap_or(usize::MAX));
    list
}

/// 从数据目录读服务顺序（托盘菜单跟随）
pub fn load_service_order(data_dir: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.service_order)
        .unwrap_or_default()
}

/// 读自定义服务定义（build_catalog 合并用）
pub fn load_custom_services(dir: &std::path::Path) -> Vec<CustomServiceDef> {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.custom_services)
        .unwrap_or_default()
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ResEntry {
    pub ts: u64,
    pub cpu: f32,
    pub mb: f32,
}

pub const RES_CAP: usize = 120;

/// 截尾保留最近 RES_CAP 条（纯函数）
pub fn trim_res(v: &mut Vec<ResEntry>) {
    if v.len() > RES_CAP {
        let cut = v.len() - RES_CAP;
        v.drain(0..cut);
    }
}

pub type ResMap = std::collections::HashMap<String, Vec<ResEntry>>;

pub fn load_res_metrics_from(dir: &std::path::Path) -> ResMap {
    std::fs::read_to_string(dir.join("res_metrics.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// 服务资源历史导出 CSV（M30）：时间(本地无时区, 用 epoch 秒) + cpu% + mem MB
#[tauri::command(async)]
pub fn res_metrics_export_csv(id: String, dest: String) -> Result<String, String> {
    if dest.trim().is_empty() {
        return Err("路径为空".into());
    }
    let dir = crate::mcp_data_dir();
    let map = load_res_metrics_from(&dir);
    let entries = map.get(&id).cloned().unwrap_or_default();
    let mut csv = String::from("epoch_sec,cpu_pct,mem_mb\n");
    for e in entries {
        csv.push_str(&format!("{},{:.1},{:.1}\n", e.ts, e.cpu, e.mb));
    }
    std::fs::write(&dest, csv).map_err(|e| format!("写入失败: {e}"))?;
    Ok(dest)
}

pub fn save_res_metrics_to(dir: &std::path::Path, map: &mut ResMap) {
    for v in map.values_mut() {
        trim_res(v);
    }
    if let Ok(json) = serde_json::to_string(map) {
        let _ = std::fs::write(dir.join("res_metrics.json"), json);
    }
}

/// 读取单服务资源历史（I2 命令）
#[tauri::command(async)]
pub fn res_metrics_load(id: String) -> Vec<ResEntry> {
    load_res_metrics_from(&crate::mcp_data_dir())
        .get(&id)
        .cloned()
        .unwrap_or_default()
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DirUsage {
    pub name: String,
    pub bytes: u64,
    pub is_dir: bool,
}

/// 存储占用（H24）：数据目录一级条目体积（目录递归求和），按大小降序
#[tauri::command(async)]
pub fn storage_usage() -> Vec<DirUsage> {
    let dir = crate::mcp_data_dir();
    let mut out: Vec<DirUsage> = vec![];
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let path = e.path();
            let is_dir = path.is_dir();
            let bytes = if is_dir {
                crate::diagnostics::dir_size(&path)
            } else {
                e.metadata().map(|m| m.len()).unwrap_or(0)
            };
            out.push(DirUsage {
                name: e.file_name().to_string_lossy().into_owned(),
                bytes,
                is_dir,
            });
        }
    }
    out.sort_by_key(|u| std::cmp::Reverse(u.bytes));
    out
}

/// 读通知配置（webhook URL + 格式；URL 空 = 关闭）
pub fn load_notify(dir: &std::path::Path) -> (String, String) {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| {
            (
                s.notify_webhook,
                if s.notify_webhook_kind.is_empty() {
                    "feishu".into()
                } else {
                    s.notify_webhook_kind
                },
            )
        })
        .unwrap_or_default()
}

/// 读剪贴板采样开关（默认开）
pub fn load_clipboard_watch(dir: &std::path::Path) -> bool {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.clipboard_watch)
        .unwrap_or(true)
}

/// 从数据目录读看护名单（watchdog 线程每轮从盘上读，改设置即时生效）
pub fn load_auto_restart(data_dir: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(data_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|s| s.auto_restart)
        .unwrap_or_default()
}

/// 首次启动检测（G1）：settings.json 不存在即首启
#[tauri::command(async)]
pub fn first_run_check() -> bool {
    let p = crate::mcp_data_dir().join("settings.json");
    !p.exists()
}

/// 完成向导：落盘默认 settings（含用户选择的主题/语言），首启状态即清除
#[tauri::command(async)]
pub fn finish_first_run(theme: String, locale: String) -> Result<(), String> {
    let dir = crate::mcp_data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let p = dir.join("settings.json");
    if p.exists() {
        return Ok(()); // 已有设置不动
    }
    let s = Settings {
        theme,
        locale,
        ..Settings::default()
    };
    let json = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    std::fs::write(&p, json).map_err(|e| format!("写入失败: {e}"))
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
    // 配置变更时间线
    if let Some(dir) = state.path.parent() {
        record_service_event(dir, "settings", "save", "config", true);
    }
    Ok(())
}

/// 打开应用数据目录（Finder / 资源管理器）
#[tauri::command]
pub fn open_data_dir(app: AppHandle) -> Result<(), String> {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(target_os = "windows")]
    return crate::util::open_with_system(&dir.to_string_lossy())
        .map(|_| ())
        .map_err(|e| e.to_string());
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("/usr/bin/open")
            .arg(dir.to_string_lossy().as_ref())
            .output()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 设置/站点 导入导出（P3，重装/迁移一键搬家）
// ---------------------------------------------------------------------------

/// 迁移打包结构：设置 + 站点列表（含分组/覆盖/顺序等全部字段）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExportBundle {
    pub app: String,
    pub version: u32,
    pub settings: Settings,
    pub sites: Vec<crate::sites::Site>,
    /// M46：v2 起携带项目列表；v1 旧文件导入时缺省为空（向后兼容）
    #[serde(default)]
    pub projects: Vec<crate::projects::Project>,
    /// M47：v2 起携带 Hosts 方案（名称, 内容）
    #[serde(default)]
    pub hosts_profiles: Vec<(String, String)>,
}

impl Default for ExportBundle {
    fn default() -> Self {
        Self {
            app: "StackDeck".into(),
            version: 2,
            settings: Settings::default(),
            sites: vec![],
            projects: vec![],
            hosts_profiles: vec![],
        }
    }
}

/// bundle → JSON（纯函数，单测覆盖往返）
pub fn bundle_to_json(bundle: &ExportBundle) -> Result<String, String> {
    serde_json::to_string_pretty(bundle).map_err(|e| format!("序列化失败: {e}"))
}

/// JSON → bundle（纯函数：非法文件在此拒绝）
pub fn parse_bundle(text: &str) -> Result<ExportBundle, String> {
    let bundle: ExportBundle =
        serde_json::from_str(text).map_err(|e| format!("文件格式无效: {e}"))?;
    if bundle.app != "StackDeck" {
        return Err(format!("不是 StackDeck 导出文件（app={}）", bundle.app));
    }
    Ok(bundle)
}

/// 导出设置+站点到 dest（JSON）
#[tauri::command(async)]
pub fn settings_export(dest: String, app: AppHandle) -> Result<String, String> {
    let settings = app.state::<SettingsState>().value.lock().unwrap().clone();
    let sites = crate::sites::load_sites(&app.state::<crate::sites::SitesState>().path);
    let projects = crate::projects::load_projects_for(&app);
    let hosts_profiles = crate::hostprofile::list_profile_contents();
    let bundle = ExportBundle {
        app: "StackDeck".into(),
        version: 2,
        settings,
        sites,
        projects,
        hosts_profiles,
    };
    let json = bundle_to_json(&bundle)?;
    std::fs::write(&dest, json).map_err(|e| format!("写入失败: {e}"))?;
    Ok(format!("{dest}（站点 {} 个）", bundle.sites.len()))
}

/// 从 src 导入设置+站点（覆盖现有，含事件时间线记录）
#[tauri::command(async)]
pub fn settings_import(src: String, app: AppHandle) -> Result<String, String> {
    let text = std::fs::read_to_string(&src).map_err(|e| format!("读取失败: {e}"))?;
    let bundle = parse_bundle(&text)?;
    // 1) settings.json 落盘 + 内存 state 同步（即时生效）
    {
        let state = app.state::<SettingsState>();
        let json = serde_json::to_string_pretty(&bundle.settings).map_err(|e| e.to_string())?;
        std::fs::write(&state.path, json).map_err(|e| format!("写入失败: {e}"))?;
        *state.value.lock().unwrap() = bundle.settings;
    }
    // 2) sites.json 覆盖
    {
        let state = app.state::<crate::sites::SitesState>();
        let json = serde_json::to_string_pretty(&bundle.sites).map_err(|e| e.to_string())?;
        std::fs::write(&state.path, json).map_err(|e| format!("写入失败: {e}"))?;
    }
    // 2.5) Hosts 方案落盘（M47：空则不动本地）
    for (name, content) in &bundle.hosts_profiles {
        let _ = crate::hostprofile::save_profile_content(name, content);
    }
    // 3) projects.json 覆盖（M46：v1 旧包 projects 为空则不动本地）
    if !bundle.projects.is_empty() {
        let path = app
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| std::path::PathBuf::from("."))
            .join("projects.json");
        crate::projects::save_projects(&path, &bundle.projects).map_err(|e| e.to_string())?;
    }
    if let Ok(dir) = app.path().app_data_dir() {
        record_service_event(&dir, "settings", "import", "config", true);
    }
    Ok(format!(
        "已导入（站点 {} 个、项目 {} 个），重启托盘/界面即生效",
        bundle.sites.len(),
        bundle.projects.len()
    ))
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_trim_res() {
        let mut v: Vec<ResEntry> = (0..150)
            .map(|i| ResEntry {
                ts: i as u64,
                cpu: i as f32,
                mb: 1.0,
            })
            .collect();
        trim_res(&mut v);
        assert_eq!(v.len(), RES_CAP);
        assert_eq!(v[0].ts, 30);
        assert_eq!(v.last().unwrap().ts, 149);
    }
    use super::*;

    #[test]
    fn test_list_and_guard_backups() {
        let dir = std::env::temp_dir().join(format!("stackdeck-backups-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("mydb-20261031-120000.sql"), "x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(dir.join("app-20261101.db"), "yy").unwrap();
        std::fs::write(dir.join("readme.txt"), "n").unwrap(); // 非备份忽略
        let list = list_backups_in(&dir);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "app-20261101.db"); // 最新在前
        assert_eq!(list[1].size, 1);
        // 空目录
        assert!(list_backups_in(&std::env::temp_dir().join("stackdeck-backups-none")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_metrics_roundtrip_and_cap() {
        let dir = std::env::temp_dir().join(format!("stackdeck-metrics-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut list: Vec<MetricsSample> = (0..130)
            .map(|i| MetricsSample {
                ts_ms: i as u64 * 60000,
                cpu: Some(12.5),
                mem: 60.0 + i as f64 / 10.0,
                load1: Some(2.0 + i as f64 / 50.0),
                net_rx: None,
                net_tx: None,
                io_kb: None,
            })
            .collect();
        save_metrics_to(&dir, &mut list);
        let back = load_metrics_from(&dir);
        assert_eq!(back.len(), METRICS_CAP);
        assert_eq!(back[0].ts_ms, 10 * 60000); // 最早的 10 条被裁掉
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_events_to_csv() {
        let ev = |ts: u64, service: &str, action: &str, source: &str, ok: bool| ServiceEvent {
            timestamp_ms: ts,
            service: service.into(),
            action: action.into(),
            source: source.into(),
            ok,
        };
        let csv = events_to_csv(&[
            ev(1_767_225_600_123, "mysql", "start", "manual", true),
            ev(
                1_767_225_601_000,
                "nginx",
                "配置变更 a, b.conf",
                "watch",
                false,
            ),
        ]);
        let lines: Vec<&str> = csv.trim().lines().collect();
        assert_eq!(lines[0], "time,service,action,source,ok");
        assert!(lines[1].starts_with("2026-01-01 00:00:00,mysql,start,manual,true"));
        // 含逗号动作被引号包裹转义
        assert!(lines[2].contains("\"配置变更 a, b.conf\"") && lines[2].ends_with(",false"));
    }

    #[test]
    fn test_merge_ports() {
        assert_eq!(merge_ports(&[6379], &[6380, 6379, 0]), vec![6379, 6380]);
        assert_eq!(merge_ports(&[], &[11211]), vec![11211]);
        assert_eq!(merge_ports(&[80], &[]), vec![80]);
    }

    #[test]
    fn test_order_services() {
        let list = vec!["nginx", "redis", "mysql", "php"];
        let order = vec!["mysql".to_string(), "redis".to_string()];
        let sorted = order_services(list, &order);
        // order 内的按索引在前，未列出的保原相对顺序在后
        assert_eq!(sorted, vec!["mysql", "redis", "nginx", "php"]);
        assert_eq!(order_services(vec!["a", "b"], &[]), vec!["a", "b"]);
    }

    #[test]
    fn test_settings_roundtrip() {
        let s = Settings {
            desktop_notify: true,
            notify_only_failures: false,
            quiet_hours: false,
            clipboard_watch: true,
            pinned_projects: Vec::new(),
            accent_color: String::new(),
            theme: "light".into(),
            locale: "en".into(),
            refresh_sec: 10,
            env_overrides: std::collections::HashMap::new(),
            enabled_services: Some(vec!["redis".into()]),
            watched_ports: vec![],
            bookmarks: vec![],
            service_groups: vec![ServiceGroup {
                id: "g1".into(),
                name: "dev".into(),
                services: vec!["redis".into(), "mysql".into()],
            }],
            default_group_id: Some("g1".into()),
            auto_start_group: true,
            ui_scale: "large".into(),
            auto_restart: vec!["redis".into()],
            watch_config_changes: true,
            service_order: vec!["redis".into(), "mysql".into()],
            share_dir: "/tmp/share".into(),
            service_overrides: std::collections::HashMap::new(),
            service_notes: std::collections::HashMap::from([(
                "redis".to_string(),
                "主缓存".to_string(),
            )]),
            log_alert_enabled: true,
            onboarded: true,
            db_backup_enabled: false,
            db_backup_hour: 3,
            db_backup_keep: 7,
            custom_services: vec![CustomServiceDef {
                id: "myapp".into(),
                name: "My App".into(),
                binary: "/usr/local/bin/myapp".into(),
                process: "myapp".into(),
                ports: vec![8080],
                data_dir: "/tmp/myapp".into(),
                log_file: String::new(),
            }],
            notify_webhook: "https://open.feishu.cn/open-apis/bot/v2/hook/xxx".into(),
            notify_webhook_kind: "feishu".into(),
        };
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.theme, "light");
        assert_eq!(back.refresh_sec, 10);
        assert!(back.auto_start_group);
        assert_eq!(back.ui_scale, "large");
        assert_eq!(back.auto_restart, vec!["redis"]);
        assert!(back.watch_config_changes);
        assert_eq!(back.service_order, vec!["redis", "mysql"]);
        assert_eq!(back.share_dir, "/tmp/share");
        assert_eq!(
            back.service_notes.get("redis").map(String::as_str),
            Some("主缓存")
        );
        assert_eq!(back.notify_webhook_kind, "feishu");
        assert_eq!(back.custom_services.len(), 1);
        assert_eq!(back.custom_services[0].id, "myapp");
        // 新字段缺省反序列化：auto_start_group=false, ui_scale=standard
        let legacy: Settings =
            serde_json::from_str("{\"theme\":\"dark\",\"locale\":\"zh\",\"refresh_sec\":5}")
                .unwrap();
        assert!(!legacy.auto_start_group);
        assert_eq!(legacy.ui_scale, "standard");
    }

    #[test]
    fn test_settings_default_on_partial_json() {
        let s: Settings = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(s.locale, "zh");
        assert_eq!(s.refresh_sec, 5);
    }

    #[test]
    fn test_health_persist_roundtrip_and_trim() {
        let dir = std::env::temp_dir().join(format!("stackdeck-health-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut map = std::collections::HashMap::new();
        map.insert("redis".to_string(), vec![true, false, true]);
        save_health_to(&dir, &map).unwrap();
        let back = load_health_from(&dir);
        assert_eq!(back.get("redis").unwrap(), &vec![true, false, true]);
        // 空目录返回空表
        assert!(load_health_from(&std::env::temp_dir().join("stackdeck-health-none")).is_empty());
        // 裁剪：只留最近 cap 条
        let big = std::collections::HashMap::from([(
            "mysql".to_string(),
            (0..150).map(|i| i % 2 == 0).collect::<Vec<bool>>(),
        )]);
        let trimmed = trim_health(big, HEALTH_CAP);
        let v = trimmed.get("mysql").unwrap();
        assert_eq!(v.len(), HEALTH_CAP);
        assert!(!v[v.len() - 1]); // 第 149 条：149 % 2 != 0
        assert!(v[0]); // 第 30 条：30 % 2 == 0
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_export_bundle_roundtrip() {
        let mut bundle = ExportBundle {
            app: "StackDeck".into(),
            version: 2,
            settings: Settings {
                refresh_sec: 9,
                service_overrides: std::collections::HashMap::new(),
                ..Settings::default()
            },
            projects: vec![],
            hosts_profiles: vec![],
            sites: vec![crate::sites::Site {
                id: "s1".into(),
                domain: "a.test".into(),
                ..crate::sites::Site::default()
            }],
        };
        bundle.settings.service_order = vec!["redis".into()];
        let json = bundle_to_json(&bundle).unwrap();
        let back = parse_bundle(&json).unwrap();
        assert_eq!(back.version, 2);
        // v1 旧包兼容：无 projects 字段 → 缺省为空
        let old = r#"{"app":"StackDeck","version":1,"settings":{},"sites":[]}"#;
        assert_eq!(parse_bundle(old).unwrap().projects.len(), 0);
        assert_eq!(back.settings.refresh_sec, 9);
        assert_eq!(back.settings.service_order, vec!["redis"]);
        assert_eq!(back.sites.len(), 1);
        assert_eq!(back.sites[0].domain, "a.test");
        // 旧格式（缺新字段）也能吃（serde default）
        let legacy =
            parse_bundle(r#"{"app":"StackDeck","version":1,"settings":{},"sites":[]}"#).unwrap();
        assert_eq!(legacy.settings.refresh_sec, 5);
        // 非本应用文件拒绝
        assert!(parse_bundle(r#"{"app":"Other","version":1,"settings":{},"sites":[]}"#).is_err());
        assert!(parse_bundle("not json").is_err());
    }
}

/// 最近服务事件（总览页「最近动态」卡）
#[tauri::command]
pub fn get_recent_events(
    app: tauri::AppHandle,
    count: Option<usize>,
) -> Result<Vec<ServiceEvent>, String> {
    use tauri::Manager;
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    Ok(load_service_events(&dir, count.unwrap_or(10)))
}
