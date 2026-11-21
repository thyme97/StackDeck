//! 诊断体检引擎：纯函数检查器（输入快照数据 → 输出问题清单），可单测、GUI 与 MCP 共用。
//! 检查器按「严重级别 + 可修复动作」输出，修复动作由前端映射到已有命令。

use serde::Serialize;
use std::path::PathBuf;

use crate::envs::{get_env_info, EnvInfo};
use crate::services::CatalogGroup;
use crate::settings::ServiceGroup;
use crate::sites::Site;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub id: String,
    /// error | warn | info
    pub severity: String,
    pub title: String,
    pub detail: String,
    /// 可修复动作 id（前端映射到命令），无则不可一键修复
    pub fix_id: Option<String>,
    pub fix_arg: Option<String>,
}

fn issue(
    id: &str,
    severity: &str,
    title: String,
    detail: String,
    fix_id: Option<&str>,
    fix_arg: Option<String>,
) -> DiagnosticIssue {
    DiagnosticIssue {
        id: id.to_string(),
        severity: severity.to_string(),
        title,
        detail,
        fix_id: fix_id.map(|s| s.to_string()),
        fix_arg,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticReport {
    pub score: u32,
    pub issues: Vec<DiagnosticIssue>,
}

/// 检查 1：服务 brew error 态
fn check_service_errors(catalog: &[CatalogGroup], out: &mut Vec<DiagnosticIssue>) {
    for g in catalog {
        for s in &g.services {
            if s.installed && s.brew_state == "error" {
                out.push(issue(
                    &format!("svc-error-{}", s.id),
                    "error",
                    format!("服务 {} 状态异常（brew error）", s.id),
                    "Homebrew 服务处于 error 状态，尝试重启该服务；若仍失败请查看其日志。".into(),
                    Some("restart-service"),
                    Some(s.id.clone()),
                ));
            }
        }
    }
}

/// 检查 2：PHP 站点但 php 未运行
fn check_php_sites(sites: &[Site], catalog: &[CatalogGroup], out: &mut Vec<DiagnosticIssue>) {
    let php_running = catalog
        .iter()
        .flat_map(|g| &g.services)
        .find(|s| s.id == "php")
        .map(|s| s.running)
        .unwrap_or(false);
    let php_installed = catalog
        .iter()
        .flat_map(|g| &g.services)
        .find(|s| s.id == "php")
        .map(|s| s.installed)
        .unwrap_or(false);
    if !php_installed {
        return;
    }
    for s in sites {
        if s.enabled && s.php && !php_running {
            out.push(issue(
                "php-not-running",
                "error",
                "PHP 服务未运行，PHP 站点会 502".to_string(),
                format!("站点 {} 使用 PHP 但 php/php-fpm 未启动。", s.domain),
                Some("start-php"),
                None,
            ));
            return; // 一条即可
        }
    }
}

/// 检查 3：启用站点域名未注册 hosts
fn check_hosts_registered(sites: &[Site], hosts_raw: &str, out: &mut Vec<DiagnosticIssue>) {
    let registered: Vec<String> = crate::hosts::parse_hosts(hosts_raw)
        .iter()
        .filter(|e| e.enabled)
        .flat_map(|e| {
            let mut v = vec![e.hostname.clone()];
            v.extend(e.aliases.iter().cloned());
            v
        })
        .collect();
    let missing: Vec<String> = sites
        .iter()
        .filter(|s| s.enabled && !registered.contains(&s.domain))
        .map(|s| s.domain.clone())
        .collect();
    if !missing.is_empty() {
        out.push(issue(
            "hosts-missing",
            "warn",
            format!("{} 个站点域名未注册到 hosts", missing.len()),
            format!("以下域名无法本地解析：{}。可一键同步。", missing.join(", ")),
            Some("sync-hosts"),
            None,
        ));
    }
}

/// 检查 4：启动组成员未安装
fn check_group_members(
    groups: &[ServiceGroup],
    catalog: &[CatalogGroup],
    out: &mut Vec<DiagnosticIssue>,
) {
    for g in groups {
        for id in &g.services {
            let info = catalog
                .iter()
                .flat_map(|cg| &cg.services)
                .find(|s| &s.id == id);
            let installed = info.map(|s| s.installed).unwrap_or(false);
            if !installed {
                out.push(issue(
                    &format!("group-missing-{}-{}", g.id, id),
                    "warn",
                    format!("启动组「{}」包含未安装的服务 {}", g.name, id),
                    "一键启动该组时会跳过或失败，请先安装或从组中移除。".into(),
                    None,
                    None,
                ));
            }
        }
    }
}

/// 检查 5：端口冲突（多个服务声明同一端口且都在监听）
fn check_port_conflicts(catalog: &[CatalogGroup], out: &mut Vec<DiagnosticIssue>) {
    use std::collections::HashMap;
    let mut port_owner: HashMap<u16, String> = HashMap::new();
    for g in catalog {
        for s in &g.services {
            if !s.running {
                continue;
            }
            for p in &s.listening_ports {
                match port_owner.get(p) {
                    Some(first) => {
                        if first != &s.id {
                            out.push(issue(
                                &format!("port-conflict-{p}"),
                                "warn",
                                format!("端口 {} 被多个服务同时声明监听", p),
                                format!(
                                    "{} 与 {} 均声明使用端口 {}，请确认实际归属。",
                                    first, s.id, p
                                ),
                                None,
                                None,
                            ));
                        }
                    }
                    None => {
                        port_owner.insert(*p, s.id.clone());
                    }
                }
            }
        }
    }
}

/// 检查 6：PATH 失效目录
fn check_path(env: &EnvInfo, out: &mut Vec<DiagnosticIssue>) {
    let missing: Vec<String> = env
        .path_dirs
        .iter()
        .filter(|d| !d.exists)
        .map(|d| d.dir.clone())
        .collect();
    if !missing.is_empty() {
        out.push(issue(
            "path-missing",
            "info",
            format!("PATH 中有 {} 个失效目录", missing.len()),
            format!(
                "以下目录已不存在：{}。建议从 shell 配置中移除。",
                missing.join(", ")
            ),
            Some("copy-path-hint"),
            None,
        ));
    }
    // 重复条目（M130）：同一路径多次出现提示合并
    let mut seen = std::collections::HashSet::new();
    let mut dups: Vec<String> = env
        .path_dirs
        .iter()
        .filter(|d| !seen.insert(d.dir.clone()))
        .map(|d| d.dir.clone())
        .collect();
    dups.sort();
    dups.dedup();
    if !dups.is_empty() {
        out.push(issue(
            "path-duplicate",
            "info",
            format!("PATH 中有 {} 个重复目录", dups.len()),
            format!(
                "以下目录重复出现：{}。建议在 shell 配置中合并去重。",
                dups.join(", ")
            ),
            None,
            None,
        ));
    }
}

/// 检查 7：磁盘剩余空间（占位：由调用方传入可用字节，None 跳过）
fn check_disk(free_bytes: Option<u64>, out: &mut Vec<DiagnosticIssue>) {
    if let Some(free) = free_bytes {
        let free_gb = free as f64 / 1024.0 / 1024.0 / 1024.0;
        if free_gb < 10.0 {
            out.push(issue(
                "disk-low",
                "error",
                format!("磁盘剩余空间不足 10GB（{:.1} GB）", free_gb),
                "磁盘空间过低会影响数据库与日志写入，请清理空间。".into(),
                None,
                None,
            ));
        }
    }
}

/// 检查 8：启用站点 SSL=true 但证书缺失（不做文件检查，交由 mkcert 状态判断由前端补足，这里只提示组合）。
/// 检查 9：重复 hosts 条目
fn check_host_duplicates(hosts_raw: &str, out: &mut Vec<DiagnosticIssue>) {
    use std::collections::HashSet;
    let mut seen: HashSet<String> = HashSet::new();
    let mut dups: Vec<String> = vec![];
    for e in crate::hosts::parse_hosts(hosts_raw) {
        if !e.enabled {
            continue;
        }
        let key = format!("{} {}", e.ip, e.hostname);
        if seen.contains(&key) && !dups.contains(&key) {
            dups.push(key.clone());
        }
        seen.insert(key);
    }
    if !dups.is_empty() {
        out.push(issue(
            "hosts-duplicate",
            "warn",
            format!("hosts 中有 {} 条重复条目", dups.len()),
            format!(
                "重复条目：{}。重复解析不影响结果但建议清理。",
                dups.join("；")
            ),
            None,
            None,
        ));
    }
}

/// 检查 10：nginx/caddy 未安装但存在启用站点
fn check_server_missing(sites: &[Site], catalog: &[CatalogGroup], out: &mut Vec<DiagnosticIssue>) {
    let installed_ids: Vec<&str> = catalog
        .iter()
        .flat_map(|g| &g.services)
        .filter(|s| s.installed)
        .map(|s| s.id.as_str())
        .collect();
    for s in sites {
        if !s.enabled {
            continue;
        }
        let server_installed = installed_ids.contains(&s.server.as_str());
        if !server_installed {
            out.push(issue(
                &format!("server-missing-{}", s.id),
                "error",
                format!("站点 {} 的 Web 服务器（{}）未安装", s.domain, s.server),
                "启用站点需要对应的 Web 服务器，请先安装或停用该站点。".into(),
                None,
                None,
            ));
        }
    }
}

/// 运行全部检查器
/// 检查 10：自定义覆盖路径不存在（用户登记的配置/日志/数据目录）
fn check_override_paths(
    overrides: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    out: &mut Vec<DiagnosticIssue>,
) {
    let home = dirs::home_dir()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    for (svc, fields) in overrides {
        for (key, value) in fields {
            let value = crate::util::expand_home(value.trim()).replace('~', &home);
            if value.is_empty() || std::path::Path::new(&value).exists() {
                continue;
            }
            out.push(issue(
                &format!("override-missing-{svc}-{key}"),
                "warn",
                format!("{svc} 自定义 {key} 路径不存在"),
                format!("覆盖登记的路径 {value} 尚未创建——检查脚本/配置是否写对，或在服务「自定义」tab 修正"),
                None,
                None,
            ));
        }
    }
}

/// 备份目录体积阈值（1GB）
pub const BACKUPS_SIZE_WARN: u64 = 1024 * 1024 * 1024;

/// 目录总大小（递归，纯函数式遍历）
pub fn dir_size(dir: &std::path::Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0;
    for e in rd.flatten() {
        let Ok(md) = e.metadata() else { continue };
        if md.is_dir() {
            total += dir_size(&e.path());
        } else {
            total += md.len();
        }
    }
    total
}

/// 检查 14：备份目录体积过大（MCP 自动命名备份会持续累积）
fn check_backups_size(out: &mut Vec<DiagnosticIssue>) {
    let dir = crate::settings::backups_dir();
    let size = dir_size(&dir);
    if size < BACKUPS_SIZE_WARN {
        return;
    }
    out.push(issue(
        "backups-size",
        "info",
        format!("备份目录过大（{} GB）", size / 1024 / 1024 / 1024),
        format!(
            "数据库备份目录 {} 已超过 1GB，可在设置页「备份文件」清理旧备份。",
            dir.display()
        ),
        None,
        None,
    ));
}

/// 检查 13：服务日志文件过大（>500MB 提示清理）
pub const LOG_SIZE_WARN: u64 = 500 * 1024 * 1024;

fn check_log_sizes(catalog: &[CatalogGroup], out: &mut Vec<DiagnosticIssue>) {
    for g in catalog {
        for svc in &g.services {
            for log in &svc.logs {
                if !log.exists {
                    continue;
                }
                let Ok(md) = std::fs::metadata(&log.path) else {
                    continue;
                };
                let size = md.len();
                if size < LOG_SIZE_WARN {
                    continue;
                }
                out.push(issue(
                    &format!("log-size-{}", svc.id),
                    "info",
                    format!("服务 {} 日志过大（{} MB）", svc.id, size / 1024 / 1024),
                    format!(
                        "日志文件 {} 已超过 500MB，建议轮转或清理（brew 服务可查看对应配置是否缺少轮转）。",
                        log.path
                    ),
                    None,
                    None,
                ));
            }
        }
    }
}

/// 检查 12：enabled 站点根目录不存在（访问即 403/404）
fn check_site_roots(sites: &[Site], out: &mut Vec<DiagnosticIssue>) {
    for site in sites {
        if !site.enabled || site.mode == "proxy" || site.root.is_empty() {
            continue;
        }
        if std::path::Path::new(&site.root).is_dir() {
            // 检查 19（H20）：目录存在但没有首页文件——nginx autoindex 默认关闭，访问根路径会 403
            let has_index = ["index.html", "index.htm", "index.php"]
                .iter()
                .any(|f| std::path::Path::new(&site.root).join(f).exists());
            if !has_index {
                out.push(issue(
                    &format!("site-no-index-{}", site.domain),
                    "info",
                    format!("站点 {} 根目录没有首页文件", site.domain),
                    format!(
                        "{} 中未找到 index.html / index.htm / index.php——nginx 默认不开 autoindex，访问根路径会 403。确认入口文件名或放置首页。",
                        site.root
                    ),
                    None,
                    None,
                ));
            }
            continue;
        }
        out.push(issue(
            &format!("site-root-missing-{}", site.domain),
            "warn",
            format!("站点 {} 根目录不存在", site.domain),
            format!(
                "已启用站点的根目录 {} 不存在（静态访问会 403/404）——确认目录已创建或修正站点配置。",
                site.root
            ),
            None,
            None,
        ));
    }
}

/// 各服务登记的自定义端口（Port kind 字段，逗号拆值，0 忽略）
fn custom_ports_map(
    overrides: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
) -> std::collections::HashMap<String, std::collections::HashSet<u16>> {
    use std::collections::HashMap;
    let mut map: HashMap<String, std::collections::HashSet<u16>> = HashMap::new();
    for (svc, fields) in overrides {
        let schema = crate::catalog::override_schema(svc);
        for (key, value) in fields {
            let is_port = schema
                .iter()
                .any(|f| f.key == key && matches!(f.kind, crate::catalog::OverrideKind::Port))
                || key.to_lowercase().contains("port");
            if !is_port {
                continue;
            }
            for part in value.split(',') {
                if let Ok(p) = part.trim().parse::<u16>() {
                    if p > 0 {
                        map.entry(svc.clone()).or_default().insert(p);
                    }
                }
            }
        }
    }
    map
}

/// 检查 11：跨服务自定义端口登记冲突（声明层面，与运行时监听冲突检查互补）
fn check_override_port_conflicts(
    overrides: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    out: &mut Vec<DiagnosticIssue>,
) {
    use std::collections::HashMap;
    let customs = custom_ports_map(overrides);
    // 端口 → 登记它的服务列表
    let mut port_owners: HashMap<u16, Vec<String>> = HashMap::new();
    for (svc, ports) in &customs {
        for p in ports {
            let owners = port_owners.entry(*p).or_default();
            if !owners.iter().any(|o| o == svc) {
                owners.push(svc.clone());
            }
        }
    }
    for (port, owners) in port_owners {
        if owners.len() < 2 {
            continue;
        }
        out.push(issue(
            &format!("override-port-conflict-{port}"),
            "warn",
            format!("端口 {} 被多个服务登记", port),
            format!(
                "{} 均在自定义覆盖中登记了端口 {}——探活归属可能混淆，请确认是否为预期配置。",
                owners.join("、"),
                port
            ),
            None,
            None,
        ));
    }
}

/// 报告目录体积阈值（50MB）
pub const REPORTS_SIZE_WARN: u64 = 50 * 1024 * 1024;

/// 检查 16：体检报告目录体积过大（auto-checkup + 手动导出累积）
fn check_reports_size(out: &mut Vec<DiagnosticIssue>) {
    let dir = crate::mcp_data_dir().join("reports");
    let size = dir_size(&dir);
    if size < REPORTS_SIZE_WARN {
        return;
    }
    out.push(issue(
        "reports-size",
        "info",
        format!("体检报告目录过大（{} MB）", size / 1024 / 1024),
        format!(
            "报告目录 {} 已超过 50MB——自动体检每日一份会持续累积，可清理旧报告（保留最近几份即可）。",
            dir.display()
        ),
        Some("cleanup-old-reports"),
        None,
    ));
}

/// 检查 15：自定义端口在监听但归属进程未知（info，提示脚本实例确认）
fn check_port_attribution(
    catalog: &[CatalogGroup],
    overrides: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    out: &mut Vec<DiagnosticIssue>,
) {
    let customs = custom_ports_map(overrides);
    for g in catalog {
        for svc in &g.services {
            let Some(ports) = customs.get(&svc.id) else {
                continue;
            };
            for pp in &svc.port_processes {
                if !ports.contains(&pp.port) {
                    continue;
                }
                if pp.process.is_empty() || pp.process == "unknown" || pp.process == "未知" {
                    out.push(issue(
                        &format!("port-attribution-{}-{}", svc.id, pp.port),
                        "info",
                        format!("{} 自定义端口 {} 在监听但归属进程未知", svc.id, pp.port),
                        "探活发现该端口有监听但无法归属到具体进程——可能是脚本启动实例。可在服务「自定义」确认端口登记，或用 `lsof -i :端口` 核对。".to_string(),
                        None,
                        None,
                    ));
                }
            }
        }
    }
}

/// 检查 18：crontab 5 段表达式语法错误（warn，复用 cron_expr::parse_cron）
fn check_crontab_syntax(cron_raw: &str, out: &mut Vec<DiagnosticIssue>) {
    for (i, line) in cron_raw.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with('@') {
            continue;
        }
        let fields: Vec<&str> = l.split_whitespace().collect();
        if fields.len() < 5 {
            continue; // 环境变量行/残缺行不在此判定
        }
        let expr = fields[..5].join(" ");
        if crate::cron_expr::parse_cron(&expr).is_err() {
            out.push(issue(
                &format!("crontab-syntax-{}", i + 1),
                "warn",
                format!("crontab 第 {} 行表达式无法解析", i + 1),
                format!("表达式「{expr}」不是合法的 5 段 cron 表达式，对应任务可能不会按预期触发。可在「计划任务」页核对。").to_string(),
                None,
                None,
            ));
        }
    }
}

/// 检查 25：关注端口无监听（watchedPorts 中的端口当前没有任何 LISTEN——早期预警）
/// 与 port_watch（变化外送）互补：watch 是事件流，此检查是当前状态快照
fn check_watched_ports(out: &mut Vec<DiagnosticIssue>) {
    let watched: Vec<u16> = std::fs::read_to_string(crate::mcp_data_dir().join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<crate::settings::Settings>(&s).ok())
        .map(|s| s.watched_ports)
        .unwrap_or_default();
    if watched.is_empty() {
        return;
    }
    let listening: Vec<u16> = crate::ports::get_ports().iter().map(|e| e.port).collect();
    let missing: Vec<u16> = watched
        .iter()
        .filter(|p| !listening.contains(p))
        .copied()
        .collect();
    if missing.is_empty() {
        return;
    }
    let list = missing
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join("、");
    out.push(issue(
        "watched-ports-down",
        "info",
        format!("{} 个关注端口当前无监听", missing.len()),
        format!("关注列表中的端口 {list} 当前没有任何进程监听——对应服务可能未启动或端口配置已变更。可在「端口」页复核。"),
        None,
        None,
    ));
}

/// 检查 24：crontab 备份陈旧（非空 crontab 且无快照或超 90 天 → info + 一键快照修复）
fn check_cron_backup(cron_raw: &str, out: &mut Vec<DiagnosticIssue>) {
    if cron_raw.trim().is_empty() {
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = crate::crontab::latest_snapshot_mtime()
        .map(|m| now.saturating_sub(m) / 86400)
        .unwrap_or(u64::MAX);
    if days < 90 {
        return;
    }
    let (title, fix) = if days == u64::MAX {
        ("crontab 尚无备份快照".to_string(), true)
    } else {
        (format!("crontab 已 {days} 天未备份"), true)
    };
    out.push(issue(
        "cron-backup-stale",
        "info",
        title,
        "计划任务是手工维护的重要资产，仅在保存时自动快照。建议立即生成当前快照（滚动保留 5 份）。"
            .to_string(),
        if fix { Some("cron-snapshot-now") } else { None },
        None,
    ));
}

/// 检查 23：自启项数量审计（纯函数；跨平台数据源 launch_agents：mac=LaunchAgents / win=注册表 Run 键）
fn autostart_issue(count: usize) -> Option<DiagnosticIssue> {
    if count > 40 {
        Some(issue(
            "autostart-many",
            "warn",
            format!("开机自启项较多（{count} 项）"),
            "自启项过多会拖慢开机并占用后台资源。建议到「工具箱-环境-自启动清单」复核，确认无误的可从对应机制移除。".to_string(),
            None,
            None,
        ))
    } else {
        None
    }
}

/// 检查 26：开发缓存堆积（devcache_scan 复用；现有项总量 > 5 GB → info）
fn devcache_issue(total_mb: u64) -> Option<DiagnosticIssue> {
    if total_mb <= 5120 {
        return None;
    }
    Some(issue(
        "devcache-bulk",
        "info",
        format!("开发缓存堆积 {} GB", total_mb.div_ceil(1024)),
        "npm/pip/yarn 等包管理缓存总量已超过 5 GB。工具箱「缓存清理」可按项查看并安全清理，不影响已安装的项目依赖。".to_string(),
        Some("devcache-clean"),
        None,
    ))
}

/// 检查 27：Docker 退出容器堆积（exited > 10 → info；未装/daemon 不可达由调用方得 0 自然跳过）
fn docker_zombie_issue(exited: usize) -> Option<DiagnosticIssue> {
    if exited <= 10 {
        return None;
    }
    Some(issue(
        "docker-zombie",
        "info",
        format!("Docker 退出容器堆积（{exited} 个）"),
        "exited 容器会占用磁盘并干扰 docker ps 视野。到「工具箱-容器-Docker」可按容器删除，或 `docker container prune` 一键清空（注意会移除所有已停止容器）。".to_string(),
        Some("docker-clean"),
        None,
    ))
}

/// 检查 17：Docker CLI 已装但 daemon 未运行（info——容器/Compose 管理不可用）
fn check_docker_daemon(out: &mut Vec<DiagnosticIssue>) {
    if crate::docker_cli::docker_bin().is_none() {
        return; // 未装 Docker 不提示（不算问题）
    }
    if crate::docker_cli::daemon_ok() {
        return;
    }
    out.push(issue(
        "docker-daemon-down",
        "info",
        "Docker 已安装但 daemon 未运行".to_string(),
        "Docker CLI 存在但守护进程未启动——容器浏览与 Compose 项目管理暂不可用。启动 Docker Desktop 后即可正常使用。".to_string(),
        None,
        None,
    ));
}

/// 纯函数（M11）：监听地址是否非回环（通配/局域网暴露）
fn is_wildcard_addr(addr: &str) -> bool {
    let a = addr.trim_start_matches('*');
    a.starts_with(':') || a.starts_with("0.0.0.0") || a.starts_with("[::]") || a == "*"
}

/// 检查 20（M11）：托管服务端口以通配地址监听 → info 级安全提示（不影响健康分）
fn check_wildcard_listeners(catalog: &[CatalogGroup], out: &mut Vec<DiagnosticIssue>) {
    let entries = crate::ports::get_ports();
    for e in entries.iter().filter(|e| is_wildcard_addr(&e.addr)) {
        let Some(owner) = catalog
            .iter()
            .flat_map(|g| &g.services)
            .find(|s| s.running && s.listening_ports.contains(&e.port))
        else {
            continue; // 非托管服务端口不提示（Ports 页已有地址列）
        };
        out.push(issue(
            &format!("wildcard-listen-{}", e.port),
            "info",
            format!("服务 {} 的端口 {} 对局域网开放监听", owner.id, e.port),
            format!("监听地址 {}（0.0.0.0/:: 通配）——同网段设备可直接访问。若仅本机使用，建议将服务配置改为绑定 127.0.0.1。", e.addr),
            None,
            None,
        ));
    }
}

/// 纯函数（M2）：单张证书 → 体检问题。过期=error，30 天内到期=warn，正常=None
fn cert_issue(
    domain: &str,
    expired: bool,
    expiring_soon: bool,
    end_date: &str,
) -> Option<DiagnosticIssue> {
    if expired {
        Some(issue(
            "cert-expired",
            "error",
            format!("站点 {domain} 的 SSL 证书已过期"),
            format!("证书已于 {end_date} 过期，浏览器将直接拒绝访问——请在站点页点击 SSL 徽标重新签发（mkcert）。"),
            Some("regen-cert"),
            Some(domain.to_string()),
        ))
    } else if expiring_soon {
        Some(issue(
            "cert-expiring",
            "warn",
            format!("站点 {domain} 的 SSL 证书 30 天内到期"),
            format!("证书到期时间 {end_date}，到期后浏览器将报证书错误——建议尽快重新签发（mkcert 有效期约 2~3 年）。"),
            Some("regen-cert"),
            Some(domain.to_string()),
        ))
    } else {
        None
    }
}

/// 检查 19（M2）：启用 SSL 的站点，其证书已过期或 30 天内到期（复用 certs 的 openssl -checkend 判定）
fn check_cert_expiry(sites: &[crate::sites::Site], out: &mut Vec<DiagnosticIssue>) {
    let certs = crate::certs::list_certs();
    for s in sites.iter().filter(|s| s.ssl) {
        if let Some(c) = certs.iter().find(|c| c.domain == s.domain) {
            if let Some(i) = cert_issue(&s.domain, c.expired, c.expiring_soon, &c.end_date) {
                out.push(i);
            }
        }
    }
}

/// 服务健康周报聚合（L4，纯函数）：最近 N 天每服务可用率与停机次数
pub fn health_weekly_rows(
    health: &std::collections::HashMap<String, Vec<bool>>,
    catalog: &[CatalogGroup],
    days: usize,
) -> Vec<(String, usize, usize, f64)> {
    use std::collections::HashMap;
    let names: HashMap<&str, &str> = catalog
        .iter()
        .flat_map(|g| g.services.iter().map(|s| (s.id.as_str(), s.id.as_str())))
        .collect();
    let per_day = 2880usize; // 30s 采样 × 86400s
    let window = days.saturating_mul(per_day);
    let mut rows: Vec<(String, usize, usize, f64)> = vec![];
    for (id, samples) in health {
        let tail: Vec<bool> = samples.iter().rev().take(window).rev().copied().collect();
        if tail.is_empty() {
            continue;
        }
        let ups = tail.iter().filter(|x| **x).count();
        let mut downs = 0usize;
        for w in tail.windows(2) {
            if w[0] && !w[1] {
                downs += 1;
            }
        }
        if !tail[0] {
            downs += 1; // 起始即停机算一次
        }
        let rate = ups as f64 * 100.0 / tail.len() as f64;
        let name = names.get(id.as_str()).copied().unwrap_or(id).to_string();
        rows.push((name, ups, downs, rate));
    }
    rows.sort_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(std::cmp::Ordering::Equal));
    rows
}

/// 周报 Markdown（纯函数）
pub fn health_weekly_markdown(rows: &[(String, usize, usize, f64)], days: usize) -> String {
    let mut out = String::from(
        "# 服务健康周报\n\n| 服务 | 正常采样 | 停机次数 | 可用率 |\n| --- | --- | --- | --- |\n",
    );
    for (name, ups, downs, rate) in rows {
        out.push_str(&format!("| {name} | {ups} | {downs} | {rate:.1}% |\n"));
    }
    out.push_str(&format!("\n统计窗口：最近 {days} 天（30s 采样）\n"));
    // M32：备份执行统计（近 7 天 db-backup 事件）
    let events = crate::settings::load_service_events(&crate::mcp_data_dir(), 500);
    let cutoff = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
        .saturating_sub(days as u64 * 86_400_000);
    let mut ok_n = 0usize;
    let mut fail_n = 0usize;
    for e in &events {
        if e.source == "db-backup" && e.timestamp_ms >= cutoff {
            if e.ok {
                ok_n += 1
            } else {
                fail_n += 1
            }
        }
    }
    if ok_n + fail_n > 0 {
        out.push_str(&format!(
            "\n数据库备份（近 {days} 天）：成功 {ok_n} 次 / 失败 {fail_n} 次\n"
        ));
    }
    // M34：证书状态
    let certs = crate::certs::list_certs();
    if !certs.is_empty() {
        let expired = certs.iter().filter(|c| c.expired).count();
        let soon = certs
            .iter()
            .filter(|c| !c.expired && c.expiring_soon)
            .count();
        out.push_str(&format!(
            "\nSSL 证书：共 {} 张，正常 {}，30 天内到期 {}，已过期 {}\n",
            certs.len(),
            certs.len() - expired - soon,
            soon,
            expired
        ));
    }
    out
}

#[allow(clippy::too_many_arguments)] // 诊断聚合入口，参数各表一域（同 catalog 先例）
pub fn run_checks(
    catalog: &[CatalogGroup],
    sites: &[Site],
    groups: &[ServiceGroup],
    env: &EnvInfo,
    hosts_raw: &str,
    disk_free_bytes: Option<u64>,
    overrides: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    cron_raw: &str,
    certs_dir: Option<&std::path::Path>,
) -> DiagnosticReport {
    let mut issues: Vec<DiagnosticIssue> = vec![];
    check_service_errors(catalog, &mut issues);
    check_php_sites(sites, catalog, &mut issues);
    check_hosts_registered(sites, hosts_raw, &mut issues);
    check_group_members(groups, catalog, &mut issues);
    check_port_conflicts(catalog, &mut issues);
    check_path(env, &mut issues);
    check_disk(disk_free_bytes, &mut issues);
    check_host_duplicates(hosts_raw, &mut issues);
    check_server_missing(sites, catalog, &mut issues);
    check_override_paths(overrides, &mut issues);
    check_override_port_conflicts(overrides, &mut issues);
    check_site_roots(sites, &mut issues);
    check_log_sizes(catalog, &mut issues);
    check_site_certs(sites, certs_dir, &mut issues);
    check_backups_size(&mut issues);
    check_port_attribution(catalog, overrides, &mut issues);
    check_reports_size(&mut issues);
    check_docker_daemon(&mut issues);
    check_crontab_syntax(cron_raw, &mut issues);
    check_cron_backup(cron_raw, &mut issues);
    check_watched_ports(&mut issues);
    if let Some(i) = autostart_issue(crate::launchd_list::launch_agents().len()) {
        issues.push(i);
    }
    // 检查 26：开发缓存堆积（du 扫描有 IO 开销，日检/手动节奏可接受）
    let devcache_total: u64 = crate::devcache::devcache_scan()
        .iter()
        .filter(|c| c.exists)
        .map(|c| c.size_mb)
        .sum();
    if let Some(i) = devcache_issue(devcache_total) {
        issues.push(i);
    }
    // 检查 27：Docker 退出容器堆积（未装 Docker/daemon 不可达 → Err → 0 自然跳过）
    let docker_exited = crate::docker_cli::list_containers()
        .map(|cs| cs.iter().filter(|c| c.state == "exited").count())
        .unwrap_or(0);
    if let Some(i) = docker_zombie_issue(docker_exited) {
        issues.push(i);
    }
    check_cert_expiry(sites, &mut issues);
    check_wildcard_listeners(catalog, &mut issues);
    check_outdated_services(catalog, &mut issues);
    let errors = issues.iter().filter(|i| i.severity == "error").count() as u32;
    let warns = issues.iter().filter(|i| i.severity == "warn").count() as u32;
    let score = (100u32).saturating_sub(errors * 15 + warns * 5);
    DiagnosticReport { score, issues }
}

/// 周报自动化（L6）：周一且本周尚未生成时调用导出（与 auto_checkup_daily 同线程节奏）
pub fn auto_weekly_if_monday() -> Result<Option<String>, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // weekday：1970-01-01 是周四；(days+3)%7 → 0=周一
    let days = now / 86400;
    if !(days + 3).is_multiple_of(7) {
        return Ok(None);
    }
    let reports = crate::mcp_data_dir().join("reports");
    if let Ok(rd) = std::fs::read_dir(&reports) {
        // 本周判据简化：已存在 weekly-*.md 且 mtime 在 6 天内即视为本周已生成
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("weekly-") && name.ends_with(".md") {
                if let Ok(meta) = e.metadata() {
                    if let Ok(modified) = meta.modified() {
                        let age = modified
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| now.saturating_sub(d.as_secs()))
                            .unwrap_or(u64::MAX);
                        if age < 6 * 86400 {
                            return Ok(None);
                        }
                    }
                }
            }
        }
    }
    health_weekly_export().map(Some)
}

/// 服务健康周报导出（L4）：落盘 reports/weekly-YYYYMMDD.md
#[tauri::command(async)]
pub fn health_weekly_export() -> Result<String, String> {
    let dir = crate::mcp_data_dir();
    let health = crate::settings::load_health_from(&dir);
    let catalog = crate::services::build_catalog(&crate::services::AppState::default());
    let rows = health_weekly_rows(&health, &catalog, 7);
    if rows.is_empty() {
        return Err("暂无健康采样数据（health.json 为空）".into());
    }
    let md = health_weekly_markdown(&rows, 7);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, _, _, _) = ymd_hms(now);
    let reports = dir.join("reports");
    std::fs::create_dir_all(&reports).ok();
    let path = reports.join(format!("weekly-{y:04}{m:02}{d:02}.md"));
    std::fs::write(&path, &md).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command(async)]
/// 一键支持诊断包（M1）：聚合体检/系统/服务状态/日志尾为单个 Markdown
pub fn build_support_bundle_md() -> String {
    let mut out = String::from("# StackDeck 支持诊断包\n\n");
    // 系统
    let sys = crate::sysinfo::get_sysinfo();
    let gb = |b: Option<u64>| {
        b.map(|v| format!("{:.1} GB", v as f64 / 1024.0 / 1024.0))
            .unwrap_or_else(|| "-".into())
    };
    out.push_str(&format!(
        "## 系统\n- CPU: {}\n- 内存: {} / {}\n- 负载: {} / {} / {}\n- 磁盘: {}\n\n",
        sys.cpu_usage
            .map(|c| format!("{c:.1}%"))
            .unwrap_or_else(|| "-".into()),
        gb(sys.mem_used),
        gb(sys.mem_total),
        sys.load1
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "-".into()),
        sys.load5
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "-".into()),
        sys.load15
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "-".into()),
        sys.disk_used_pct
            .map(|p| format!("{p:.0}% 已用"))
            .unwrap_or_else(|| "-".into())
    ));
    // 体检
    let report = run_checks_inline();
    out.push_str(&format!(
        "## 体检\n健康分 {}，{} error / {} warn\n\n",
        report.score,
        report
            .issues
            .iter()
            .filter(|i| i.severity == "error")
            .count(),
        report
            .issues
            .iter()
            .filter(|i| i.severity == "warn")
            .count()
    ));
    for i in &report.issues {
        out.push_str(&format!("- [{}] {}\n", i.severity.to_uppercase(), i.title));
    }
    out.push('\n');
    // SSL 证书（M4）：到期状态一览
    let certs = crate::certs::list_certs();
    if certs.is_empty() {
        out.push_str("## SSL 证书\n无（未签发过 mkcert 证书）\n\n");
    } else {
        out.push_str("## SSL 证书\n| 域名 | 到期时间 | 状态 |\n| --- | --- | --- |\n");
        for c in &certs {
            let status = if c.expired {
                "已过期"
            } else if c.expiring_soon {
                "30 天内到期"
            } else {
                "正常"
            };
            out.push_str(&format!("| {} | {} | {} |\n", c.domain, c.end_date, status));
        }
        out.push('\n');
    }
    // 最近事件（M10）：时间线尾 10 条，排障上下文
    let events = crate::settings::load_service_events(&crate::mcp_data_dir(), 10);
    if events.is_empty() {
        out.push_str("## 最近事件\n无\n\n");
    } else {
        out.push_str("## 最近事件\n| 时间 | 服务 | 动作 | 来源 |\n| --- | --- | --- | --- |\n");
        for e in &events {
            let (y, mo, d, hh, mi, _) = ymd_hms(e.timestamp_ms / 1000);
            out.push_str(&format!(
                "| {y}-{mo:02}-{d:02} {hh:02}:{mi:02} | {} | {} | {} |\n",
                e.service, e.action, e.source
            ));
        }
        out.push('\n');
    }
    // 服务覆盖配置摘要（M29）：配置漂移可见；排序保证稳定输出
    let overrides = crate::settings::load_service_overrides(&crate::mcp_data_dir());
    let total: usize = overrides.values().map(|m| m.len()).sum();
    if total == 0 {
        out.push_str("## 服务覆盖配置\n无\n\n");
    } else {
        out.push_str(&format!("## 服务覆盖配置（共 {total} 项，每服务至多列 10）\n| 服务 | 配置 | 值 |\n| --- | --- | --- |\n"));
        let mut svcs: Vec<_> = overrides.iter().collect();
        svcs.sort_by(|a, b| a.0.cmp(b.0));
        for (svc, map) in svcs.iter().take(15) {
            let mut kvs: Vec<_> = map.iter().collect();
            kvs.sort_by(|a, b| a.0.cmp(b.0));
            for (k, v) in kvs.iter().take(10) {
                out.push_str(&format!("| {svc} | {k} | {v} |\n"));
            }
        }
        out.push('\n');
    }
    // 服务状态 + 运行中日志尾
    out.push_str("## 服务\n| 服务 | 运行 | 版本 |\n| --- | --- | --- |\n");
    let catalog = crate::services::build_catalog(&crate::services::AppState::default());
    let mut log_tails: Vec<(String, String)> = vec![];
    for g in &catalog {
        for s in &g.services {
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                s.id,
                if s.running { "●" } else { "○" },
                s.version.as_deref().unwrap_or("-")
            ));
            if s.running {
                if let Some(log) = s.logs.iter().find(|l| l.exists) {
                    if let Ok(text) = crate::files::tail_file(log.path.clone(), Some(15)) {
                        log_tails.push((s.id.clone(), text));
                    }
                }
            }
        }
    }
    out.push_str("\n## 运行中服务日志（尾 15 行）\n");
    for (id, text) in &log_tails {
        out.push_str(&format!("\n### {id}\n```\n{}\n```\n", text.trim_end()));
    }
    out
}

/// run_diagnostics 的无包装版本（供 bundle 复用）
fn run_checks_inline() -> DiagnosticReport {
    let catalog = crate::services::build_catalog(&crate::services::AppState::default());
    let sites = crate::sites::load_sites(&crate::mcp_data_dir().join("sites.json"));
    let groups = crate::settings::load_groups(&crate::mcp_data_dir());
    let env = get_env_info();
    let hosts_raw =
        std::fs::read_to_string(crate::util::platform::hosts_path()).unwrap_or_default();
    let disk_free = disk_free_bytes("/");
    let overrides = crate::settings::load_service_overrides(&crate::mcp_data_dir());
    let cron_raw = std::process::Command::new(crate::crontab::crontab_bin())
        .args(["-l"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    run_checks(
        &catalog, &sites, &groups, &env, &hosts_raw, disk_free, &overrides, &cron_raw, None,
    )
}

/// 诊断包另存为（M13）：生成内容写入用户指定路径
#[tauri::command(async)]
pub fn support_bundle_save_to(path: String) -> Result<String, String> {
    let p = path.trim();
    if p.is_empty() {
        return Err("路径为空".into());
    }
    std::fs::write(p, build_support_bundle_md()).map_err(|e| format!("写入失败: {e}"))?;
    Ok(p.to_string())
}

/// 支持诊断包命令（M1）：落盘 app_data 并 reveal
#[tauri::command(async)]
pub fn support_bundle() -> Result<String, String> {
    let md = build_support_bundle_md();
    let dir = crate::mcp_data_dir();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, hh, mm, _) = ymd_hms(now);
    let path = dir.join(format!(
        "support-bundle-{y:04}{m:02}{d:02}-{hh:02}{mm:02}.md"
    ));
    std::fs::write(&path, &md).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn run_diagnostics() -> Result<DiagnosticReport, String> {
    let catalog = crate::services::build_catalog(&crate::services::AppState::default());
    let sites = crate::sites::load_sites(&crate::mcp_data_dir().join("sites.json"));
    let groups = crate::settings::load_groups(&crate::mcp_data_dir());
    let env = get_env_info();
    let hosts_raw =
        std::fs::read_to_string(crate::util::platform::hosts_path()).unwrap_or_default();
    let disk_free = disk_free_bytes("/");
    let overrides = crate::settings::load_service_overrides(&crate::mcp_data_dir());
    let certs_dir = crate::mcp_data_dir().join("sites").join("certs");
    let cron_raw = std::process::Command::new(crate::crontab::crontab_bin())
        .args(["-l"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    Ok(run_checks(
        &catalog,
        &sites,
        &groups,
        &env,
        &hosts_raw,
        disk_free,
        &overrides,
        &cron_raw,
        Some(&certs_dir),
    ))
}

/// 根目录可用字节（statfs 不可用时的简化：df -k 解析）
fn disk_free_bytes(path: &str) -> Option<u64> {
    #[cfg(windows)]
    {
        // WIN-DISK：Get-PSDrive 系统盘剩余字节（免提权）；r17-66：自动体检线程无人值守——必带超时
        let _ = path;
        let out = crate::util::run_capture_timeout(
            "powershell",
            ["-NoProfile", "-Command", "(Get-PSDrive -Name C).Free"].as_slice(),
            std::time::Duration::from_secs(10),
        )?;
        parse_df_free(&String::from_utf8_lossy(&out.stdout))
    }
    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("/bin/df")
            .args(["-k", path])
            .output()
            .ok()?;
        parse_df_free(&String::from_utf8_lossy(&out.stdout))
    }
}

/// 解析磁盘剩余字节（纯函数）：df -k 第 2 行第 4 列 KB×1024 / Get-PSDrive 裸字节数行
fn parse_df_free(text: &str) -> Option<u64> {
    let line = text.lines().find(|l| !l.trim().is_empty())?;
    if line.contains("Filesystem") || line.starts_with("Map") {
        // df 表头行后取数据行
        let data = text.lines().nth(1)?;
        return data
            .split_whitespace()
            .nth(3)
            .and_then(|s| s.parse::<u64>().ok())
            .map(|kb| kb * 1024);
    }
    // 裸数字（Get-PSDrive .Free）
    line.trim().parse::<u64>().ok()
}

/// 健康快照对比（E 批 243）：两份报告 markdown → 分数变化 + 问题增减（纯函数）

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct IssueLine {
    pub severity: String,
    pub title: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CheckupDiff {
    pub score_a: Option<u32>,
    pub score_b: Option<u32>,
    pub resolved: Vec<IssueLine>,
    pub introduced: Vec<IssueLine>,
}

/// 提取报告问题行 `- **[sev] title** — detail` → (sev, title)（不含 detail，长文本不利于对比）
pub fn parse_issue_lines(text: &str) -> Vec<IssueLine> {
    text.lines()
        .filter_map(|l| {
            let body = l.trim().strip_prefix("- **")?;
            let close = body.find("**")?;
            let head = &body[..close];
            let (sev, title) = head.split_once(']')?;
            Some(IssueLine {
                severity: sev.trim_start_matches('[').trim().to_string(),
                title: title.trim().to_string(),
            })
        })
        .collect()
}

pub fn diff_checkup_reports(md_a: &str, md_b: &str) -> CheckupDiff {
    let a = parse_issue_lines(md_a);
    let b = parse_issue_lines(md_b);
    let resolved = a.iter().filter(|x| !b.contains(x)).cloned().collect();
    let introduced = b.iter().filter(|x| !a.contains(x)).cloned().collect();
    CheckupDiff {
        score_a: parse_score_line(md_a),
        score_b: parse_score_line(md_b),
        resolved,
        introduced,
    }
}

/// 对比两份报告（收文件名，防任意路径读；只认 reports/ 下 checkup-*.md / auto-checkup-*.md）
#[tauri::command(async)]
pub fn checkup_diff_report(name_a: String, name_b: String) -> Result<CheckupDiff, String> {
    let ok = |n: &str| {
        (n.starts_with("checkup-") || n.starts_with("auto-checkup-"))
            && n.ends_with(".md")
            && !n.contains('/')
    };
    if !ok(&name_a) || !ok(&name_b) {
        return Err("非法报告名".into());
    }
    let dir = crate::mcp_data_dir().join("reports");
    let read =
        |n: &str| std::fs::read_to_string(dir.join(n)).map_err(|e| format!("读取 {n} 失败: {e}"));
    let md_a = read(&name_a)?;
    let md_b = read(&name_b)?;
    Ok(diff_checkup_reports(&md_a, &md_b))
}

/// 自愈报告导出（G5）：本月 watchdog auto restart 事件 → Markdown 落盘 reports/
#[tauri::command(async)]
pub fn selfheal_report_export() -> Result<String, String> {
    let dir = crate::mcp_data_dir();
    let events = crate::settings::load_service_events(&dir, 500);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, _d, _h, _mi, _s) = ymd_hms(now);
    let month_prefix = format!("{y:04}-{m:02}");
    let mut lines = vec![format!("# StackDeck 自愈报告（{}）\n", month_prefix)];
    let mut count = 0;
    for e in &events {
        // timestamp_ms → yyyymm 与本月比对
        let (ey, em, _ed, _eh, _emi, _es) = ymd_hms(e.timestamp_ms / 1000);
        if e.source == "watchdog"
            && e.action.contains("auto restart")
            && format!("{ey:04}-{em:02}") == month_prefix
        {
            count += 1;
            lines.push(format!(
                "- {} · **{}** — {}（{}）\n",
                fmt_ts_ms(e.timestamp_ms),
                e.service,
                if e.ok { "成功" } else { "失败" },
                e.action
            ));
        }
    }
    if count == 0 {
        lines.push("本月无自动恢复事件。\n".to_string());
    }
    lines.insert(1, format!("自动恢复 **{}** 次\n\n", count));
    let md = lines.join("");
    let path =
        save_checkup_report_named(&format!("selfheal-{}", month_prefix.replace('-', "")), &md)?;
    Ok(path)
}

/// 以指定文件名前缀保存报告（reports/selfheal-YYYYMM.md；已存在则覆盖）
pub fn save_checkup_report_named(prefix: &str, markdown: &str) -> Result<String, String> {
    let dir = crate::mcp_data_dir().join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let path = dir.join(format!("{prefix}.md"));
    std::fs::write(&path, markdown).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

/// 毫秒时间戳 → "YYYY-MM-DD HH:MM"（复用 ymd_hms）
fn fmt_ts_ms(ms: u64) -> String {
    let (y, m, d, h, mi, _s) = ymd_hms(ms / 1000);
    format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}")
}

/// 服务可用升级检查（M79）：brew outdated ∩ catalog 安装 formula → warn + 单条修复
/// brew 不存在或命令失败时静默跳过（与磁盘检查同级容错）
/// 站点 SSL 证书文件缺失检查（M132）：ssl 启用且启用的站点，.pem/.key 必须存在
/// 修复走 regen-cert（mkcert 重新生成）；certs_dir 传 None 时跳过（测试）
fn check_site_certs(
    sites: &[Site],
    certs_dir: Option<&std::path::Path>,
    out: &mut Vec<DiagnosticIssue>,
) {
    let Some(dir) = certs_dir else {
        return;
    };
    for s in sites {
        if !s.ssl || !s.enabled {
            continue;
        }
        let crt = dir.join(format!("{}.pem", s.domain));
        let key = dir.join(format!("{}.key", s.domain));
        let mut missing: Vec<&str> = vec![];
        if !crt.exists() {
            missing.push("证书文件（.pem）");
        }
        if !key.exists() {
            missing.push("私钥文件（.key）");
        }
        if missing.is_empty() {
            continue;
        }
        out.push(issue(
            &format!("site-cert-missing-{}", s.domain),
            "error",
            format!("站点 {} 缺少 SSL {}", s.domain, missing.join("与")),
            format!(
                "nginx 已启用 ssl 但 {} 缺失，https://{} 会握手失败。可单条修复重新生成（mkcert），或在站点页关闭 SSL。",
                missing.join("、"),
                s.domain
            ),
            Some("regen-cert"),
            Some(s.domain.clone()),
        ));
    }
}

fn check_outdated_services(catalog: &[CatalogGroup], out: &mut Vec<DiagnosticIssue>) {
    let Ok(list) = crate::brew_maintain::outdated() else {
        return;
    };
    if list.is_empty() {
        return;
    }
    for s in catalog.iter().flat_map(|g| &g.services) {
        let Some(brew) = s.brew_name.as_deref() else {
            continue;
        };
        if let Some(o) = list.iter().find(|x| x.name == brew) {
            out.push(issue(
                &format!("svc-outdated-{}", s.id),
                "warn",
                format!("{} 有可用升级（brew {} → {}）", s.id, o.installed, o.current),
                "Homebrew 检测到新版本。可单条修复（brew upgrade），或在工具箱-Homebrew 中查看全部可升级项。".to_string(),
                Some("upgrade-service"),
                Some(s.id.to_string()),
            ));
        }
    }
}

/// 导出文件列表（M84）：reports/ 全部导出产物
#[tauri::command(async)]
pub fn reports_list() -> Vec<ReportEntry> {
    list_reports_in(&crate::mcp_data_dir().join("reports"))
}

/// 删除导出文件（M84）：仅允许 reports/ 目录内的直接文件（路径校验防任意删除）
#[tauri::command(async)]
pub fn reports_delete(paths: Vec<String>) -> Result<u32, String> {
    let dir = crate::mcp_data_dir().join("reports");
    let dir_canon = dir.canonicalize().unwrap_or(dir.clone());
    let mut n = 0u32;
    for p in &paths {
        let path = std::path::Path::new(p);
        let in_dir = path
            .parent()
            .and_then(|pa| pa.canonicalize().ok())
            .map(|pa| pa == dir_canon)
            .unwrap_or(false);
        if !in_dir {
            continue;
        }
        if std::fs::remove_file(path).is_ok() {
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_df_free() {
        // df -k 格式（mac）：表头 + 数据行第 4 列 KB
        let df = "Filesystem  1024-blocks  Used Available Capacity iused\n/dev/disk1s1  976762584  700000000  200000000    78%       5  \n";
        assert_eq!(parse_df_free(df), Some(200000000 * 1024));
        // Get-PSDrive 裸字节行（win）
        assert_eq!(parse_df_free("123456789012\n"), Some(123456789012));
        assert_eq!(parse_df_free("   987654321   \n"), Some(987654321));
        // 异常输入
        assert_eq!(parse_df_free(""), None);
        assert_eq!(parse_df_free("not-a-number\n"), None);
    }

    #[test]
    fn test_is_cleanable_report() {
        assert!(is_cleanable_report("checkup-20261101.md"));
        assert!(is_cleanable_report("auto-checkup-20261101.md"));
        assert!(is_cleanable_report("weekly-202645.md"));
        assert!(is_cleanable_report("selfheal-202611.md"));
        assert!(is_cleanable_report("bundle-20261107-120000.json"));
        assert!(!is_cleanable_report("crontab-20261107.txt"));
        assert!(!is_cleanable_report("readme.md"));
    }

    #[test]
    fn test_devcache_issue() {
        assert!(devcache_issue(0).is_none());
        assert!(devcache_issue(5120).is_none()); // 阈值内不提示
        let i = devcache_issue(6144).expect("6 GB 应提示");
        assert_eq!(i.id, "devcache-bulk");
        assert_eq!(i.severity, "info");
        assert_eq!(i.fix_id.as_deref(), Some("devcache-clean"));
        assert!(i.title.contains('6'));
    }

    #[test]
    fn test_docker_zombie_issue() {
        assert!(docker_zombie_issue(0).is_none());
        assert!(docker_zombie_issue(10).is_none()); // 阈值内不提示
        let i = docker_zombie_issue(11).expect("11 个 exited 应提示");
        assert_eq!(i.id, "docker-zombie");
        assert_eq!(i.severity, "info");
        assert!(i.title.contains("11"));
        assert_eq!(i.fix_id.as_deref(), Some("docker-clean"));
    }

    #[test]
    fn test_autostart_issue() {
        assert!(autostart_issue(0).is_none());
        assert!(autostart_issue(40).is_none());
        let i = autostart_issue(41).expect("41 should warn");
        assert_eq!(i.id, "autostart-many");
        assert_eq!(i.severity, "warn");
        assert!(i.title.contains("41"));
    }
    use serde_json::json;

    fn group(id: &str, services: serde_json::Value) -> CatalogGroup {
        CatalogGroup {
            key: id.into(),
            services: serde_json::from_value(services).unwrap(),
        }
    }

    fn svc_json(id: &str, installed: bool, running: bool, ports: Vec<u16>) -> serde_json::Value {
        json!({
            "id": id, "group": "x", "kind": "service",
            "brewName": id, "installed": installed, "version": "1.0",
            "brewState": if installed && running { "started" } else { "not_installed" },
            "running": running, "ports": ports, "portProcesses": [],
            "listeningPorts": if running { ports } else { vec![] },
            "configs": [], "logs": [], "binaries": [], "webUrl": null, "error": null
        })
    }

    #[test]
    fn test_checkup_diff() {
        let old_md = "# 体检\n\n健康分：**92 / 100**\n\n问题（2）：\n\n- **[error] nginx 端口 80 未监听** — 详情A\n- **[warn] 日志过大 600MB** — 详情B\n";
        let new_md = "# 体检\n\n健康分：**100 / 100**\n\n问题（2）：\n\n- **[warn] 日志过大 600MB** — 详情已变化但标题相同\n- **[info] PATH 中有失效目录** — 详情D\n";
        let d = diff_checkup_reports(old_md, new_md);
        assert_eq!(d.score_a, Some(92));
        assert_eq!(d.score_b, Some(100));
        assert_eq!(d.resolved.len(), 1);
        assert_eq!(d.resolved[0].title, "nginx 端口 80 未监听");
        assert_eq!(d.introduced.len(), 1);
        assert_eq!(d.introduced[0].severity, "info");
        // 无问题报告
        let clean = "# 体检\n\n健康分：**100 / 100**\n\n未发现问题。\n";
        let d2 = diff_checkup_reports(clean, clean);
        assert!(d2.resolved.is_empty() && d2.introduced.is_empty());
        // 同名问题不同 detail 只按 (sev,title) 对比——不算新增
        let v1 = "# x\n健康分：**90 / 100**\n\n- **[warn] 日志过大** — 500MB\n";
        let v2 = "# x\n健康分：**90 / 100**\n\n- **[warn] 日志过大** — 550MB\n";
        let d3 = diff_checkup_reports(v1, v2);
        assert!(d3.resolved.is_empty() && d3.introduced.is_empty());
    }

    #[test]
    fn test_brew_error_detected() {
        let _catalog = [group("g", json!([svc_json("nginx", true, false, vec![])]))];
        // 直接改 brewState 不可行（svc_json 固定），构造 error 用另一条路径：
        let mut catalog = [group("g", json!([svc_json("nginx", true, false, vec![])]))];
        catalog[0].services[0].brew_state = "error".into();
        let mut out = vec![];
        check_service_errors(&catalog, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].severity, "error");
        assert_eq!(out[0].fix_id.as_deref(), Some("restart-service"));
    }

    #[test]
    fn test_php_site_not_running() {
        let catalog = [group(
            "runtime",
            json!([svc_json("php", true, false, vec![9000])]),
        )];
        let sites = vec![Site {
            id: "s1".into(),
            domain: "a.test".into(),
            server: "nginx".into(),
            root: "/tmp".into(),
            port: 80,
            php: true,
            ssl: false,
            enabled: true,
            created_at: 1,
            template: "none".into(),
            mode: "static".into(),
            proxy_port: 0,
        }];
        let mut out = vec![];
        check_php_sites(&sites, &catalog, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].severity, "error");
        assert_eq!(out[0].fix_id.as_deref(), Some("start-php"));
    }

    #[test]
    fn test_hosts_missing_and_duplicates() {
        let sites = vec![Site {
            id: "s1".into(),
            domain: "a.test".into(),
            server: "nginx".into(),
            root: "/tmp".into(),
            port: 80,
            php: false,
            ssl: false,
            enabled: true,
            created_at: 1,
            template: "none".into(),
            mode: "static".into(),
            proxy_port: 0,
        }];
        let hosts = "127.0.0.1 localhost\n127.0.0.1 dup.test\n127.0.0.1 dup.test\n";
        let mut out = vec![];
        check_hosts_registered(&sites, hosts, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].fix_id.as_deref(), Some("sync-hosts"));
        let mut out2 = vec![];
        check_host_duplicates(hosts, &mut out2);
        assert_eq!(out2.len(), 1);
        assert!(out2[0].detail.contains("dup.test"));
    }

    #[test]
    fn test_group_missing_member() {
        let catalog = [group("g", json!([svc_json("mysql", false, false, vec![])]))];
        let groups = vec![ServiceGroup {
            id: "g1".into(),
            name: "dev".into(),
            services: vec!["mysql".into()],
        }];
        let mut out = vec![];
        check_group_members(&groups, &catalog, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].severity, "warn");
    }

    #[test]
    fn test_disk_low() {
        let mut out = vec![];
        check_disk(Some(5 * 1024 * 1024 * 1024), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].severity, "error");
        let mut out2 = vec![];
        check_disk(Some(500 * 1024 * 1024 * 1024), &mut out2);
        assert!(out2.is_empty());
    }

    #[test]
    fn test_check_site_certs_missing() {
        let dir = std::env::temp_dir().join("stackdeck-cert-check-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mk = |json: &str| -> crate::sites::Site { serde_json::from_str(json).unwrap() };
        let site = mk(
            r#"{"id":"a","domain":"t1.test","server":"nginx","root":"/tmp","port":443,"php":false,"ssl":true,"enabled":true,"created_at":0}"#,
        );
        let sites = vec![site];
        let mut out = vec![];
        check_site_certs(&sites, Some(&dir), &mut out);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].id, "site-cert-missing-t1.test");
        assert_eq!(out[0].severity, "error");
        assert_eq!(out[0].fix_id.as_deref(), Some("regen-cert"));
        assert_eq!(out[0].fix_arg.as_deref(), Some("t1.test"));
        std::fs::write(dir.join("t1.test.pem"), b"x").unwrap();
        std::fs::write(dir.join("t1.test.key"), b"x").unwrap();
        let mut out2 = vec![];
        check_site_certs(&sites, Some(&dir), &mut out2);
        assert!(out2.is_empty());
        let site2 = mk(
            r#"{"id":"b","domain":"t2.test","server":"nginx","root":"/tmp","port":80,"php":false,"ssl":false,"enabled":true,"created_at":0}"#,
        );
        let mut out3 = vec![];
        check_site_certs(&[site2], Some(&dir), &mut out3);
        assert!(out3.is_empty());
        let site3 = mk(
            r#"{"id":"c","domain":"t3.test","server":"nginx","root":"/tmp","port":443,"php":false,"ssl":true,"enabled":true,"created_at":0}"#,
        );
        let mut out4 = vec![];
        check_site_certs(&[site3], None, &mut out4);
        assert!(out4.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_check_path_duplicates() {
        let env = crate::envs::EnvInfo {
            path_dirs: vec![
                crate::envs::PathDir {
                    dir: "/opt/homebrew/bin".into(),
                    exists: true,
                },
                crate::envs::PathDir {
                    dir: "/opt/homebrew/bin".into(),
                    exists: true,
                },
                crate::envs::PathDir {
                    dir: "/usr/local/bin".into(),
                    exists: true,
                },
                crate::envs::PathDir {
                    dir: "/usr/local/bin".into(),
                    exists: true,
                },
                crate::envs::PathDir {
                    dir: "/usr/local/bin".into(),
                    exists: true,
                },
            ],
            ..Default::default()
        };
        let mut out = vec![];
        check_path(&env, &mut out);
        let dup = out
            .iter()
            .find(|i| i.id == "path-duplicate")
            .expect("应有重复条目 issue");
        assert!(
            dup.title.contains("2 个重复目录"),
            "3 次出现算 1 个重复: {}",
            dup.title
        );
        assert!(dup.detail.contains("/usr/local/bin"));
        assert!(dup.detail.contains("/opt/homebrew/bin"));
        // 无重复 → 无该 issue
        let env2 = crate::envs::EnvInfo {
            path_dirs: vec![crate::envs::PathDir {
                dir: "/a".into(),
                exists: true,
            }],
            ..Default::default()
        };
        let mut out2 = vec![];
        check_path(&env2, &mut out2);
        assert!(out2.iter().all(|i| i.id != "path-duplicate"));
    }

    #[test]
    fn test_check_override_paths() {
        let mut overrides = std::collections::HashMap::new();
        let mut fields = std::collections::HashMap::new();
        fields.insert(
            "dataDir".to_string(),
            "/tmp/stackdeck-diag-test-exists".to_string(),
        );
        overrides.insert("minio".to_string(), fields);
        std::fs::create_dir_all("/tmp/stackdeck-diag-test-exists").unwrap();
        let mut out = vec![];
        check_override_paths(&overrides, &mut out);
        assert!(out.is_empty()); // 存在 → 无问题
        let mut fields2 = std::collections::HashMap::new();
        fields2.insert(
            "logFile".to_string(),
            "~/stackdeck-diag-test-missing.log".to_string(),
        );
        overrides.insert("redis".to_string(), fields2);
        check_override_paths(&overrides, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].severity, "warn");
        assert!(out[0].id.contains("redis"));
        let _ = std::fs::remove_dir_all("/tmp/stackdeck-diag-test-exists");
    }

    #[test]
    fn test_health_weekly() {
        use std::collections::HashMap;
        let mut h: HashMap<String, Vec<bool>> = HashMap::new();
        // redis：4 采样 3 up 1 down（1 次停机转换）｜unknown 服务无 catalog 名
        h.insert("redis".into(), vec![true, true, false, true]);
        h.insert("mystery".into(), vec![false, false]);
        let rows = health_weekly_rows(&h, &[], 7);
        assert_eq!(rows.len(), 2);
        let redis = rows.iter().find(|(n, _, _, _)| n == "redis").unwrap();
        assert_eq!(redis.1, 3);
        assert_eq!(redis.2, 1);
        assert!((redis.3 - 75.0).abs() < 0.01);
        // 可用率低的排前（unknown 0%）
        assert_eq!(rows[0].0, "mystery");
        let md = health_weekly_markdown(&rows, 7);
        assert!(md.contains("| redis | 3 | 1 | 75.0% |"));
        assert!(md.contains("最近 7 天"));
    }

    #[test]
    fn test_site_roots_index() {
        use crate::sites::Site;
        let mk = |root: String| Site {
            id: "s1".into(),
            domain: "test.local".into(),
            server: "nginx".into(),
            root,
            port: 80,
            php: false,
            ssl: false,
            enabled: true,
            created_at: 0,
            template: "none".into(),
            mode: "static".into(),
            proxy_port: 0,
        };
        let dir = std::env::temp_dir().join(format!("stackdeck-idx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // 有 index.html → 无问题
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "hi").unwrap();
        let mut out: Vec<DiagnosticIssue> = vec![];
        check_site_roots(&[mk(dir.to_string_lossy().into_owned())], &mut out);
        assert!(out.is_empty());
        // 无首页 → info
        std::fs::remove_file(dir.join("index.html")).unwrap();
        check_site_roots(&[mk(dir.to_string_lossy().into_owned())], &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "site-no-index-test.local");
        assert_eq!(out[0].severity, "info");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_crontab_syntax() {
        let mut out: Vec<DiagnosticIssue> = vec![];
        let raw = "# comment\n*/5 * * * * echo ok\n99 * * * * echo bad\nMAILTO=a@b.c\n0 25 * * * echo bad2\n@daily echo at\n";
        check_crontab_syntax(raw, &mut out);
        assert_eq!(out.len(), 2, "99 分与 25 时两行应报错");
        assert!(out[0].id.starts_with("crontab-syntax-"));
        assert_eq!(out[0].severity, "warn");
        // 全合法 → 空
        let mut out2: Vec<DiagnosticIssue> = vec![];
        check_crontab_syntax("*/5 * * * * ok\n0 3 * * 1-5 weekly\n", &mut out2);
        assert!(out2.is_empty());
    }

    #[test]
    fn test_score_math() {
        // 0 问题 → 100
        let report = run_checks(
            &[group(
                "g",
                json!([svc_json("redis", true, true, vec![6379])]),
            )],
            &[],
            &[],
            &EnvInfo::default(),
            "",
            None,
            &std::collections::HashMap::new(),
            "",
            None,
        );
        assert_eq!(report.score, 100);
    }

    #[test]
    fn test_is_wildcard_addr() {
        assert!(is_wildcard_addr("*:3306"));
        assert!(is_wildcard_addr("0.0.0.0:3306"));
        assert!(is_wildcard_addr("[::]:3306"));
        assert!(!is_wildcard_addr("127.0.0.1:3306"));
        assert!(!is_wildcard_addr("192.168.1.5:8080"));
    }

    #[test]
    fn test_cert_issue() {
        assert!(cert_issue("a.test", false, false, "2030-01-01").is_none());
        let w = cert_issue("a.test", false, true, "2027-01-01").unwrap();
        assert_eq!(w.severity, "warn");
        assert_eq!(w.fix_id.as_deref(), Some("regen-cert"));
        let e = cert_issue("a.test", true, true, "2020-01-01").unwrap();
        assert_eq!(e.severity, "error");
        assert!(e.title.contains("已过期")); // 过期优先于临期
    }

    #[test]
    fn test_prune_prefixed() {
        let dir = std::env::temp_dir().join(format!("stackdeck-autock-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for n in [
            "auto-checkup-20260101.md",
            "auto-checkup-20260102.md",
            "auto-checkup-20260103.md",
        ] {
            std::fs::write(dir.join(n), "x").unwrap();
        }
        std::fs::write(dir.join("checkup-20260104-120000.md"), "x").unwrap(); // 手动报告不动
        assert_eq!(prune_prefixed(&dir, "auto-checkup-", ".md", 2), 1);
        assert!(!dir.join("auto-checkup-20260101.md").try_exists().unwrap());
        assert!(dir.join("auto-checkup-20260102.md").exists());
        assert!(dir.join("auto-checkup-20260103.md").exists());
        assert!(dir.join("checkup-20260104-120000.md").exists());
        // 未超限不动；空 ext 匹配任意后缀（Brewfile- 无扩展名）
        std::fs::write(dir.join("Brewfile-20261031"), "x").unwrap();
        std::fs::write(dir.join("Brewfile-20261101"), "x").unwrap();
        std::fs::write(dir.join("Brewfile-20261030"), "x").unwrap();
        assert_eq!(prune_prefixed(&dir, "Brewfile-", "", 2), 1);
        assert!(!dir.join("Brewfile-20261030.md").try_exists().unwrap());
        assert!(!dir.join("Brewfile-20261030").try_exists().unwrap());
        assert!(dir.join("Brewfile-20261031").exists());
        assert!(dir.join("Brewfile-20261101").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_auto_report_markdown() {
        let report = DiagnosticReport {
            score: 80,
            issues: vec![issue("x", "warn", "标题".into(), "细节".into(), None, None)],
        };
        let md = auto_report_markdown(&report);
        assert!(md.contains("80 / 100"));
        assert!(md.contains("[warn] 标题"));
        let empty = DiagnosticReport {
            score: 100,
            issues: vec![],
        };
        assert!(auto_report_markdown(&empty).contains("未发现问题"));
    }

    #[test]
    fn test_ymd_hms() {
        // 2026-01-01 00:00:00 UTC = 1767225600
        let (y, m, d, h, mi, s) = ymd_hms(1_767_225_600);
        assert_eq!((y, m, d, h, mi, s), (2026, 1, 1, 0, 0, 0));
    }

    #[test]
    fn test_parse_brewfile_and_diff() {
        let old = parse_brewfile(
            "# comment\nbrew \"ffmpeg\"\nbrew \"redis\"\ncask \"iterm2\"\ntap \"minio/aistor\"\n",
        );
        assert_eq!(old.len(), 4);
        assert!(old.contains(&("brew".into(), "ffmpeg".into())));
        assert!(old.contains(&("tap".into(), "minio/aistor".into())));
        let new = parse_brewfile(
            "brew \"ffmpeg\", args: [\"with-foo\"]\nbrew \"nginx\"\ncask \"iterm2\"\n",
        );
        assert_eq!(new.len(), 3);
        let (added, removed) = diff_brew_snapshots(&old, &new);
        assert_eq!(added, vec!["brew:nginx".to_string()]);
        assert_eq!(
            removed,
            vec!["brew:redis".to_string(), "tap:minio/aistor".to_string()]
        );
        // 空输入
        assert!(parse_brewfile("").is_empty());
        assert!(parse_brewfile("# only comment").is_empty());
    }

    #[test]
    fn test_parse_score_line() {
        assert_eq!(
            parse_score_line("# StackDeck 自动体检\n\n健康分：**100 / 100**\n"),
            Some(100)
        );
        assert_eq!(parse_score_line("健康分：**87 / 100**"), Some(87));
        assert_eq!(parse_score_line("没有分数"), None);
        assert_eq!(parse_score_line(""), None);
    }

    #[test]
    fn test_port_attribution() {
        use crate::services::{CatalogGroup, PathInfo, PortProcess, ServiceInfo};
        let overrides = std::collections::HashMap::from([(
            "redis".to_string(),
            std::collections::HashMap::from([("port".to_string(), "9002".to_string())]),
        )]);
        let mk = |id: &str, pps: Vec<PortProcess>| CatalogGroup {
            key: "g".into(),
            services: vec![ServiceInfo {
                id: id.into(),
                group: "g".into(),
                kind: "service".into(),
                brew_name: None,
                installed: true,
                version: None,
                brew_state: "started".into(),
                running: true,
                ports: vec![],
                listening_ports: vec![],
                port_processes: pps,
                configs: vec![],
                logs: vec![PathInfo {
                    path: String::new(),
                    is_dir: false,
                    exists: false,
                }],
                binaries: vec![],
                web_url: None,
                custom: false,
                managed_data_dir: String::new(),
                config_ports: Vec::new(),
                error: None,
            }],
        };
        // 归属未知 → 1 条 info
        let catalog = [mk(
            "redis",
            vec![PortProcess {
                port: 9002,
                process: String::new(),
            }],
        )];
        let mut out = vec![];
        check_port_attribution(&catalog, &overrides, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "port-attribution-redis-9002");
        // 归属明确 / 非登记端口 → 0
        let catalog2 = [mk(
            "redis",
            vec![PortProcess {
                port: 9002,
                process: "redis-server".into(),
            }],
        )];
        let mut out2 = vec![];
        check_port_attribution(&catalog2, &overrides, &mut out2);
        assert!(out2.is_empty());
        let catalog3 = [mk(
            "redis",
            vec![PortProcess {
                port: 7777,
                process: String::new(),
            }],
        )];
        let mut out3 = vec![];
        check_port_attribution(&catalog3, &overrides, &mut out3);
        assert!(out3.is_empty());
    }

    #[test]
    fn test_dir_size() {
        let dir = std::env::temp_dir().join(format!("stackdeck-dirsize-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("a.txt"), "0123456789").unwrap(); // 10B
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/b.txt"), "01234567890123456789").unwrap(); // 20B
        assert_eq!(dir_size(&dir), 30);
        // 不存在的目录 → 0
        assert_eq!(
            dir_size(&std::env::temp_dir().join("stackdeck-dirsize-none")),
            0
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_log_size_checker() {
        let dir = std::env::temp_dir().join(format!("stackdeck-logsize-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let big = dir.join("big.log");
        let f = std::fs::File::create(&big).unwrap();
        f.set_len(600 * 1024 * 1024).unwrap(); // 稀疏文件
        drop(f);
        let small = dir.join("small.log");
        std::fs::write(&small, "tiny").unwrap();
        let mk_log = |path: &str, exists: bool| crate::services::PathInfo {
            path: path.into(),
            is_dir: false,
            exists,
        };
        let mk_svc =
            |id: &str, logs: Vec<crate::services::PathInfo>| crate::services::ServiceInfo {
                id: id.into(),
                group: "g".into(),
                kind: "service".into(),
                brew_name: None,
                installed: true,
                version: None,
                brew_state: "started".into(),
                running: true,
                ports: vec![],
                listening_ports: vec![],
                port_processes: vec![],
                configs: vec![],
                logs,
                binaries: vec![],
                web_url: None,
                custom: false,
                managed_data_dir: String::new(),
                config_ports: Vec::new(),
                error: None,
            };
        let catalog = [crate::services::CatalogGroup {
            key: "g".into(),
            services: vec![
                mk_svc("big", vec![mk_log(big.to_string_lossy().as_ref(), true)]),
                mk_svc(
                    "small",
                    vec![mk_log(small.to_string_lossy().as_ref(), true)],
                ),
                mk_svc("missing", vec![mk_log("/no/such.log", false)]),
            ],
        }];
        let mut out = vec![];
        check_log_sizes(&catalog, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "log-size-big");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_site_root_missing() {
        let mk = |domain: &str, root: &str, enabled: bool, mode: &str| Site {
            id: domain.into(),
            domain: domain.into(),
            server: "nginx".into(),
            root: root.into(),
            port: 80,
            php: false,
            ssl: false,
            enabled,
            created_at: 1,
            template: "none".into(),
            mode: mode.into(),
            proxy_port: 0,
        };
        // ok.test 指向带 index.html 的临时目录（避免触发新加的首页缺失 info）
        let ok_dir = std::env::temp_dir().join(format!("stackdeck-root-ok-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&ok_dir);
        std::fs::write(ok_dir.join("index.html"), "ok").unwrap();
        let sites = vec![
            mk("ok.test", ok_dir.to_string_lossy().as_ref(), true, "static"),
            mk("gone.test", "/no/such/dir/xyz", true, "static"),
            mk("off.test", "/no/such/dir/xyz", false, "static"),
            mk("proxy.test", "", true, "proxy"),
        ];
        let mut out = vec![];
        check_site_roots(&sites, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "site-root-missing-gone.test");
        // 空 root 的 proxy 站点与 disabled 均跳过（上例已覆盖）
    }

    #[test]
    fn test_override_port_conflict() {
        let mut o1 = std::collections::HashMap::new();
        o1.insert("port".to_string(), "6380, 6381".to_string());
        let mut o2 = std::collections::HashMap::new();
        o2.insert("port".to_string(), "6380".to_string());
        let mut overrides = std::collections::HashMap::new();
        overrides.insert("redis".to_string(), o1.clone());
        overrides.insert("memcached".to_string(), o2);
        let mut out = vec![];
        check_override_port_conflicts(&overrides, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "override-port-conflict-6380");
        assert!(out[0].detail.contains("redis") && out[0].detail.contains("memcached"));
        // 单服务多端口不告警
        let mut m = std::collections::HashMap::new();
        m.insert("redis".to_string(), o1.clone());
        let mut out2 = vec![];
        check_override_port_conflicts(&m, &mut out2);
        assert!(out2.is_empty());
        // 端口 0 / 非数字忽略
        let mut bad = std::collections::HashMap::new();
        bad.insert("port".to_string(), "0, abc".to_string());
        let mut m2 = std::collections::HashMap::new();
        m2.insert("redis".to_string(), bad);
        let mut out3 = vec![];
        check_override_port_conflicts(&m2, &mut out3);
        assert!(out3.is_empty());
    }

    #[test]
    fn test_should_alert() {
        assert!(!should_alert(100, 0));
        assert!(!should_alert(95, 0));
        assert!(should_alert(89, 0));
        assert!(should_alert(60, 0));
        assert!(should_alert(100, 1));
        assert!(should_alert(80, 2));
    }

    #[test]
    fn test_list_reports_in() {
        let dir = std::env::temp_dir().join(format!("stackdeck-reports-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("auto-checkup-20261030.md"), "a").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(dir.join("auto-checkup-20261031.md"), "bb").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(dir.join("checkup-20261031-120000.md"), "ccc").unwrap();
        std::fs::write(dir.join("unrelated.txt"), "x").unwrap(); // 非报告忽略
        let list = list_reports_in(&dir);
        assert_eq!(list.len(), 3);
        // 最新在前
        assert!(list[0].name.starts_with("checkup-20261031-12"));
        assert!(!list[0].auto);
        assert!(list[1].name.starts_with("auto-checkup-20261031"));
        assert!(list[1].auto);
        assert_eq!(list[2].size, 1);
        // 空目录
        assert!(list_reports_in(&std::env::temp_dir().join("stackdeck-reports-none")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 保存体检报告 Markdown（落盘 app_data/reports/checkup-<时间戳>.md，返回路径）
#[tauri::command(async)]
pub fn save_checkup_report(markdown: String) -> Result<String, String> {
    if markdown.len() > 1024 * 1024 {
        return Err("报告过大".into());
    }
    let dir = crate::mcp_data_dir().join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // 时间戳 → YYYYMMDD-HHMMSS（civil_from_days 免依赖）
    let (y, m, d, h, mi, sc) = ymd_hms(ts);
    let name = format!("checkup-{y:04}{m:02}{d:02}-{h:02}{mi:02}{sc:02}.md");
    let path = dir.join(&name);
    std::fs::write(&path, &markdown).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

/// Unix 秒 → (年, 月, 日, 时, 分, 秒)（civil_from_days 免依赖，报告命名与自动体检共用）
pub(crate) fn ymd_hms(ts: u64) -> (i64, i64, i64, u32, u32, u32) {
    let days = (ts / 86400) as i64;
    let secs = ts % 86400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (
        y,
        m,
        d,
        (secs / 3600) as u32,
        ((secs % 3600) / 60) as u32,
        (secs % 60) as u32,
    )
}

/// 自动体检报告 Markdown（后端精简版：健康分 + 问题清单 + 生成时间）
pub fn auto_report_markdown(report: &DiagnosticReport) -> String {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, h, mi, _s) = ymd_hms(ts);
    let mut out = String::new();
    out.push_str(&format!(
        "# StackDeck 自动体检（{y:04}-{m:02}-{d:02} {h:02}:{mi:02}）\n\n"
    ));
    out.push_str(&format!("健康分：**{} / 100**\n\n", report.score));
    if report.issues.is_empty() {
        out.push_str("未发现问题。\n");
    } else {
        out.push_str(&format!("问题（{}）：\n\n", report.issues.len()));
        for i in &report.issues {
            out.push_str(&format!(
                "- **[{}] {}** — {}\n",
                i.severity, i.title, i.detail
            ));
        }
    }
    out
}

/// 滚动清理（通用）：只保留最近 limit 份 `<prefix>*<ext>`（文件名排序取最新，返回删除数）
pub fn prune_prefixed(dir: &std::path::Path, prefix: &str, ext: &str, limit: usize) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with(prefix) && n.ends_with(ext))
        .collect();
    names.sort();
    if names.len() <= limit {
        return 0;
    }
    let drop_count = names.len() - limit;
    let mut removed = 0;
    for n in names.into_iter().take(drop_count) {
        if std::fs::remove_file(dir.join(n)).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// 滚动清理：只保留最近 limit 份 auto-checkup-*.md
pub fn prune_auto_checkups(dir: &std::path::Path, limit: usize) -> usize {
    prune_prefixed(dir, "auto-checkup-", ".md", limit)
}

/// 环境快照：brew bundle dump 每日导出 Brewfile-<yyyymmdd>（当天已导则跳过返回 None）；
/// 返回 Some((路径, 变化摘要))，摘要形如 "+2 -1"（与上一份快照 diff，首份为空串）
pub fn brew_snapshot_daily() -> Result<Option<(String, String)>, String> {
    let dir = crate::mcp_data_dir().join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, _, _, _) = ymd_hms(ts);
    let path = dir.join(format!("Brewfile-{y:04}{m:02}{d:02}"));
    if path.exists() {
        return Ok(None);
    }
    let Some(brew) = crate::util::brew_path() else {
        return Err("未找到 Homebrew".into());
    };
    let out = std::process::Command::new(&brew)
        .args([
            "bundle",
            "dump",
            "--file",
            &path.to_string_lossy(),
            "--force",
            "--quiet",
        ])
        .output()
        .map_err(|e| format!("brew bundle 启动失败: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&path);
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("brew bundle dump 失败: {}", err.trim()));
    }
    // 与上一份快照 diff：formula/cask/tap 增减汇总（首份快照无对比）
    let mut change = String::new();
    let mut prev: Option<PathBuf> = None;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut snaps: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| {
                        let today = format!(
                            "Brewfile-{:04}{:02}{:02}",
                            ymd_hms(ts).0,
                            ymd_hms(ts).1,
                            ymd_hms(ts).2
                        );
                        n.starts_with("Brewfile-") && n != today.as_str()
                    })
                    .unwrap_or(false)
            })
            .collect();
        snaps.sort();
        prev = snaps.pop();
    }
    if let Some(prev) = prev {
        if let (Ok(old_text), Ok(new_text)) = (
            std::fs::read_to_string(&prev),
            std::fs::read_to_string(&path),
        ) {
            let (added, removed) =
                diff_brew_snapshots(&parse_brewfile(&old_text), &parse_brewfile(&new_text));
            if !added.is_empty() || !removed.is_empty() {
                change = format!("+{} -{}", added.len(), removed.len());
            }
        }
    }
    prune_prefixed(&dir, "Brewfile-", "", 10);
    Ok(Some((path.to_string_lossy().into_owned(), change)))
}

/// 解析 Brewfile 条目 → (kind, name)（brew/cask/tap/mas；跳过注释与 HOMEBREW 段）
pub fn parse_brewfile(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.starts_with('#') {
                return None;
            }
            for k in ["brew", "cask", "tap", "mas"] {
                if let Some(rest) = l.strip_prefix(k).and_then(|r| r.strip_prefix(' ')) {
                    // 名称可带引号，brew 行后可跟 ", args: {...}"
                    let name = rest
                        .split(',')
                        .next()
                        .unwrap_or(rest)
                        .trim()
                        .trim_matches(|c| c == '"' || c == '\'');
                    if name.is_empty() {
                        return None;
                    }
                    return Some((k.to_string(), name.to_string()));
                }
            }
            None
        })
        .collect()
}

/// 快照 diff（纯函数）：返回 (新增, 移除) 的 "kind:name" 列表
pub fn diff_brew_snapshots(
    old: &[(String, String)],
    new: &[(String, String)],
) -> (Vec<String>, Vec<String>) {
    let key = |v: &(String, String)| format!("{}:{}", v.0, v.1);
    let oldk: std::collections::HashSet<String> = old.iter().map(key).collect();
    let newk: std::collections::HashSet<String> = new.iter().map(key).collect();
    let added: Vec<String> = new.iter().map(key).filter(|k| !oldk.contains(k)).collect();
    let removed: Vec<String> = old.iter().map(key).filter(|k| !newk.contains(k)).collect();
    (added, removed)
}

/// 自动体检告警判定（纯函数）：健康分 < 90 或存在 error 级问题
pub fn should_alert(score: u32, error_count: usize) -> bool {
    score < 90 || error_count > 0
}

/// 每日自动体检：当天已有报告则跳过（返回 None）；否则跑全量检查落盘，
/// 返回 Some((报告路径, 健康分, error 数))，滚动保留最近 10 份
pub fn auto_checkup_daily() -> Result<Option<(String, u32, usize)>, String> {
    let dir = crate::mcp_data_dir().join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, _, _, _) = ymd_hms(ts);
    let name = format!("auto-checkup-{y:04}{m:02}{d:02}.md");
    let path = dir.join(&name);
    if path.exists() {
        return Ok(None);
    }
    let report = run_diagnostics()?;
    let md = auto_report_markdown(&report);
    std::fs::write(&path, &md).map_err(|e| format!("写入失败: {e}"))?;
    prune_auto_checkups(&dir, 10);
    let errors = report
        .issues
        .iter()
        .filter(|i| i.severity == "error")
        .count();
    Ok(Some((
        path.to_string_lossy().into_owned(),
        report.score,
        errors,
    )))
}

// ---------------------------------------------------------------------------
// 体检报告历史（自动体检 UI 入口）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub mtime_ms: u64,
    pub auto: bool,
}

/// 列出 reports/ 下的体检报告（mtime 倒序，名称倒序破平）
/// CLN-1：生成类报告名判定（用户手动导出的 crontab-/export 等不参与自动清理）
pub fn is_cleanable_report(name: &str) -> bool {
    [
        "checkup-",
        "auto-checkup-",
        "weekly-",
        "selfheal-",
        "bundle-",
    ]
    .iter()
    .any(|p| name.starts_with(p))
}

/// CLN-1：清理 N 天前的生成类报告（天数下限 7 防误删；返回删除份数与释放字节）
#[tauri::command(async)]
pub fn cleanup_old_reports(days: Option<u32>) -> Result<serde_json::Value, String> {
    let days = days.unwrap_or(30).max(7) as u64;
    let dir = crate::mcp_data_dir().join("reports");
    let cutoff = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .saturating_sub(days * 86400);
    let mut removed: u32 = 0;
    let mut freed: u64 = 0;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let Some(name) = e.file_name().into_string().ok() else {
                continue;
            };
            if !is_cleanable_report(&name) {
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            let mtime = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if mtime > 0 && mtime < cutoff {
                let size = md.len();
                if std::fs::remove_file(e.path()).is_ok() {
                    removed += 1;
                    freed += size;
                }
            }
        }
    }
    Ok(serde_json::json!({ "removed": removed, "freedBytes": freed }))
}

pub fn list_reports_in(dir: &std::path::Path) -> Vec<ReportEntry> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut out: Vec<ReportEntry> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if !(name.starts_with("checkup-") || name.starts_with("auto-checkup-"))
                || !name.ends_with(".md")
            {
                return None;
            }
            let md = e.metadata().ok()?;
            let mtime_ms = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            Some(ReportEntry {
                name: name.clone(),
                path: e.path().to_string_lossy().into_owned(),
                size: md.len(),
                mtime_ms,
                auto: name.starts_with("auto-checkup-"),
            })
        })
        .collect();
    out.sort_by(|a, b| b.mtime_ms.cmp(&a.mtime_ms).then(b.name.cmp(&a.name)));
    out
}

/// 报告历史（诊断页展示）
#[tauri::command(async)]
pub fn list_checkup_reports() -> Vec<ReportEntry> {
    list_reports_in(&crate::mcp_data_dir().join("reports"))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckupScore {
    /// 日期 yyyymmdd（来自文件名）
    pub date: String,
    pub score: u32,
}

/// 从 auto-checkup-*.md 提取健康分（纯函数：无分数行返回 None）
pub fn parse_score_line(text: &str) -> Option<u32> {
    let line = text.lines().find(|l| l.contains("健康分："))?;
    let seg = line.split("**").nth(1)?.trim();
    let num = seg.split('/').next()?.trim();
    num.parse().ok()
}

/// 历史健康分（按日期升序，最近 14 份）
pub fn parse_checkup_scores(dir: &std::path::Path) -> Vec<CheckupScore> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut files: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with("auto-checkup-") && n.ends_with(".md"))
        .collect();
    files.sort();
    let mut out = vec![];
    for name in files.into_iter().rev().take(14).rev() {
        let Some(date) = name
            .strip_prefix("auto-checkup-")
            .and_then(|n| n.strip_suffix(".md"))
            .map(String::from)
        else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(dir.join(&name)) else {
            continue;
        };
        if let Some(score) = parse_score_line(&text) {
            out.push(CheckupScore { date, score });
        }
    }
    out
}

/// 健康分趋势数据（诊断页 Sparkline）
#[tauri::command(async)]
pub fn checkup_scores() -> Vec<CheckupScore> {
    parse_checkup_scores(&crate::mcp_data_dir().join("reports"))
}

/// 健康分趋势导出 CSV（M55）：落盘 reports/ 并返回路径
#[tauri::command(async)]
pub fn checkup_trend_export_csv() -> Result<String, String> {
    let scores = checkup_scores();
    if scores.is_empty() {
        return Err("暂无趋势数据（先跑一次自动体检）".into());
    }
    let dir = crate::mcp_data_dir().join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, hh, mi, _) = ymd_hms(ts);
    let path = dir.join(format!("score-trend-{y:04}{m:02}{d:02}-{hh:02}{mi:02}.csv"));
    let mut csv = String::from("date,score\n");
    for s in &scores {
        csv.push_str(&format!("{},{}\n", s.date, s.score));
    }
    std::fs::write(&path, csv).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

/// D1：诊断包一键导出（报障场景：JSON 聚合 → reports/bundle-<ts>.json，返回路径）
#[tauri::command(async)]
pub fn diagnostic_bundle() -> Result<String, String> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let report = run_diagnostics()?;
    let sys = crate::sysinfo::get_sysinfo();
    let events = crate::settings::load_service_events(&crate::mcp_data_dir(), 50);
    let catalog = crate::services::build_catalog(&crate::services::AppState::default());
    let services: Vec<serde_json::Value> = catalog
        .iter()
        .flat_map(|g| g.services.iter())
        .map(|s| {
            serde_json::json!({
                "id": s.id,
                "installed": s.installed,
                "running": s.running,
                "ports": s.ports,
            })
        })
        .collect();
    let bundle = serde_json::json!({
        "generatedAt": ts,
        "os": if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" },
        "sysinfo": {
            "cpuUsage": sys.cpu_usage,
            "memTotal": sys.mem_total,
            "memUsed": sys.mem_used,
            "diskUsedPct": sys.disk_used_pct,
            "bootSecs": sys.boot_secs,
        },
        "checkup": {
            "score": report.score,
            "issues": report.issues,
        },
        "services": services,
        "recentEvents": events,
    });
    let dir = crate::mcp_data_dir().join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let (y, m, d, hh, mi, _) = ymd_hms(ts);
    let path = dir.join(format!("bundle-{y:04}{m:02}{d:02}-{hh:02}{mi:02}.json"));
    let pretty = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?;
    std::fs::write(&path, pretty).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod bundle_tests {
    use super::*;

    #[test]
    fn test_diagnostic_bundle() {
        let path = diagnostic_bundle().expect("bundle 生成");
        let raw = std::fs::read_to_string(&path).expect("读取");
        let v: serde_json::Value = serde_json::from_str(&raw).expect("JSON 合法");
        assert!(v.get("generatedAt").is_some());
        assert!(v.get("os").is_some());
        assert!(v.get("checkup").and_then(|c| c.get("score")).is_some());
        assert!(v
            .get("services")
            .and_then(|s| s.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false));
        assert!(v.get("recentEvents").is_some());
        let _ = std::fs::remove_file(&path);
    }
}
