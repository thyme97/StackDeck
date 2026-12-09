//! 服务状态检测与控制：brew services、端口监听、pgrep 三重判定 + 启停/安装。

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::process::Command;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::catalog::{self, Kind, ServiceDef, SERVICES};
use crate::util::{brew_path, find_binary, run_capture};

/// 全局共享状态：版本缓存 + 安装中去重
pub struct AppState {
    pub versions: Mutex<HashMap<String, String>>,
    pub installing: Mutex<HashSet<String>>,
    /// 目录缓存（2s TTL）：页面切换/探活等高频调用免重复跑 brew/lsof
    pub catalog_cache: Mutex<Option<(std::time::Instant, Vec<CatalogGroup>)>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            versions: Mutex::new(HashMap::new()),
            installing: Mutex::new(HashSet::new()),
            catalog_cache: Mutex::new(None),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathInfo {
    pub path: String,
    pub is_dir: bool,
    /// false = 已定义但尚未生成（如 minio 首次启动前的数据目录），UI 以"未创建"展示
    #[serde(default = "default_true")]
    pub exists: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortProcess {
    pub port: u16,
    pub process: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInfo {
    pub id: String,
    pub group: String,
    pub kind: String,
    pub brew_name: Option<String>,
    pub installed: bool,
    pub version: Option<String>,
    /// started | stopped | error | not_installed | no_brew | unknown
    pub brew_state: String,
    pub running: bool,
    /// 目录定义的全部候选端口（无论是否在监听），供探活使用
    pub ports: Vec<u16>,
    pub listening_ports: Vec<u16>,
    /// 候选端口中被监听部分的占用进程（lsof）
    pub port_processes: Vec<PortProcess>,
    pub configs: Vec<PathInfo>,
    pub logs: Vec<PathInfo>,
    /// 命中的二进制绝对路径
    pub binaries: Vec<String>,
    /// 服务自带 Web 管理界面（如 RabbitMQ 15672）
    pub web_url: Option<String>,
    /// B4：用户自定义服务（只读纳管，无 brew 启停）
    #[serde(default)]
    pub custom: bool,
    /// FB：StackDeck 托管数据目录（Windows 托管/scoop 便携启动的 cwd 与数据落点，
    /// 服务详情自定义页回填用；mac 上 brew 服务数据归 brew 管，恒空）
    #[serde(default)]
    pub managed_data_dir: String,
    /// FB：配置文件真实端口（nginx listen / redis 等四服务 port 指令解析）——
    /// 用户改过 conf 时与 catalog 静态候选区分，服务页展示以此优先
    #[serde(default)]
    pub config_ports: Vec<u16>,
    pub error: Option<String>,
}

/// FB：托管数据目录（Windows 托管启动 cwd/数据落点）；mac 恒空（brew 管理数据目录）
#[cfg(windows)]
fn managed_data_dir(id: &str) -> String {
    service_data_dir(id).to_string_lossy().into_owned()
}

#[cfg(not(windows))]
fn managed_data_dir(_id: &str) -> String {
    String::new()
}

/// FB：Windows 托管启动的服务数据目录（services::<id>；spawn cwd 与 redis --dir 落点）
#[cfg(windows)]
pub fn service_data_dir(id: &str) -> std::path::PathBuf {
    crate::mcp_data_dir().join("services").join(id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogGroup {
    pub key: String,
    pub services: Vec<ServiceInfo>,
}

// ---------------------------------------------------------------------------
// brew services
// ---------------------------------------------------------------------------

/// `brew services list` 表格输出：Name Status User File
fn parse_brew_services_table(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines().skip(1) {
        let mut cols = line.split_whitespace();
        let (Some(name), Some(status)) = (cols.next(), cols.next()) else {
            continue;
        };
        map.insert(name.to_string(), status.to_string());
    }
    map
}

/// 已安装 formula 与版本：`brew list --formula --versions`
fn parse_brew_versions(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let mut cols = line.split_whitespace();
        let (Some(name), Some(ver)) = (cols.next(), cols.next()) else {
            continue;
        };
        map.insert(name.to_string(), ver.to_string());
    }
    map
}

/// 找到该服务实际命中的 formula 名（按候选顺序匹配已安装列表）
#[cfg_attr(windows, allow(dead_code))]
fn resolve_brew_name<'a>(
    def: &'static ServiceDef,
    installed: &'a HashMap<String, String>,
) -> Option<&'a str> {
    def.brew
        .iter()
        .copied()
        .find(|c| installed.contains_key(*c))
        // 未安装时返回首选安装名
        .or_else(|| def.brew.first().copied())
}

// ---------------------------------------------------------------------------
// 端口监听（单次 lsof 全量扫描）
// ---------------------------------------------------------------------------

/// 端口 → (进程名, PID)：PID 用于归属校验（同族服务可能用同名进程）
pub type ListenMap = HashMap<u16, (String, u32)>;

/// 进程可执行路径是否包含 formula 关键词（归属校验，防跨服务误判）
fn process_belongs_to(pid: u32, family: &str) -> bool {
    let out = Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "command="])
        .output();
    match out {
        Ok(o) => {
            let cmdline = String::from_utf8_lossy(&o.stdout).to_lowercase();
            let fam = family.to_lowercase();
            !fam.is_empty() && cmdline.contains(&fam)
        }
        Err(_) => false,
    }
}

/// 解析 `lsof -nP -iTCP -sTCP:LISTEN` 输出 → 端口 → 进程名
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_lsof_listen(text: &str) -> ListenMap {
    let mut map = ListenMap::new();
    for line in text.lines().skip(1) {
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.len() < 8 {
            continue;
        }
        // NODE 列可能是 "TCP"，NAME 是其后的 "addr:port"
        let Some(node_idx) = t.iter().position(|c| *c == "TCP") else {
            continue;
        };
        if node_idx + 1 >= t.len() {
            continue;
        }
        let name = t[node_idx + 1];
        let Some(port): Option<u16> = name.rsplit(':').next().and_then(|p| p.parse().ok()) else {
            continue;
        };
        let pid: u32 = t[1].parse().unwrap_or(0);
        map.entry(port).or_insert((t[0].to_string(), pid));
    }
    map
}

/// 全量扫描监听端口（一次 lsof）
pub fn scan_listening() -> ListenMap {
    // PW-1：Windows 复用 ports::get_ports 平台分发（netstat -ano 已解析）——关注端口事件与归属恢复
    #[cfg(windows)]
    {
        let mut map = ListenMap::new();
        for e in crate::ports::get_ports() {
            map.insert(e.port, (e.command, e.pid));
        }
        map
    }
    #[cfg(not(windows))]
    {
        let out = run_capture("/usr/sbin/lsof", &["-nP", "-iTCP", "-sTCP:LISTEN"]);
        match out {
            Ok(o) if o.status.success() => parse_lsof_listen(&String::from_utf8_lossy(&o.stdout)),
            // lsof 找不到任何监听时退出码为 1，输出表头为空，视为无监听
            Ok(_) => ListenMap::new(),
            Err(_) => {
                // 某些环境下 lsof 在 /usr/sbin 之外
                match run_capture("lsof", &["-nP", "-iTCP", "-sTCP:LISTEN"]) {
                    Ok(o) => parse_lsof_listen(&String::from_utf8_lossy(&o.stdout)),
                    Err(_) => ListenMap::new(),
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 版本检测
// ---------------------------------------------------------------------------

fn detect_version(def: &ServiceDef) -> Option<String> {
    // WIN-VER1：托管登记路径优先（绿色版绝对路径最准，不依赖 PATH/搜索目录）
    #[cfg(windows)]
    if let Some(reg) = load_managed_paths().get(def.id) {
        if let Ok(out) = run_capture(&reg.path, def.version_args) {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if let Some(v) = catalog::extract_version(&text) {
                return Some(v);
            }
        }
    }
    detect_version_fallback(def)
}

/// 版本探测回退（binaries 搜索目录命中 → version_args 试跑）
fn detect_version_fallback(def: &ServiceDef) -> Option<String> {
    if def.version_args.is_empty() {
        return None; // 走 brew 版本回退
    }
    for bin in def.binaries {
        let Some(path) = find_binary(bin, false) else {
            continue;
        };
        if let Ok(out) = run_capture(path.to_string_lossy().as_ref(), def.version_args) {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if let Some(v) = catalog::extract_version(&text) {
                return Some(v);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 目录 / 文件展开
// ---------------------------------------------------------------------------

/// 展开配置/日志候选路径。
/// `include_missing`：非 glob 的显式路径不存在时也返回（exists=false）。
/// FB：内置目录改为恒传 false——预定义候选（minio plist、Windows 候选路径等）未生成
/// 就展示成一片「未创建」是噪声而非信息（用户报告）；自定义覆盖路径仍显式展示缺失
/// （用户显式意图）。glob 命中必然存在。
fn expand_paths(patterns: &[&str], limit: usize, include_missing: bool) -> Vec<PathInfo> {
    let mut out = Vec::new();
    for pat in patterns {
        let expanded = crate::util::expand_home(pat);
        if expanded.contains('*') {
            if let Ok(entries) = glob::glob(&expanded) {
                for entry in entries.flatten().take(limit) {
                    let is_dir = entry.is_dir();
                    out.push(PathInfo {
                        path: entry.to_string_lossy().into_owned(),
                        is_dir,
                        exists: true,
                    });
                }
            }
        } else {
            let p = std::path::Path::new(&expanded);
            let is_dir = p.is_dir();
            let exists = p.exists();
            if exists || include_missing {
                out.push(PathInfo {
                    path: expanded,
                    is_dir,
                    exists,
                });
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 状态汇总
// ---------------------------------------------------------------------------

/// 解析 minio 进程命令行 → (数据目录, 证书目录)（纯函数）。
/// 两种形态都能解：brew（certs inline + 目录在末尾）与脚本
/// （`server <data> --console-address :9001 --license <file>`）。
pub fn parse_minio_cmd(cmd: &str) -> (Option<String>, Option<String>) {
    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    let Some(server_pos) = tokens.iter().position(|t| *t == "server") else {
        return (None, None);
    };
    // 需要跳过"独立 flag 值"的 flag
    const VALUE_FLAGS: &[&str] = &["--address", "--console-address", "--certs-dir", "--license"];
    let mut data: Option<String> = None;
    let mut certs: Option<String> = None;
    let mut pending: Option<&str> = None; // 等待取值的 flag
    for t in &tokens[server_pos + 1..] {
        if let Some(flag) = pending {
            pending = None;
            if flag == "--certs-dir" {
                certs = Some(t.to_string());
            }
            continue;
        }
        if let Some(inline) = t.strip_prefix("--certs-dir=") {
            certs = Some(inline.to_string());
            continue;
        }
        if t.starts_with('-') {
            if VALUE_FLAGS.contains(t) {
                pending = Some(t);
            }
            continue;
        }
        // 非 flag：数据目录候选（最后一个生效）
        data = Some(t.to_string());
    }
    (data, certs)
}

/// 核心目录构建（不依赖 Tauri，GUI 与 MCP Server 共用）
pub fn build_catalog(app_state: &AppState) -> Vec<CatalogGroup> {
    let state = app_state;
    // WIN-W2b 状态层：brew 探测为 mac 专属（Windows 走 SCM 全表 + tasklist，见循环内 cfg 分支）
    #[cfg(not(windows))]
    let brew = brew_path();
    #[cfg(not(windows))]
    let mut brew_services: HashMap<String, String> = HashMap::new();
    #[cfg(not(windows))]
    let mut brew_installed: HashMap<String, String> = HashMap::new();
    #[cfg(windows)]
    let brew_installed: HashMap<String, String> = HashMap::new();
    #[cfg(not(windows))]
    if let Some(bp) = &brew {
        if let Ok(out) = run_capture(bp.to_string_lossy().as_ref(), &["services", "list"]) {
            brew_services = parse_brew_services_table(&String::from_utf8_lossy(&out.stdout));
        }
        if let Ok(out) = run_capture(
            bp.to_string_lossy().as_ref(),
            &["list", "--formula", "--versions"],
        ) {
            brew_installed = parse_brew_versions(&String::from_utf8_lossy(&out.stdout));
        }
    }
    let listen = scan_listening();
    let overrides = crate::settings::load_service_overrides(&crate::mcp_data_dir());

    // WIN-W2b 状态层：SCM 全表一次查询（sc query state= all，~数百毫秒）+ tasklist 映像表，
    // 供循环内 installed/brew_state/running 的 Windows 判定——替代 brew 语义的恒 no_brew/false
    #[cfg(windows)]
    let scm_map = scm_state_all();
    #[cfg(windows)]
    let task_images = tasklist_image_set();
    #[cfg(windows)]
    let managed_paths = load_managed_paths();

    let mut versions = state.versions.lock().unwrap().clone();

    let mut groups: Vec<CatalogGroup> = vec![];
    for def in SERVICES {
        // 以 brew 安装记录为准：binaries 可能是其它服务安装的（如 mariadb 目录里的 mysql 客户端），
        // 用它做"已安装"判定会把 mariadb 误判为已装
        #[cfg(not(windows))]
        let installed =
            resolve_brew_name(def, &brew_installed).is_some_and(|n| brew_installed.contains_key(n));
        #[cfg(not(windows))]
        let brew_name = resolve_brew_name(def, &brew_installed);
        // WIN-W2b 状态层：Windows 的 installed/brewState 走 SCM 注册表 + scoop apps + 托管登记 + 进程回退
        #[cfg(windows)]
        let (mut installed, mut brew_state) = {
            let scm_name = crate::catalog::win_scm_name(def.id)
                .or_else(|| def.brew.first().copied())
                .unwrap_or(def.id);
            let in_scm = scm_map.contains_key(&scm_name.to_ascii_lowercase());
            // FB：共享进程名（java 等）不算安装证据——任意 java.exe 存活曾把 kafka/ES 判成已装
            let proc_running = def
                .processes
                .iter()
                .filter(|p| !crate::catalog::is_shared_process(p))
                .any(|p| task_images.contains(&p.trim_end_matches(".exe").to_ascii_lowercase()));
            let managed = managed_paths
                .get(def.id)
                .map(|r| std::path::Path::new(&r.path).is_file())
                .unwrap_or(false);
            let in_scoop_apps = scoop_installed_set().contains(&def.id.to_ascii_lowercase());
            // FB：binaries 命中（PATH/winget Links/choco shims/常见安装目录）也计为已安装——
            // minio 官方 exe 非 scoop 安装曾恒判「未安装」
            let bin_present = def
                .binaries
                .iter()
                .any(|b| crate::util::find_binary(b, false).is_some());
            let installed = in_scm || proc_running || managed || in_scoop_apps || bin_present;
            let brew_state = scm_map
                .get(&scm_name.to_ascii_lowercase())
                .map(|s| if s == "RUNNING" { "started" } else { "stopped" })
                .unwrap_or(if proc_running {
                    "started"
                } else if in_scm || managed || in_scoop_apps {
                    "stopped"
                } else {
                    "not_installed"
                });
            (installed, brew_state)
        };
        #[cfg(windows)]
        let brew_name: Option<&str> = None;
        #[cfg(not(windows))]
        let brew_state = {
            if brew.is_none() {
                "no_brew"
            } else if !installed {
                "not_installed"
            } else {
                match brew_services
                    .get(brew_name.unwrap_or(def.id))
                    .map(|s| s.as_str())
                {
                    Some("started") => "started",
                    Some("error") => "error",
                    Some("stopped") => "stopped",
                    Some("unknown") | None => "unknown",
                    Some(_) => "unknown",
                }
            }
        };

        // 运行判定：端口监听 或 pgrep 命中；
        // 进程名可能被同族服务共享（mysql 与 mariadb 都用 mysqld），
        // 端口/进程都必须通过"可执行路径含 formula 关键词"的归属校验
        let family = brew_name
            .or(def.brew.first().copied())
            .unwrap_or(def.id)
            .split('@')
            .next()
            .unwrap_or(def.id);
        let ov = overrides.get(def.id);
        // 按服务 schema 合并覆盖：Port 字段并入端口，路径字段稍后进 configs/logs
        let mut extra_ports: Vec<u16> = vec![];
        if let Some(ov) = ov {
            for (key, value) in ov {
                for f in crate::catalog::override_schema(def.id) {
                    if f.key == key && f.kind == crate::catalog::OverrideKind::Port {
                        for v in value.split(',') {
                            if let Ok(p) = v.trim().parse::<u16>() {
                                if p > 0 {
                                    extra_ports.push(p);
                                }
                            }
                        }
                    }
                }
            }
        }
        let ports_list = crate::settings::merge_ports(def.ports, &extra_ports);
        let mut running = false;
        let mut listening_ports = vec![];
        let mut detected_pid: Option<u32> = None;
        for p in &ports_list {
            if let Some((name, pid)) = listen.get(p) {
                let name_l = name.to_lowercase();
                // FB：映像名与声明进程名一致也认可——java 监听 9092 即 kafka（家族关键词
                // 匹配不到共享进程名，且 Windows 上 ps 归属校验不可用）；端口 + 进程名
                // 双声明条件足够特异，不会把无关端口算进来
                let name_matches = name_l.contains(&family.to_lowercase())
                    || def.processes.iter().any(|pr| {
                        name_l.trim_end_matches(".exe")
                            == pr.trim_end_matches(".exe").to_lowercase()
                    });
                if name_matches || process_belongs_to(*pid, family) {
                    listening_ports.push(*p);
                    running = true;
                    detected_pid = Some(*pid);
                }
            }
        }
        if !running && !def.processes.is_empty() {
            'procs: for proc_name in def.processes {
                if let Ok(out) = run_capture("/usr/bin/pgrep", &["-x", proc_name]) {
                    if out.status.success() {
                        for pid in String::from_utf8_lossy(&out.stdout).lines() {
                            if let Ok(pid) = pid.trim().parse::<u32>() {
                                if process_belongs_to(pid, family) {
                                    running = true;
                                    detected_pid = Some(pid);
                                    break 'procs;
                                }
                            }
                        }
                    }
                }
            }
        }
        if brew_state == "started" {
            running = true;
        }
        // WIN-W2b 状态层：Windows 无 pgrep（unix 命令必失败）——tasklist 映像命中补 running
        // （FB：共享进程名除外——任意 java.exe 不构成 kafka 运行证据）
        // WIN-W2b 状态层：Windows 无 pgrep（unix 命令必失败）——tasklist 映像命中补 running
        // （FB：共享进程名除外——任意 java.exe 不构成 kafka 运行证据）
        #[cfg(windows)]
        if !running
            && def
                .processes
                .iter()
                .filter(|p| !crate::catalog::is_shared_process(p))
                .any(|p| task_images.contains(&p.trim_end_matches(".exe").to_ascii_lowercase()))
        {
            running = true;
        }
        // FB：端口归属命中的运行态 → 已安装（zip 便携形态无 SCM/scoop 登记源；
        // java 等共享映像已过滤，能命中即本尊在监听声明端口）
        #[cfg(windows)]
        if running && !installed {
            installed = true;
            brew_state = "started";
        }

        // 版本：缓存 → 实时探测 → brew 列表回退
        let version = match versions.get(def.id) {
            Some(v) if !v.is_empty() => Some(v.clone()),
            _ => {
                let v = detect_version(def)
                    .or_else(|| brew_name.and_then(|n| brew_installed.get(n).cloned()));
                if let Some(v) = &v {
                    versions.insert(def.id.to_string(), v.clone());
                }
                v
            }
        };

        let mut info = ServiceInfo {
            id: def.id.to_string(),
            group: def.group.key().to_string(),
            kind: match def.kind {
                Kind::Service => "service",
                Kind::Runtime => "runtime",
            }
            .to_string(),
            brew_name: brew_name.map(|s| s.to_string()),
            installed,
            version,
            brew_state: brew_state.to_string(),
            running,
            ports: ports_list.clone(),
            listening_ports,
            port_processes: ports_list
                .iter()
                .filter_map(|p| {
                    listen.get(p).map(|(name, _)| PortProcess {
                        port: *p,
                        process: name.clone(),
                    })
                })
                .collect(),
            // FB：内置候选不再展示「未创建」（见 expand_paths doc）
            configs: expand_paths(def.configs, 12, false),
            logs: expand_paths(def.logs, 12, false),
            binaries: def
                .binaries
                .iter()
                .filter_map(|b| find_binary(b, false))
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
            web_url: catalog::web_url(def.id).map(|s| s.to_string()),
            custom: false,
            managed_data_dir: managed_data_dir(def.id),
            config_ports: Vec::new(),
            error: None,
        };
        // FB：配置文件真实端口（nginx listen / redis 等四服务 port 指令）——
        // 已安装且配置文件存在时解析，供服务页展示与静态候选对齐
        if installed && crate::svcport::supported(def.id) {
            info.config_ports = crate::svcport::config_ports(def.id);
        }
        // 用户自定义覆盖路径（按 schema 类型进 configs/logs；缺失也展示——用户显式意图）
        if let Some(ov) = ov {
            for (key, value) in ov {
                let value = value.trim();
                if value.is_empty() {
                    continue;
                }
                let kind = crate::catalog::override_schema(def.id)
                    .iter()
                    .find(|f| f.key == key)
                    .map(|f| f.kind);
                let Some(kind) = kind else { continue };
                let expanded = crate::util::expand_home(value);
                let (is_dir, exists) = (
                    std::path::Path::new(&expanded).is_dir(),
                    std::path::Path::new(&expanded).exists(),
                );
                let entry = PathInfo {
                    path: expanded,
                    is_dir,
                    exists,
                };
                let list = match kind {
                    crate::catalog::OverrideKind::ConfigPath => &mut info.configs,
                    crate::catalog::OverrideKind::LogPath => &mut info.logs,
                    crate::catalog::OverrideKind::Port => continue,
                };
                if !list.iter().any(|x| x.path == entry.path) {
                    list.push(entry);
                }
            }
        }

        // 未安装的服务不可能在运行（端口/进程可能属于同族服务，双保险清零）
        if !installed {
            info.running = false;
            info.listening_ports.clear();
            info.port_processes.clear();
        }

        // minio 运行时探测：无论 brew 还是脚本启动，从进程命令行解析实际数据/证书目录
        // （脚本常自定义 DATA_DIR/日志，预设路径都是"未创建"，真实目录在这里补齐）
        if def.id == "minio" || def.id == "rustfs" {
            if let Some(pid) = detected_pid {
                if let Ok(out) = run_capture("/bin/ps", &["-o", "command=", "-p", &pid.to_string()])
                {
                    let (data, certs) =
                        parse_minio_cmd(String::from_utf8_lossy(&out.stdout).trim());
                    let mut runtime: Vec<PathInfo> = vec![];
                    if let Some(d) = data {
                        if std::path::Path::new(&d).is_dir() {
                            runtime.push(PathInfo {
                                path: d,
                                is_dir: true,
                                exists: true,
                            });
                        }
                    }
                    if let Some(c) = certs {
                        if std::path::Path::new(&c).is_dir() {
                            runtime.push(PathInfo {
                                path: c,
                                is_dir: true,
                                exists: true,
                            });
                        }
                    }
                    for p in runtime {
                        if !info.configs.iter().any(|c| c.path == p.path) {
                            info.configs.push(p);
                        }
                    }
                }
            }
        }

        match groups.iter_mut().find(|g| g.key == def.group.key()) {
            Some(g) => g.services.push(info),
            None => groups.push(CatalogGroup {
                key: def.group.key().to_string(),
                services: vec![info],
            }),
        }
    }

    // B4：用户自定义服务合并（只读纳管：进程探测 + 端口归属 + 版本；启停走用户脚本）
    let customs = crate::settings::load_custom_services(&crate::mcp_data_dir());
    for c in customs {
        if catalog::find(&c.id).is_some() {
            continue; // 与内建 id 冲突，跳过
        }
        let bin_path = if c.binary.starts_with('/') {
            let p = std::path::PathBuf::from(&c.binary);
            if p.is_file() {
                Some(p)
            } else {
                None
            }
        } else {
            find_binary(&c.binary, false)
        };
        let installed = bin_path.is_some();
        let proc_name = if c.process.is_empty() {
            c.binary.clone()
        } else {
            c.process.clone()
        };
        let running = installed
            && run_capture("/usr/bin/pgrep", &["-x", &proc_name])
                .map(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty())
                .unwrap_or(false);
        let listening: Vec<u16> = c
            .ports
            .iter()
            .filter(|p| listen.contains_key(p))
            .copied()
            .collect();
        let port_processes: Vec<PortProcess> = listening
            .iter()
            .filter_map(|p| {
                listen.get(p).map(|(n, _)| PortProcess {
                    port: *p,
                    process: n.clone(),
                })
            })
            .collect();
        let version = bin_path.as_ref().and_then(|bp| {
            run_capture(bp.to_string_lossy().as_ref(), &["--version"])
                .ok()
                .and_then(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .next()
                        .map(String::from)
                })
        });
        let exists_dir = !c.data_dir.is_empty() && std::path::Path::new(&c.data_dir).is_dir();
        let exists_log = !c.log_file.is_empty() && std::path::Path::new(&c.log_file).is_file();
        let info = ServiceInfo {
            id: c.id.clone(),
            group: "custom".into(),
            kind: "service".into(),
            brew_name: None,
            installed,
            version,
            brew_state: if installed {
                "unknown".into()
            } else {
                "not_installed".into()
            },
            running,
            ports: c.ports.clone(),
            listening_ports: listening,
            port_processes,
            configs: if c.data_dir.is_empty() {
                vec![]
            } else {
                vec![PathInfo {
                    path: c.data_dir.clone(),
                    is_dir: true,
                    exists: exists_dir,
                }]
            },
            logs: if c.log_file.is_empty() {
                vec![]
            } else {
                vec![PathInfo {
                    path: c.log_file.clone(),
                    is_dir: false,
                    exists: exists_log,
                }]
            },
            binaries: bin_path
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
            web_url: None,
            custom: true,
            managed_data_dir: String::new(),
            config_ports: Vec::new(),
            error: None,
        };
        match groups.iter_mut().find(|g| g.key == "custom") {
            Some(g) => g.services.push(info),
            None => groups.push(CatalogGroup {
                key: "custom".to_string(),
                services: vec![info],
            }),
        }
    }

    *state.versions.lock().unwrap() = versions;
    groups
}

#[tauri::command(async)]
pub fn get_catalog(state: State<'_, AppState>) -> Result<Vec<CatalogGroup>, String> {
    eprintln!("[dbg] get_catalog called");
    const TTL: std::time::Duration = std::time::Duration::from_secs(2);
    {
        let cache = state.catalog_cache.lock().unwrap();
        if let Some((t, cached)) = cache.as_ref() {
            if t.elapsed() < TTL {
                return Ok(cached.clone());
            }
        }
    }
    let groups = build_catalog(&state);
    *state.catalog_cache.lock().unwrap() = Some((std::time::Instant::now(), groups.clone()));
    Ok(groups)
}

pub fn invalidate_catalog_cache(state: &AppState) {
    *state.catalog_cache.lock().unwrap() = None;
}

/// 强制刷新版本缓存后重新加载目录
#[tauri::command(async)]
pub fn refresh_versions(state: State<'_, AppState>) -> Result<(), String> {
    // 清缓存 + 强制重扫二进制
    for def in SERVICES {
        for b in def.binaries {
            find_binary(b, true);
        }
    }
    let mut fresh = HashMap::new();
    for def in SERVICES {
        if let Some(v) = detect_version(def) {
            fresh.insert(def.id.to_string(), v);
        }
    }
    *state.versions.lock().unwrap() = fresh;
    invalidate_catalog_cache(&state);
    Ok(())
}

// ---------------------------------------------------------------------------
// 启动 / 停止 / 重启
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceUsage {
    pub pids: Vec<u32>,
    pub cpu: f32,
    pub mem_mb: f32,
    /// 服务已运行秒数（取最老进程 etimes；无进程 None）
    #[serde(default)]
    pub uptime_sec: Option<u64>,
    /// 人性化文本（如 "2天 03:04:05"），与 uptime_sec 同源
    #[serde(default)]
    pub uptime_text: Option<String>,
}

/// 秒数人性化（纯函数）：2天 3:04:05 / 5:06 / 42 秒
pub fn format_uptime(sec: u64) -> String {
    let d = sec / 86400;
    let h = (sec % 86400) / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if d > 0 {
        format!("{d}天 {h:02}:{m:02}:{s:02}")
    } else if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else if m > 0 {
        format!("{m}:{s:02}")
    } else {
        format!("{s} 秒")
    }
}

/// 运行中服务的资源占用：按进程名 pgrep 全部 PID 后用 ps 聚合
#[tauri::command(async)]
pub fn service_resources(id: String) -> Result<ResourceUsage, String> {
    let def = catalog::find(&id).ok_or_else(|| format!("未知服务: {id}"))?;
    Ok(collect_usage(def))
}

/// 采样某服务的资源占用（I2：命令与后台采样共用）
pub fn collect_usage(def: &catalog::ServiceDef) -> ResourceUsage {
    // WIN-RES：tasklist 全表采样（内存；CPU 留 0 待差分）；mac 走 pgrep+ps 零改动
    #[cfg(windows)]
    {
        collect_usage_win(def)
    }
    #[cfg(not(windows))]
    collect_usage_mac(def)
}

/// WIN-CPU：解析 `Win32_PerfFormattedData_PerfProc_Process | ConvertTo-Csv` → (pid, 映像, CPU%, 内存 MB)
/// （PercentProcessorTime 已是格式化百分比，无需差分；_Total/Idle 行由调用方过滤）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_perf_rows(text: &str) -> Vec<(u32, String, f32, f32)> {
    let mut out = vec![];
    let mut header: Option<Vec<String>> = None;
    for line in text.lines() {
        let l = line.trim();
        let Some(inner) = l.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
            continue;
        };
        let f: Vec<&str> = inner.split("\",\"").collect();
        if header.is_none() {
            header = Some(f.iter().map(|s| s.to_string()).collect());
            continue;
        }
        let h = header.as_ref().unwrap();
        let col = |name: &str| {
            h.iter()
                .position(|c| c == name)
                .and_then(|i| f.get(i))
                .map(|s| s.trim().to_string())
        };
        let (Some(pid), Some(name)) = (col("IDProcess"), col("Name")) else {
            continue;
        };
        if name == "_Total" || name == "Idle" {
            continue;
        }
        let Ok(pid) = pid.parse::<u32>() else {
            continue;
        };
        let pct: f32 = col("PercentProcessorTime")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        let ws: f32 = col("WorkingSet")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        out.push((pid, name, pct, ws / 1024.0 / 1024.0));
    }
    out
}

/// WIN-CPU：CIM 性能计数器全进程表（单次 powershell 调用；失败 None 回退 tasklist）
/// WIN-PERF：3s TTL 进程级缓存——一轮采样 N 个运行中服务共享同一份进程表
/// （PowerShell 冷启动 ~0.3-0.8s CPU + 瞬态内存；无缓存时 N 服务 = N 次进程风暴）
#[cfg(windows)]
fn cim_perf_rows() -> Option<Vec<(u32, String, f32, f32)>> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    type PerfCacheVal = Option<(Instant, Option<Vec<(u32, String, f32, f32)>>)>;
    static CACHE: Mutex<PerfCacheVal> = Mutex::new(None);
    const TTL: Duration = Duration::from_secs(3);
    let mut slot = CACHE.lock().unwrap();
    if let Some((at, rows)) = slot.as_ref() {
        if at.elapsed() < TTL {
            return rows.clone();
        }
    }
    let out = crate::util::run_capture_timeout(
        "powershell",
        [
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Select-Object IDProcess,Name,PercentProcessorTime,WorkingSet | ConvertTo-Csv -NoTypeInformation",
        ]
        .as_slice(),
        std::time::Duration::from_secs(8),
    )?;
    let rows = if out.status.success() {
        Some(parse_perf_rows(&String::from_utf8_lossy(&out.stdout)))
    } else {
        None
    };
    *slot = Some((Instant::now(), rows.clone()));
    rows
}

/// WIN-RES：Windows 资源采样（tasklist 全表 → 映像名匹配 def.processes，.exe 归一不区分大小写）
#[cfg(windows)]
fn collect_usage_win(def: &catalog::ServiceDef) -> ResourceUsage {
    // WIN-CPU：优先 CIM 性能计数器（CPU% 直接可用 + 内存）；失败回退 tasklist（内存 only）
    if let Some(rows) = cim_perf_rows() {
        let mut pids: Vec<u32> = vec![];
        let mut cpu = 0.0f32;
        let mut mem_mb = 0.0f32;
        for (pid, image, pct, ws_mb) in rows {
            let base = image.strip_suffix(".exe").unwrap_or(&image);
            if def.processes.iter().any(|pr| base.eq_ignore_ascii_case(pr)) {
                if !pids.contains(&pid) {
                    pids.push(pid);
                }
                cpu += pct;
                mem_mb += ws_mb;
            }
        }
        if !pids.is_empty() {
            let uptime = win_process_uptime(&pids);
            return ResourceUsage {
                pids,
                cpu,
                mem_mb,
                uptime_sec: uptime,
                uptime_text: uptime.map(format_uptime),
            };
        }
    }
    let table = Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let mut pids: Vec<u32> = vec![];
    let mut mem_mb = 0.0f32;
    for (pid, image, mb) in crate::ports::parse_tasklist_rows(&table) {
        let base = image.strip_suffix(".exe").unwrap_or(&image);
        if def.processes.iter().any(|pr| base.eq_ignore_ascii_case(pr)) {
            if !pids.contains(&pid) {
                pids.push(pid);
            }
            mem_mb += mb;
        }
    }
    let uptime = win_process_uptime(&pids);
    ResourceUsage {
        pids,
        cpu: 0.0,
        mem_mb,
        uptime_sec: uptime,
        uptime_text: uptime.map(format_uptime),
    }
}

/// WIN-CPU 续：命中进程的最早启动时间 → uptime 秒（单次 CIM 查询；失败 None）
/// WIN-PERF：同 cim_perf_rows——10s TTL 缓存全进程启动表（uptime 粒度秒级展示，10s 陈旧无感）
#[cfg(windows)]
fn win_process_uptime(pids: &[u32]) -> Option<u64> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    if pids.is_empty() {
        return None;
    }
    type MemCacheVal = Option<(Instant, Option<Vec<(u32, u64)>>)>;
    static CACHE: Mutex<MemCacheVal> = Mutex::new(None);
    const TTL: Duration = Duration::from_secs(10);
    let list = {
        let mut slot = CACHE.lock().unwrap();
        if let Some((at, cached)) = slot.as_ref() {
            if at.elapsed() < TTL {
                cached.clone()
            } else {
                let fresh = query_process_creation();
                *slot = Some((Instant::now(), fresh.clone()));
                fresh
            }
        } else {
            let fresh = query_process_creation();
            *slot = Some((Instant::now(), fresh.clone()));
            fresh
        }?
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let earliest = list
        .into_iter()
        .filter(|(pid, _)| pids.contains(pid))
        .map(|(_, created)| created)
        .min()?;
    Some(now.saturating_sub(earliest))
}

/// WIN-PERF：Win32_Process 启动时间原始查询（win_process_uptime 的缓存未命中臂）
#[cfg(windows)]
fn query_process_creation() -> Option<Vec<(u32, u64)>> {
    let out = crate::util::run_capture_timeout(
        "powershell",
        [
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_Process | Select-Object ProcessId,CreationDate | ConvertTo-Csv -NoTypeInformation",
        ]
        .as_slice(),
        std::time::Duration::from_secs(8),
    )?;
    if !out.status.success() {
        return None;
    }
    Some(parse_process_creation(&String::from_utf8_lossy(
        &out.stdout,
    )))
}

/// WIN-CPU 续：Win32_Process CreationDate CSV → (pid, 启动 epoch)（DMTF 前 14 位 UTC 简算，bias 误差分钟级展示可接受；纯函数）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_process_creation(text: &str) -> Vec<(u32, u64)> {
    let mut out = vec![];
    let mut header: Option<Vec<String>> = None;
    for line in text.lines() {
        let l = line.trim();
        let Some(inner) = l.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
            continue;
        };
        let f: Vec<&str> = inner.split("\",\"").collect();
        if header.is_none() {
            header = Some(f.iter().map(|s| s.to_string()).collect());
            continue;
        }
        let h = header.as_ref().unwrap();
        let col = |name: &str| {
            h.iter()
                .position(|c| c == name)
                .and_then(|i| f.get(i))
                .map(|s| s.trim().to_string())
        };
        let (Some(pid), Some(created)) = (col("ProcessId"), col("CreationDate")) else {
            continue;
        };
        let Ok(pid) = pid.parse::<u32>() else {
            continue;
        };
        if created.len() < 14 {
            continue;
        }
        let num = |a: usize, b: usize| created[a..b].parse::<u64>().ok();
        let (Some(y), Some(mo), Some(d)) = (num(0, 4), num(4, 6), num(6, 8)) else {
            continue;
        };
        let (Some(hh), Some(mi), Some(ss)) = (num(8, 10), num(10, 12), num(12, 14)) else {
            continue;
        };
        let yy = if mo <= 2 { y as i64 - 1 } else { y as i64 };
        let era = if yy >= 0 { yy } else { yy - 399 } / 400;
        let yoe = yy - era * 400;
        let mp = ((mo + 9) % 12) as i64;
        let doy = (153 * mp + 2) / 5 + d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146097 + doe - 719468;
        let secs = (hh * 3600 + mi * 60 + ss) as i64;
        let epoch = (days * 86400 + secs) as u64;
        out.push((pid, epoch));
    }
    out
}

/// mac 资源采样（pgrep -x 精确名 + ps 聚合）
#[cfg(not(windows))]
fn collect_usage_mac(def: &catalog::ServiceDef) -> ResourceUsage {
    let mut pids: Vec<u32> = vec![];
    for proc_name in def.processes {
        if let Ok(out) = run_capture("/usr/bin/pgrep", &["-x", proc_name]) {
            if out.status.success() {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Ok(pid) = line.trim().parse::<u32>() {
                        if !pids.contains(&pid) {
                            pids.push(pid);
                        }
                    }
                }
            }
        }
    }
    if pids.is_empty() {
        return ResourceUsage {
            pids,
            cpu: 0.0,
            mem_mb: 0.0,
            uptime_sec: None,
            uptime_text: None,
        };
    }
    let pid_list = pids
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(",");
    // ps 失败（进程刚退出）按零占用处理，不炸采样线程
    let out = match Command::new("/bin/ps")
        .args(["-o", "%cpu=,%mem=,rss=", "-p", &pid_list])
        .output()
    {
        Ok(o) => o,
        Err(_) => {
            return ResourceUsage {
                pids,
                cpu: 0.0,
                mem_mb: 0.0,
                uptime_sec: None,
                uptime_text: None,
            }
        }
    };
    let mut cpu = 0.0f32;
    let mut rss_kb = 0.0f32;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let mut it = line.split_whitespace();
        cpu += it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let _mem = it.next();
        rss_kb += it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    }
    // 运行时长：etimes（秒）取最老进程（max）——nginx 等多进程时代表服务整体 uptime
    let uptime_sec = Command::new("/bin/ps")
        .args(["-o", "etimes=", "-p", &pid_list])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| l.trim().parse::<u64>().ok())
                .max()
        });
    ResourceUsage {
        pids,
        cpu,
        mem_mb: rss_kb / 1024.0,
        uptime_text: uptime_sec.map(format_uptime),
        uptime_sec,
    }
}

/// 全运行中服务资源采样（I2：后台落盘线程用；ps/pgrep 各服务两次调用）
pub fn sample_running_resources(groups: &[CatalogGroup]) -> Vec<(String, f32, f32)> {
    let mut out = vec![];
    for g in groups {
        for svc in &g.services {
            if !svc.running {
                continue;
            }
            let Some(def) = crate::catalog::find(&svc.id) else {
                continue;
            };
            let u = collect_usage(def);
            out.push((svc.id.clone(), u.cpu, u.mem_mb));
        }
    }
    out
}

/// 打开一个 http(s) 地址（仅限 http/https，防注入）
#[tauri::command(async)]
pub fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("仅支持 http/https 地址".into());
    }
    #[cfg(target_os = "windows")]
    return crate::util::open_with_system(&url)
        .map(|_| ())
        .map_err(|e| e.to_string());
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("/usr/bin/open")
            .arg(&url)
            .output()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[tauri::command(async)]
pub fn service_action(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    id: String,
    action: String,
) -> Result<serde_json::Value, String> {
    let r = service_action_inner(&id, &action);
    // M26：start/restart 失败自动附最近日志尾，排障免翻页
    let r = match (&r, action.as_str()) {
        (Err(e), a) if a == "start" || a == "restart" => Err(enrich_with_log_tail(&id, e)),
        _ => r,
    };
    let r = r?;
    invalidate_catalog_cache(&state);
    // 事件时间线：记录应用内服务操作
    let data_dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    crate::settings::record_service_event(&data_dir, &id, &action, "app", true);
    Ok(r)
}

/// 服务后端抽象（W2b）：对服务定义执行 start/stop/restart 动作。
/// macOS = BrewBackend（brew services）；Windows 首批 = ScmBackend（sc start/stop，
/// cfg(windows) 存根）。调用点保持后端无关，行为与原 brew 实现逐字一致。
pub trait ServiceBackend: Send + Sync {
    fn action(&self, def: &ServiceDef, verb: &str) -> Result<(bool, String), String>;
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
pub struct BrewBackend;

impl ServiceBackend for BrewBackend {
    fn action(&self, def: &ServiceDef, verb: &str) -> Result<(bool, String), String> {
        let Some(brew) = brew_path() else {
            return Err("未找到 Homebrew，无法管理服务".into());
        };

        // FB7：安装判定与目录页同源（brew list --formula --versions）。
        // 原实现用 brew services list——它只含「有 service 定义」的 formula：
        // minio/aistor tap 实测无 service 块 → 已装运行中仍恒判「未安装」，
        // 且用户手动启动的实例（自定义数据目录/参数）brew services 也停不掉。
        let installed = brew_installed_map();
        // resolve_brew_name 要求 &'static ServiceDef（trait 方法里 def 生命周期更短），内联同逻辑
        let name = def
            .brew
            .iter()
            .copied()
            .find(|c| installed.contains_key(*c))
            .or_else(|| def.brew.first().copied())
            .ok_or_else(|| format!("{} 未注册 brew formula", def.id))?;
        if !installed.contains_key(name) {
            return Err(format!(
                "{} 尚未安装，请先安装（brew install {}）",
                def.id,
                def.brew.first().unwrap_or(&def.id)
            ));
        }

        let services = brew_services_map();
        if services.contains_key(name) {
            // 有 service 定义（含从未启动的 status=none 行）→ brew services 管理
            let out = run_capture(brew.to_string_lossy().as_ref(), &["services", verb, name])
                .map_err(|e| e.to_string())?;
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            return Ok((out.status.success(), text.trim().to_string()));
        }

        // FB7：brew 安装但无 brew services 定义（minio 等）→ 进程级管理：
        // 停止按端口归属/进程名精确 TERM（顺带记住启动命令），启动优先如实报已在运行，
        // 否则按上次记录的启动命令拉起（保留用户自定义数据目录/license 等参数）
        match verb {
            "start" => start_manual_service(def, def.id),
            "stop" => stop_manual_service(def, def.id),
            "restart" => {
                let _ = stop_manual_service(def, def.id);
                start_manual_service(def, def.id)
            }
            _ => Err(format!("不支持的操作: {verb}")),
        }
    }
}

// ---------------------------------------------------------------------------
// FB7：无 brew services 定义的服务——进程级启停（macOS 手动实例托管）
// 背景：minio/aistor formula 无 service 块，用户常以自定义数据目录手动启动；
// 原动作链路「brew services list 判安装」把这类已装运行实例判成未安装。
// ---------------------------------------------------------------------------

/// 服务运行 PID：监听端口归属（含自定义覆盖端口）+ 声明进程名 pgrep 两源，
/// 均经进程命令行 family 归属校验（同族服务不误杀）
#[cfg_attr(target_os = "windows", allow(dead_code))]
fn running_service_pids(def: &ServiceDef) -> Vec<u32> {
    let family = def
        .brew
        .first()
        .copied()
        .unwrap_or(def.id)
        .split('@')
        .next()
        .unwrap_or(def.id);
    // 覆盖端口并入（用户自定义实例可能换端口）
    let overrides = crate::settings::load_service_overrides(&crate::mcp_data_dir());
    let mut extra: Vec<u16> = Vec::new();
    if let Some(ov) = overrides.get(def.id) {
        for (key, value) in ov {
            for f in crate::catalog::override_schema(def.id) {
                if f.key == key && f.kind == crate::catalog::OverrideKind::Port {
                    for v in value.split(',') {
                        if let Ok(p) = v.trim().parse::<u16>() {
                            extra.push(p);
                        }
                    }
                }
            }
        }
    }
    let ports = crate::settings::merge_ports(def.ports, &extra);

    let listen = scan_listening();
    let mut pids: Vec<u32> = Vec::new();
    for p in &ports {
        if let Some((name, pid)) = listen.get(p) {
            let name_l = name.to_lowercase();
            let name_matches = name_l.contains(&family.to_lowercase())
                || def.processes.iter().any(|pr| {
                    name_l.trim_end_matches(".exe") == pr.trim_end_matches(".exe").to_lowercase()
                });
            if name_matches || process_belongs_to(*pid, family) {
                pids.push(*pid);
            }
        }
    }
    if pids.is_empty() {
        for proc_name in def.processes {
            if let Ok(out) = run_capture("/usr/bin/pgrep", &["-x", proc_name]) {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Ok(pid) = line.trim().parse::<u32>() {
                        if process_belongs_to(pid, family) {
                            pids.push(pid);
                        }
                    }
                }
            }
        }
    }
    pids.sort_unstable();
    pids.dedup();
    pids
}

/// 启动命令记忆文件（id → {cmd, ts}）：手动实例停止时记录，供下次一键启动按原参数拉起
fn launch_cmds_file() -> std::path::PathBuf {
    crate::mcp_data_dir().join("service_launch_cmds.json")
}

fn load_launch_cmd_from(path: &std::path::Path, id: &str) -> Option<String> {
    let s = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&s).ok()?;
    v.get(id)?
        .get("cmd")?
        .as_str()
        .filter(|c| !c.trim().is_empty())
        .map(str::to_string)
}

fn save_launch_cmd_to(path: &std::path::Path, id: &str, cmd: &str) {
    let mut v: serde_json::Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if v.get(id)
        .and_then(|x| x.get("cmd"))
        .and_then(|x| x.as_str())
        == Some(cmd)
    {
        return; // 未变化不重写
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    v[id] = serde_json::json!({ "cmd": cmd, "ts": ts });
    let _ = std::fs::write(path, v.to_string());
}

fn load_launch_cmd(id: &str) -> Option<String> {
    load_launch_cmd_from(&launch_cmds_file(), id)
}

fn save_launch_cmd(id: &str, cmd: &str) {
    save_launch_cmd_to(&launch_cmds_file(), id, cmd);
}

/// 进程级停止：记录主进程启动命令 → TERM →（300ms 未退）KILL
#[cfg_attr(target_os = "windows", allow(dead_code))]
fn stop_manual_service(def: &ServiceDef, id: &str) -> Result<(bool, String), String> {
    let pids = running_service_pids(def);
    if pids.is_empty() {
        return Ok((true, format!("{id} 未在运行")));
    }
    let main_pid = pids[0].to_string();
    if let Ok(out) = run_capture("/bin/ps", &["-o", "command=", "-p", &main_pid]) {
        let cmd = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !cmd.is_empty() {
            save_launch_cmd(id, &cmd);
        }
    }
    for pid in &pids {
        let pid_s = pid.to_string();
        let _ = run_capture("/bin/kill", &["-TERM", &pid_s]);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    let mut survivors: Vec<u32> = Vec::new();
    for pid in &pids {
        let pid_s = pid.to_string();
        if run_capture("/bin/kill", &["-0", &pid_s])
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            let _ = run_capture("/bin/kill", &["-KILL", &pid_s]);
            survivors.push(*pid);
        }
    }
    Ok((
        true,
        format!(
            "已停止 {id}（进程 {}，非 brew services 管理实例）{}",
            pids.iter()
                .map(|p| p.to_string())
                .collect::<Vec<_>>()
                .join(", "),
            if survivors.is_empty() {
                String::new()
            } else {
                format!("；{} 已强制结束", survivors.len())
            }
        ),
    ))
}

/// 进程级启动：已在运行如实返回；否则按上次记录的启动命令拉起（nohup + 日志重定向）
#[cfg_attr(target_os = "windows", allow(dead_code))]
fn start_manual_service(def: &ServiceDef, id: &str) -> Result<(bool, String), String> {
    let pids = running_service_pids(def);
    if !pids.is_empty() {
        return Ok((
            true,
            format!(
                "{id} 已在运行（PID {}，应用外部启动）",
                pids.iter()
                    .map(|p| p.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    let Some(cmd) = load_launch_cmd(id) else {
        return Err(format!(
            "{id} 的 brew formula 未提供 brew services 定义，无法自动构建启动命令；\
             请先在终端手动启动一次（应用会在你下次点「停止」时记住启动命令，之后即可一键启停）"
        ));
    };
    let first = cmd.split_whitespace().next().unwrap_or("");
    if first.is_empty() || !std::path::Path::new(first).is_file() {
        return Err(format!(
            "上次记录的启动命令不可用（{first} 不存在），请手动启动一次重新记录"
        ));
    }
    let logs = crate::mcp_data_dir().join("logs");
    std::fs::create_dir_all(&logs).map_err(|e| format!("创建日志目录失败: {e}"))?;
    let log_path = logs.join(format!("{id}.log"));
    let log_q = log_path.to_string_lossy().replace('\'', "'\\''");
    let script = format!("nohup {cmd} >> '{log_q}' 2>&1 &");
    let out = run_capture("/bin/sh", &["-c", &script]).map_err(|e| format!("启动失败: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "启动失败: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok((
        true,
        format!("已按上次运行命令启动 {id}（日志 logs/{id}.log）"),
    ))
}

/// WIN-W2b：解析 `sc query <name>` 输出 → STATE 码（4=RUNNING 1=STOPPED）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_sc_query(text: &str) -> Option<u32> {
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with("STATE") {
            let code = l.split(':').nth(1)?.split_whitespace().next()?;
            return code.parse().ok();
        }
    }
    None
}

/// WIN-W2b 状态层：解析 `sc query state= all` 全表 → 服务名(小写) → RUNNING/STOPPED（纯函数，可断言）
/// 块结构：`SERVICE_NAME: X` … `STATE : 4 RUNNING`；取每块 STATE 行的首个状态关键词
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_sc_all(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut cur: Option<String> = None;
    for line in text.lines() {
        let l = line.trim();
        if let Some(n) = l.strip_prefix("SERVICE_NAME") {
            cur = Some(n.trim_start_matches(':').trim().to_ascii_lowercase());
            continue;
        }
        if let Some(name) = &cur {
            if l.starts_with("STATE") {
                for st in ["RUNNING", "STOPPED", "PAUSED"] {
                    if l.contains(st) {
                        map.insert(name.clone(), st.to_string());
                        break;
                    }
                }
                cur = None;
            }
        }
    }
    map
}

/// WIN-SVCQC：`sc qc` 配置详情（纯函数，可断言）——字段值 GBK 解码后按标签切
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ScQcDetail {
    pub service_name: String,
    pub start_type: String,
    pub binary_path: String,
    pub display_name: String,
    pub dependencies: Vec<String>,
    pub start_account: String,
}

/// WIN-SVCQC：START_TYPE 码 → 中文描述（2=自动 3=手动 4=禁用；DELAYED 为自动(延迟)）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn start_type_desc(code: u32, delayed: bool) -> String {
    let base = match code {
        2 => {
            if delayed {
                "自动（延迟启动）"
            } else {
                "自动"
            }
        }
        3 => "手动",
        4 => "已禁用",
        _ => "未知",
    };
    base.to_string()
}

/// WIN-SVCQC：解析 `sc qc <name>` 输出（GBK 解码后传入；纯函数）
/// r17-64（mac 修复）：Windows 专有 helper
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_sc_qc(text: &str) -> ScQcDetail {
    let mut d = ScQcDetail::default();
    let mut start_code: Option<u32> = None;
    let mut delayed = false;
    let mut deps = Vec::new();
    let mut in_deps = false;
    // 值可含冒号（BINARY_PATH_NAME 的 C:\），标签剥离用 strip_prefix 整体匹配而非 split(':')
    let grab = |l: &str, label: &str| -> Option<String> {
        Some(
            l.strip_prefix(label)?
                .trim_start()
                .strip_prefix(':')?
                .trim_start()
                .to_string(),
        )
    };
    for line in text.lines() {
        let l = line.trim();
        // 已知标签判定优先于依赖续行（SERVICE_START_NAME 紧跟 DEPENDENCIES 块后）
        if l.starts_with("SERVICE_NAME") {
            d.service_name = grab(l, "SERVICE_NAME").unwrap_or_default();
            in_deps = false;
        } else if l.starts_with("START_TYPE") {
            let rest = grab(l, "START_TYPE").unwrap_or_default();
            let code = rest.split_whitespace().next().and_then(|s| s.parse().ok());
            start_code = code;
            delayed = rest.contains("DELAYED");
            in_deps = false;
        } else if l.starts_with("BINARY_PATH_NAME") {
            d.binary_path = grab(l, "BINARY_PATH_NAME").unwrap_or_default();
            in_deps = false;
        } else if l.starts_with("DISPLAY_NAME") {
            d.display_name = grab(l, "DISPLAY_NAME").unwrap_or_default();
            in_deps = false;
        } else if l.starts_with("SERVICE_START_NAME") {
            d.start_account = grab(l, "SERVICE_START_NAME").unwrap_or_default();
            in_deps = false;
        } else if l.starts_with("DEPENDENCIES") {
            in_deps = true;
            // 主行可能直接带首个依赖值（多依赖时后续行以 ":" 续）
            if let Some(v) = grab(l, "DEPENDENCIES") {
                if !v.trim().is_empty() {
                    deps.push(v.trim().to_string());
                }
            }
        } else if in_deps {
            // 依赖续行以 ":" 开头（多依赖逐行）；空行继续；其他内容结束依赖块
            if let Some(dep) = l.strip_prefix(':') {
                if !dep.trim().is_empty() {
                    deps.push(dep.trim().to_string());
                }
            } else if l.is_empty() {
                // 空行不结束（依赖块与 START_NAME 间无空行，保持宽容）
            } else {
                in_deps = false;
            }
        }
    }
    if let Some(code) = start_code {
        d.start_type = start_type_desc(code, delayed);
    }
    d.dependencies = deps;
    d
}

/// WIN-SVCQC：服务配置详情（Windows=sc qc 解析；mac 不支持返回 Err——前端 isWin 才调用）
#[tauri::command(async)]
pub fn service_qc_detail(id: String) -> Result<ScQcDetail, String> {
    #[cfg(windows)]
    {
        let def = catalog::find(&id).ok_or_else(|| format!("未知服务: {id}"))?;
        let name = crate::catalog::win_scm_name(def.id)
            .or_else(|| def.brew.first().copied())
            .unwrap_or(def.id);
        let out = Command::new("sc")
            .args(["qc", name])
            .output()
            .map_err(|e| format!("sc 执行失败: {e}"))?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        if !text.contains("SERVICE_NAME") {
            let (err, _, _) = encoding_rs::GBK.decode(&out.stderr);
            return Err(format!(
                "SCM 服务 {name} 无配置详情（{}/可能未安装）",
                err.trim()
            ));
        }
        Ok(parse_sc_qc(&text))
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        Err("Windows 专有功能".into())
    }
}

/// WIN-SVCCFG：启动类型切换参数构造（纯函数，可断言）——auto/demand/disabled/delayed-auto 四态
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_sc_config_args(name: &str, mode: &str) -> Result<Vec<String>, String> {
    let start = match mode {
        "auto" => "auto",
        "demand" => "demand",
        "disabled" => "disabled",
        "delayed" => "delayed-auto",
        _ => {
            return Err(format!(
                "未知启动类型: {mode}（允许 auto/demand/disabled/delayed）"
            ))
        }
    };
    Ok(vec![
        "config".into(),
        name.into(),
        "start=".into(),
        start.into(),
    ])
}

/// WIN-SVCCFG：服务启动类型切换（写操作需提权——非提权「拒绝访问」→ win_run_elevated_ps1 UAC 重试，CRNE2-UAC 同模式）
#[tauri::command(async)]
pub fn service_config_start(id: String, mode: String) -> Result<String, String> {
    #[cfg(windows)]
    {
        let def = catalog::find(&id).ok_or_else(|| format!("未知服务: {id}"))?;
        let name = crate::catalog::win_scm_name(def.id)
            .or_else(|| def.brew.first().copied())
            .unwrap_or(def.id);
        let args = build_sc_config_args(name, &mode)?;
        let argv: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = Command::new("sc")
            .args(&argv)
            .output()
            .map_err(|e| format!("执行失败: {e}"))?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        if out.status.success() {
            return Ok(text.trim().to_string());
        }
        let (err, _, _) = encoding_rs::GBK.decode(&out.stderr);
        let err = err.trim().to_string();
        if err.contains("拒绝访问") {
            let script = crate::util::parse_arg_tokens(&format!("sc {}", args.join(" ")))
                .iter()
                .map(|a| format!("'{}'", a.replace('\'', "''")))
                .collect::<Vec<_>>()
                .join(" ");
            let elev =
                crate::util::win_run_elevated_ps1(&script).map_err(|e| format!("执行失败: {e}"))?;
            if elev.status.success() {
                return Ok("启动类型已更新（管理员授权）".into());
            }
            if elev.status.code() == Some(1) {
                return Err("已取消：未获得管理员授权（UAC）".into());
            }
            let (eout, _, _) = encoding_rs::GBK.decode(&elev.stderr);
            return Err(format!("更新失败（提权）: {}", eout.trim()));
        }
        Err(err)
    }
    #[cfg(not(windows))]
    {
        let _ = (id, mode);
        Err("Windows 专有功能".into())
    }
}

/// WIN-W2b 状态层：`sc query state= all` 一次全表 → 服务名(小写) → 状态（catalog 状态层用）
#[cfg(windows)]
fn scm_state_all() -> HashMap<String, String> {
    // r17-65（mac 侧铁律收口）：get_catalog 每 5s 轮询路径——sc.exe 虽快但低配机/AV 下也可能 stalls
    let Some(out) = crate::util::run_capture_timeout(
        "sc",
        ["query", "state=", "all"].as_slice(),
        std::time::Duration::from_secs(10),
    ) else {
        return HashMap::new();
    };
    let (decoded, _, _) = encoding_rs::GBK.decode(&out.stdout);
    parse_sc_all(&decoded)
}

/// r17-60：tasklist 映像集合（诊断/外部模块复用；内部转调 tasklist_image_set）
/// r17-63（mac 修复）：mac/linux 返回空集（svc_diagnose 的 running 判定自然为 false，不误报）
pub fn tasklist_images_pub() -> std::collections::HashSet<String> {
    #[cfg(windows)]
    {
        tasklist_image_set()
    }
    #[cfg(not(windows))]
    {
        Default::default()
    }
}

/// r17-60：sc query 文案（诊断用；parse_sc_query 复用；sc 是 Windows 独有命令）
#[cfg(windows)]
pub fn run_sc_pub(args: &[&str]) -> Result<String, String> {
    run_sc(args)
}

/// r17-60：托管 pid 信息（pid, 归一映像, startedAt）——诊断展示用
#[cfg(windows)]
pub fn managed_pid_info(id: &str) -> Option<(u32, String, u64)> {
    let rec = load_managed_pids().get(id)?.clone();
    Some((rec.pid, rec.image, rec.started_at))
}

/// r17-64（mac 修复）：mac 桩无调用点（Windows 侧才消费）
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg(not(windows))]
pub fn managed_pid_info(_id: &str) -> Option<(u32, String, u64)> {
    None
}

/// WIN-W2b 状态层：tasklist 全表映像名（小写、.exe 归一）集合——进程级 running 回退
#[cfg(windows)]
fn tasklist_image_set() -> std::collections::HashSet<String> {
    // r17-65（mac 侧铁律收口）：同 scm_state_all——5s 轮询路径必带超时
    let Some(out) = crate::util::run_capture_timeout(
        "tasklist",
        ["/FO", "CSV", "/NH"].as_slice(),
        std::time::Duration::from_secs(10),
    ) else {
        return Default::default();
    };
    let table = String::from_utf8_lossy(&out.stdout).into_owned();
    crate::ports::parse_tasklist_rows(&table)
        .into_iter()
        .map(|(_, image, _)| {
            image
                .to_ascii_lowercase()
                .trim_end_matches(".exe")
                .to_string()
        })
        .collect()
}

/// WIN-W2b：Windows SCM 后端（首批假设：SCM 服务名取 def.brew 首个候选）
#[cfg(windows)]
pub struct ScmBackend;

// ---------------------------------------------------------------------------
// WIN-MANAGED：绿色版/便携服务托管层（r17-20 三段式期 2）
// 用户在服务详情登记 exe 路径（managed_paths.json）→ start = 应用 spawn（日志重定向，
// 不注册 SCM 免提权，独立进程不随应用退出）→ stop = pid + 映像校验后 taskkill 树
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn managed_paths_file() -> std::path::PathBuf {
    crate::mcp_data_dir().join("managed_paths.json")
}

#[cfg(windows)]
fn managed_pids_file() -> std::path::PathBuf {
    crate::mcp_data_dir().join("managed_pids.json")
}

#[cfg(windows)]
fn load_managed_paths() -> HashMap<String, ManagedReg> {
    std::fs::read_to_string(managed_paths_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[cfg(windows)]
fn save_managed_paths(m: &HashMap<String, ManagedReg>) -> Result<(), String> {
    let json = serde_json::to_string_pretty(m).map_err(|e| e.to_string())?;
    std::fs::write(managed_paths_file(), json).map_err(|e| e.to_string())
}

#[cfg(windows)]
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct ManagedPid {
    pid: u32,
    started_at: u64,
    image: String,
}

/// WIN-MANAGED：登记记录（exe 路径 + 启动参数；参数按空白切分，路径含空格请登记引号内的 exe 由 Windows 解析）
/// r17-63（mac 修复）：跨平台数据结构——custom_paths_list 命令签名双平台一致（mac 返回空表）
#[derive(Clone, serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
pub struct ManagedReg {
    pub path: String,
    pub args: String,
    /// r17-45：启动环境变量（每行 KEY=VALUE；serde default 兼容旧登记文件）
    #[serde(default)]
    pub env: String,
}

#[cfg(windows)]
fn load_managed_pids() -> HashMap<String, ManagedPid> {
    std::fs::read_to_string(managed_pids_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[cfg(windows)]
fn save_managed_pids(m: &HashMap<String, ManagedPid>) -> Result<(), String> {
    let json = serde_json::to_string_pretty(m).map_err(|e| e.to_string())?;
    std::fs::write(managed_pids_file(), json).map_err(|e| e.to_string())
}

/// r17-41：pid 记录对应进程是否真实存活（pid + 归一映像双校验）——启动去重与记录清理共用
#[cfg(windows)]
fn managed_pid_alive(rec: &ManagedPid) -> bool {
    let out = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {}", rec.pid), "/FO", "CSV", "/NH"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    crate::ports::parse_tasklist_rows(&out)
        .into_iter()
        .any(|(pid, image, _)| {
            pid == rec.pid
                && image.to_ascii_lowercase().trim_end_matches(".exe")
                    == rec.image.to_ascii_lowercase().trim_end_matches(".exe")
        })
}

/// r17-41：存活的托管记录（有记录且进程真实存活）——None = 未运行或记录已失效
#[cfg(windows)]
fn managed_alive_record(id: &str) -> Option<ManagedPid> {
    let rec = load_managed_pids().get(id)?.clone();
    if managed_pid_alive(&rec) {
        Some(rec)
    } else {
        None
    }
}

/// r17-45：登记环境变量解析（每行 KEY=VALUE；空行/# 注释跳过；首个 = 分割；纯函数可断言）
/// r17-63（mac 修复）：纯函数跨平台保留供测试（mac 侧调用点全在 cfg(windows) 块内 → dead_code 注解）
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_env_pairs(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            let k = k.trim().to_string();
            if k.is_empty() {
                None
            } else {
                Some((k, v.trim().to_string()))
            }
        })
        .collect()
}

/// r17-45：scoop 层环境合并（win_scoop_env 默认 + 登记覆盖——同名键登记优先）
#[cfg(windows)]
fn scoop_env_for(def: &ServiceDef, id: &str) -> Vec<(String, String)> {
    let mut envs: Vec<(String, String)> = crate::catalog::win_scoop_env(def.id)
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    if let Some(reg) = load_managed_paths().get(id) {
        for (k, v) in parse_env_pairs(&reg.env) {
            envs.retain(|(ek, _)| ek != &k);
            envs.push((k, v));
        }
    }
    envs
}

/// WIN-MANAGED：托管启动（detached 独立进程；登记层入口——读 managed_paths.json 派生 exe/args）
#[cfg(windows)]
fn managed_start(def: &ServiceDef, id: &str) -> Result<(bool, String), String> {
    let _ = def; // 预留：按 def.id 关联 catalog 默认参数
                 // r17-41：启动去重——已在运行（pid 记录存活）不重复 spawn（原会开第二个实例并覆盖
                 // pid 记录，旧实例失控为「应用外启动」，r17-40 minio 双实例实测）
    if let Some(rec) = managed_alive_record(id) {
        return Ok((true, format!("{id} 已在运行（pid={}）", rec.pid)));
    }
    let paths = load_managed_paths();
    let reg = paths
        .get(id)
        .ok_or_else(|| format!("{id} 未登记程序路径（服务详情页可登记）"))?;
    managed_spawn(id, &reg.path, &reg.args, parse_env_pairs(&reg.env))
}

/// WIN-MANAGED / WIN-W2b4：托管 spawn 核心（登记层与 scoop 自动派生层共用）
/// exe 存在校验 + 日志重定向 logs\<id>.log + pid 落盘（managed_pids.json，stop 侧映像校验防误杀）
#[cfg(windows)]
fn managed_spawn(
    id: &str,
    exe: &str,
    args: &str,
    envs: Vec<(String, String)>,
) -> Result<(bool, String), String> {
    if !std::path::Path::new(exe).is_file() {
        return Err(format!("登记的程序不存在: {exe}"));
    }
    let data = crate::mcp_data_dir();
    let logs = data.join("logs");
    std::fs::create_dir_all(&logs).map_err(|e| format!("创建日志目录失败: {e}"))?;
    let log_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join(format!("{id}.log")))
        .map_err(|e| format!("打开日志文件失败: {e}"))?;
    let log_file_err = log_file
        .try_clone()
        .map_err(|e| format!("复制日志句柄失败: {e}"))?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    std::fs::write(
        logs.join(format!("{id}.log")),
        format!("---- 托管启动 {ts} ----\n"),
    )
    .ok();
    // 直接 spawn exe（无 shell）；继承隐藏控制台（AllocConsole），输出走日志文件
    let mut cmd = Command::new(exe);
    for (k, v) in &envs {
        cmd.env(k, v);
    }
    for a in crate::util::parse_arg_tokens(args) {
        cmd.arg(a);
    }
    // FB：cwd 指向托管数据目录——原继承应用进程 cwd（= StackDeck 安装目录），
    // redis 等按相对路径写数据的服务把 dump.rdb 落进了安装目录
    let svc_data = service_data_dir(id);
    std::fs::create_dir_all(&svc_data).map_err(|e| format!("创建服务数据目录失败: {e}"))?;
    cmd.current_dir(&svc_data);
    cmd.stdout(std::process::Stdio::from(
        log_file.try_clone().map_err(|e| e.to_string())?,
    ))
    .stderr(std::process::Stdio::from(log_file_err));
    let child = cmd.spawn().map_err(|e| format!("启动失败: {e}"))?;
    // r17-36：写入侧归一（小写 + 剥 .exe）——与 tasklist 映像比对/前端语义一致
    let image = std::path::Path::new(exe)
        .file_name()
        .map(|f| f.to_string_lossy().to_ascii_lowercase())
        .map(|s| s.trim_end_matches(".exe").to_string())
        .unwrap_or_default();
    let mut pids = load_managed_pids();
    pids.insert(
        id.to_string(),
        ManagedPid {
            pid: child.id(),
            started_at: ts,
            image,
        },
    );
    save_managed_pids(&pids).map_err(|e| format!("保存 pid 失败: {e}"))?;
    Ok((true, format!("已启动（托管 pid={}）", child.id())))
}

/// WIN-MANAGED：托管停止（pid + 映像校验防 PID 复用误杀 → taskkill /T /F 树杀）
#[cfg(windows)]
fn managed_stop(id: &str) -> Result<(bool, String), String> {
    let mut pids = load_managed_pids();
    let Some(rec) = pids.get(id).cloned() else {
        // r17-41：停止一个没有运行记录的服务不是错误（常见：服务本就未在运行）——
        // 原「可能由应用外启动」报错让用户困惑；应用外启动的 scoop 实例由清扫层兜底
        return Ok((true, format!("{id} 未在运行（无托管记录）")));
    };
    // r17-64（mac 审查）：铁律统一——spawn 必带超时（tasklist 极少挂但用户手动路径同样收口）
    let Some(out) = crate::util::run_capture_timeout(
        "tasklist",
        ["/FI", &format!("PID eq {}", rec.pid), "/FO", "CSV", "/NH"].as_slice(),
        std::time::Duration::from_secs(10),
    ) else {
        return Err("tasklist 查询超时（10s）——请稍后重试停止".into());
    };
    let table = String::from_utf8_lossy(&out.stdout);
    // r17-36 修复：映像比对两侧归一（先小写再剥 .exe）——tasklist 对隐藏窗口派生进程返回
    // 大写映像（PING.EXE 实测），大小写敏感剥壳失效 → 恒判「PID 复用」→ 停止只清记录不杀进程
    let image_now = crate::ports::parse_tasklist_rows(&table)
        .into_iter()
        .find(|(pid, _, _)| *pid == rec.pid)
        .map(|(_, image, _)| image.to_ascii_lowercase());
    let rec_img = rec.image.to_ascii_lowercase();
    match image_now {
        Some(img) if img.trim_end_matches(".exe") == rec_img.trim_end_matches(".exe") => {}
        Some(img) if img == rec_img => {}
        Some(img) => {
            pids.remove(id);
            save_managed_pids(&pids).ok();
            return Err(format!(
                "pid {} 现运行 {} 而非登记的 {}——疑似 PID 复用，已清除记录未杀进程",
                rec.pid, img, rec.image
            ));
        }
        None => {
            pids.remove(id);
            save_managed_pids(&pids).ok();
            return Ok((true, "进程已不存在（清理托管记录）".to_string()));
        }
    }
    let kill = Command::new("taskkill")
        .args(["/PID", &rec.pid.to_string(), "/T", "/F"])
        .output()
        .map_err(|e| format!("执行失败: {e}"))?;
    let killed = kill.status.success();
    pids.remove(id);
    save_managed_pids(&pids).ok();
    if killed {
        Ok((true, format!("已停止（托管 pid={}）", rec.pid)))
    } else {
        Err(format!(
            "停止失败: {}",
            String::from_utf8_lossy(&kill.stderr).trim()
        ))
    }
}

/// WIN-MANAGED：托管动作分发（start/stop/restart；restart = stop + start）
#[cfg(windows)]
fn managed_action(def: &ServiceDef, id: &str, verb: &str) -> Result<(bool, String), String> {
    match verb {
        "start" => managed_start(def, id),
        "stop" => managed_stop(id),
        "restart" => {
            let _ = managed_stop(id);
            managed_start(def, id)
        }
        _ => Err(format!("托管层不支持: {verb}")),
    }
}

/// FB：便携形态可启停判定（非 SCM/scoop/登记；binaries 命中且有便携启动参数表）
#[cfg(windows)]
fn portable_launchable(def: &ServiceDef) -> bool {
    crate::catalog::win_portable_launch(def.id).is_some()
        && def
            .binaries
            .iter()
            .any(|b| crate::util::find_binary(b, false).is_some())
}

/// FB：便携形态启停（PATH/winget/choco 安装、无 SCM 注册）——数据目录用托管
/// services::<id>，复用托管 spawn/stop（pid 落盘 + 映像校验 taskkill 树杀）
#[cfg(windows)]
fn portable_action(def: &ServiceDef, id: &str, verb: &str) -> Result<(bool, String), String> {
    match verb {
        "start" => {
            // 启动去重（同 managed_start——已在运行不重复 spawn 防双实例）
            if let Some(rec) = managed_alive_record(id) {
                return Ok((true, format!("{id} 已在运行（pid={}）", rec.pid)));
            }
            let bin = def
                .binaries
                .iter()
                .find_map(|b| crate::util::find_binary(b, false))
                .ok_or_else(|| format!("未找到 {} 可执行文件", def.binaries.join("/")))?;
            let args_t = crate::catalog::win_portable_launch(def.id)
                .ok_or_else(|| format!("{id} 暂无便携启动参数"))?;
            let data = service_data_dir(id);
            std::fs::create_dir_all(&data).map_err(|e| format!("创建数据目录失败: {e}"))?;
            let args = args_t.replace("{data}", data.to_string_lossy().as_ref());
            let envs = crate::catalog::win_scoop_env(def.id)
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            managed_spawn(id, bin.to_string_lossy().as_ref(), &args, envs)
        }
        "stop" => managed_stop(id),
        "restart" => {
            let _ = managed_stop(id);
            portable_action(def, id, "start")
        }
        _ => Err(format!("便携层不支持: {verb}")),
    }
}

/// WIN-W2b4（r17-36）：scoop 形态服务进程级启停（SCM 未注册时兜底，nginx/caddy 等绿色形态）
/// start：catalog::win_scoop_launch 表派生 apps/<id>/current/<exe> + 参数模板（{dir}=current
/// 目录），复用托管 spawn 核心（日志重定向 + pid 落盘）；stop/restart：托管层同款
/// （pid + 映像校验 taskkill 树）。表无该服务或 exe 缺失 → Err（调用方回落 SCM 后端文案）。
#[cfg(windows)]
fn scoop_managed_action(def: &ServiceDef, id: &str, verb: &str) -> Result<(bool, String), String> {
    let Some((rel_exe, args_t)) = crate::catalog::win_scoop_launch(def.id) else {
        return Err(format!(
            "{id} 暂无 scoop 一键启动参数（win_scoop_launch 无表项）"
        ));
    };
    let root = scoop_root_dir().ok_or("无法定位 scoop 根目录（SCOOP/HOME 均未设置）")?;
    let dir = root.join("apps").join(def.id).join("current");
    let exe = dir.join(rel_exe);
    if !exe.is_file() {
        return Err(format!(
            "scoop 目录缺少 {rel_exe}（{} 未安装或形态不同）",
            dir.display()
        ));
    }
    let mut args = args_t.replace("{dir}", &dir.to_string_lossy());
    // FB：{data} = 托管数据目录（redis --dir 指过去，数据文件不再落进程 cwd）
    if args.contains("{data}") {
        let data = service_data_dir(id);
        let _ = std::fs::create_dir_all(&data);
        args = args.replace("{data}", data.to_string_lossy().as_ref());
    }
    let exe_s = exe.to_string_lossy().into_owned();
    match verb {
        // r17-41：启动去重（同 managed_start——已在运行不重复 spawn 防失控双实例）
        "start" => {
            if let Some(rec) = managed_alive_record(id) {
                return Ok((true, format!("{id} 已在运行（pid={}）", rec.pid)));
            }
            managed_spawn(id, &exe_s, &args, scoop_env_for(def, id))
        }
        "stop" => scoop_managed_stop(def, id),
        "restart" => {
            let _ = scoop_managed_stop(def, id);
            managed_spawn(id, &exe_s, &args, scoop_env_for(def, id))
        }
        _ => Err(format!("scoop 托管层不支持: {verb}")),
    }
}

/// WIN-W2b4：scoop 服务清扫停止——托管 pid 记录杀 + 命令行标记清扫兜底。
/// nginx/Windows 实测：初始进程 spawn 真实 master+worker 对后自行退出，taskkill /T
/// 对已死 pid 是空操作（报「已停止」但存活对仍在）——按 CommandLine 含 apps/<id>/current
/// 前缀圈定本工具派生的实例逐一 Stop-Process（用户自起的不带该标记，不误杀）。
#[cfg(windows)]
fn scoop_managed_stop(def: &ServiceDef, id: &str) -> Result<(bool, String), String> {
    let had_rec = load_managed_pids().contains_key(id);
    let (pid_ok, pid_msg) = managed_stop(id).unwrap_or_else(|e| (false, e));
    let Some((rel_exe, _)) = crate::catalog::win_scoop_launch(def.id) else {
        return Ok((pid_ok, pid_msg));
    };
    let root = scoop_root_dir().ok_or("无法定位 scoop 根目录（SCOOP/HOME 均未设置）")?;
    let dir = root.join("apps").join(def.id).join("current");
    let exe = std::path::Path::new(rel_exe)
        .file_name()
        .map(|f| f.to_string_lossy().replace('\'', "''"))
        .unwrap_or_default();
    let marker = dir.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$ps = Get-CimInstance Win32_Process -Filter \"Name='{exe}'\" | Where-Object {{ $_.CommandLine -ne $null -and $_.CommandLine.ToLower().Contains('{marker}') }}; $n = ($ps | Measure-Object).Count; $ps | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}; Write-Output $n"
    );
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .output()
        .map_err(|e| format!("清扫执行失败: {e}"))?;
    let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
    let swept: u32 = text
        .trim()
        .lines()
        .last()
        .and_then(|l| l.trim().parse().ok())
        .unwrap_or(0);
    // r17-41：无记录且清扫 0 → 区分「真未运行」与「应用外启动的实例」——
    // 停止一个没在跑的服务不是错误；映像确实在跑则诚实报错并给出口
    if !had_rec && swept == 0 {
        let images = tasklist_image_set();
        if def
            .processes
            .iter()
            .any(|p| images.contains(&p.trim_end_matches(".exe").to_ascii_lowercase()))
        {
            return Err(format!(
                "{id} 的进程在运行但非本工具启动（命令行无托管标记）；可在端口页按端口结束，或在服务详情登记程序路径后管理"
            ));
        }
        return Ok((true, format!("{id} 未在运行")));
    }
    let msg = if swept > 0 {
        format!("已停止（清扫 {swept} 个实例；{pid_msg}）")
    } else {
        pid_msg
    };
    Ok((pid_ok || swept > 0, msg))
}

/// WIN-MANAGED：启动组导出脚本构造（纯函数，可断言）——总览页「导出启动组」Windows 分支
/// 每服务按真实形态出启动行：SCM 注册 → net start；托管/绿色登记 → start "" "path" args；
/// 未安装 → rem 注释跳过。头部 @echo off，尾部 echo 完成。
/// 启动组成员：（id, 显示名, SCM 服务名, 托管启动命令, 是否已安装）
#[cfg_attr(not(windows), allow(dead_code))]
type GroupItem = (String, String, Option<String>, Option<String>, bool);

#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_group_cmd(group_name: &str, items: &[GroupItem]) -> String {
    // item: (id, display_name, scm_name, managed_path+args, installed)
    let mut lines = vec![
        "@echo off".to_string(),
        format!(
            "rem StackDeck 启动组「{group_name}」— 生成于 {}",
            chrono_now()
        ),
        "rem 逐个启动成员服务（SCM 服务 net start / 托管程序 start），单个失败不影响后续"
            .to_string(),
        String::new(),
    ];
    for (id, _name, scm, managed, _installed) in items {
        lines.push(format!("echo ==>> 启动 {id}"));
        // 托管登记优先（用户明确指定的程序路径），其次 SCM（net start），否则跳过
        if let Some(cmd) = managed {
            lines.push(format!("start \"\" {cmd}"));
            continue;
        }
        if let Some(scm) = scm {
            if *_installed {
                lines.push(format!("net start \"{scm}\""));
                continue;
            }
        }
        lines.push(format!(
            "rem {id} 未安装，跳过（可在服务页登记/安装后重新导出）"
        ));
    }
    lines.push(String::new());
    lines.push("echo ==>> 启动组全部处理完成".to_string());
    lines.join("\n") + "\n"
}

/// 纯函数辅助：当前时间秒串（避免 chrono 依赖）
#[cfg_attr(not(windows), allow(dead_code))]
fn chrono_now() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default()
}

/// WIN-MANAGED：总览页启动组导出（Windows 分支）——ids 逐个按 SCM/托管/未安装生成 .cmd 内容
#[tauri::command(async)]
pub fn win_group_script(ids: Vec<String>, group_name: String) -> Result<String, String> {
    #[cfg(windows)]
    {
        let scm_map = scm_state_all();
        let managed = load_managed_paths();
        let task_images = tasklist_image_set();
        let mut items: Vec<GroupItem> = vec![];
        for id in &ids {
            let Some(def) = catalog::find(id) else {
                continue;
            };
            let scm_name = crate::catalog::win_scm_name(def.id)
                .or_else(|| def.brew.first().copied())
                .unwrap_or(def.id)
                .to_string();
            let in_scm = scm_map.contains_key(&scm_name.to_ascii_lowercase());
            let proc_running = def
                .processes
                .iter()
                .any(|p| task_images.contains(&p.trim_end_matches(".exe").to_ascii_lowercase()));
            let reg = managed.get(id);
            let managed_cmd = reg
                .map(|r| {
                    let exe = r.path.clone();
                    if r.args.trim().is_empty() {
                        format!("\"{exe}\"")
                    } else {
                        format!("\"{exe}\" {}", r.args)
                    }
                })
                .filter(|_| std::path::Path::new(&reg.as_ref().unwrap().path).is_file());
            let installed = in_scm || proc_running || managed_cmd.is_some();
            items.push((
                def.id.to_string(),
                def.id.to_string(),
                Some(scm_name),
                managed_cmd,
                installed,
            ));
        }
        Ok(build_group_cmd(&group_name, &items))
    }
    #[cfg(not(windows))]
    {
        let _ = (ids, group_name);
        Err("Windows 专有功能".into())
    }
}

/// WIN-MANAGED：登记/更新服务程序路径与启动参数（绿色版 exe 绝对路径；args 空串=无参）
#[tauri::command(async)]
pub fn custom_path_set(
    id: String,
    path: String,
    args: String,
    env: Option<String>,
) -> Result<String, String> {
    #[cfg(windows)]
    {
        if catalog::find(&id).is_none() {
            return Err(format!("未知服务: {id}"));
        }
        let p = path.trim().to_string();
        if !p.is_empty() && !std::path::Path::new(&p).is_file() {
            return Err(format!("程序文件不存在: {p}"));
        }
        let mut m = load_managed_paths();
        let was_empty = p.is_empty();
        if was_empty {
            m.remove(&id);
        } else {
            m.insert(
                id.clone(),
                ManagedReg {
                    path: p,
                    args: args.trim().to_string(),
                    env: env.unwrap_or_default().trim().to_string(),
                },
            );
        }
        save_managed_paths(&m).map_err(|e| format!("保存失败: {e}"))?;
        Ok(if was_empty {
            "已清除登记路径".into()
        } else {
            "程序路径已登记".into()
        })
    }
    #[cfg(not(windows))]
    {
        let _ = (id, path, env, args);
        Err("Windows 专有功能".into())
    }
}

/// WIN-MANAGED：全部登记（前端服务详情展示；HashMap<id, {path, args, env}>）
#[tauri::command(async)]
pub fn custom_paths_list() -> HashMap<String, ManagedReg> {
    #[cfg(windows)]
    {
        load_managed_paths()
    }
    #[cfg(not(windows))]
    {
        Default::default()
    }
}

#[cfg(windows)]
fn run_sc(args: &[&str]) -> Result<String, String> {
    let out = Command::new("sc")
        .args(args)
        .output()
        .map_err(|e| format!("sc 执行失败: {e}"))?;
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

#[cfg(windows)]
impl ServiceBackend for ScmBackend {
    fn action(&self, def: &ServiceDef, verb: &str) -> Result<(bool, String), String> {
        let name = crate::catalog::win_scm_name(def.id)
            .or_else(|| def.brew.first().copied())
            .unwrap_or(def.id);
        let first = run_sc(&["query", name]).unwrap_or_default();
        if first.contains("1060") {
            return Err(format!(
                "SCM 服务 {name} 未安装（请先经 scoop/winget/安装器安装）"
            ));
        }
        let state = || parse_sc_query(&first);
        let mut log: Vec<String> = vec![];
        match verb {
            "start" | "stop" | "restart" => {
                if verb == "restart" {
                    log.push(run_sc(&["stop", name]).unwrap_or_default());
                    std::thread::sleep(std::time::Duration::from_millis(800));
                }
                if verb != "stop" {
                    log.push(run_sc(&["start", name]).unwrap_or_default());
                } else {
                    log.push(run_sc(&["stop", name]).unwrap_or_default());
                }
                std::thread::sleep(std::time::Duration::from_millis(800));
                let want_running = verb != "stop";
                match state() {
                    Some(4) => Ok((want_running, log.join("\n"))),
                    Some(1) => Ok((!want_running, log.join("\n"))),
                    Some(_) => Ok((false, log.join("\n"))),
                    None => Ok((
                        false,
                        format!("sc query {} 无响应:\n{}", name, log.join("\n")),
                    )),
                }
            }
            other => Err(format!("SCM 后端不支持动词: {other}")),
        }
    }
}

/// 当前平台的服务后端（macOS=Brew；Windows=SCM，WIN-W2b 首批）
pub fn service_backend() -> &'static dyn ServiceBackend {
    #[cfg(windows)]
    {
        static SCM: ScmBackend = ScmBackend;
        &SCM
    }
    #[cfg(not(windows))]
    {
        static BREW: BrewBackend = BrewBackend;
        &BREW
    }
}

/// 核心实现（GUI / 托盘 / MCP 共用；缓存失效由调用方负责）
/// M26：启动失败时读取该服务首个存在的日志尾 10 行，拼进错误消息
fn enrich_with_log_tail(id: &str, err: &str) -> String {
    let Some(def) = catalog::find(id) else {
        return err.to_string();
    };
    let Some(log) = def
        .logs
        .iter()
        .find(|p| std::path::Path::new(**p).is_file())
    else {
        return err.to_string();
    };
    match crate::files::tail_file((*log).to_string(), Some(10)) {
        Ok(text) if !text.trim().is_empty() => {
            let tail: String = text
                .lines()
                .rev()
                .take(10)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            format!("{err}\n—— 最近日志（{id}）——\n{tail}")
        }
        _ => err.to_string(),
    }
}

pub fn service_action_inner(id: &str, action: &str) -> Result<serde_json::Value, String> {
    let def = catalog::find(id).ok_or_else(|| format!("未知服务: {id}"))?;
    if def.kind != Kind::Service {
        return Err(format!("{} 是运行时，不支持启动/停止", def.id));
    }
    let verb = match action {
        "start" => "start",
        "stop" => "stop",
        "restart" => "restart",
        _ => return Err(format!("不支持的操作: {action}")),
    };
    // WIN-MANAGED：登记了托管路径的服务走进程托管（绿色版），其余走 SCM/brew 后端
    // W2b4（r17-36）：SCM 未注册且 scoop 已装 → scoop 进程级托管兜底。
    // r17-37 修正：scoop 形态判定改 apps/<id> 直探（scoop_installed_set）——shim 名 ≠ 包名时
    // （redis → redis-server.exe）按 brew 名找 shim 恒扑空 → 误落 SCM 后端报「未安装」
    #[cfg(windows)]
    let (ok, output) = if load_managed_paths().contains_key(id) {
        managed_action(def, id, verb)?
    } else {
        let scm_name = crate::catalog::win_scm_name(def.id)
            .or_else(|| def.brew.first().copied())
            .unwrap_or(def.id)
            .to_string();
        let q = run_sc(&["query", &scm_name]).unwrap_or_default();
        let scm_found = !q.trim().is_empty() && !q.contains("1060");
        let in_scoop = !scm_found && scoop_installed_set().contains(&def.id.to_ascii_lowercase());
        if in_scoop && crate::catalog::win_scoop_launch(def.id).is_some() {
            scoop_managed_action(def, id, verb)?
        } else if in_scoop
            || matches!(
                crate::catalog::win_presence_with(scm_found, def),
                crate::catalog::WinPresence::ScoopShim(_)
            )
        {
            return Err(format!(
                "{id} 已由 scoop 安装（无 SCM 注册）；一键启动暂未适配该服务，可在服务详情登记程序路径后启动"
            ));
        } else if !scm_found && scoop_half_installed_set().contains(&def.id.to_ascii_lowercase()) {
            // r17-38：下载中/解压中/上次安装中断——current 未就绪，与「未安装」区分
            return Err(format!(
                "{id} 正在通过 scoop 安装（下载/解压中）或上次安装未完成；请稍候刷新服务列表后重试"
            ));
        } else if !scm_found && portable_launchable(def) {
            // FB：便携形态（PATH/winget/choco 等，非 scoop/SCM）——官方 minio.exe 曾
            // 已装却恒报「未安装」无法启停；binaries 命中且有启动参数表即托管启停
            portable_action(def, id, verb)?
        } else {
            service_backend().action(def, verb)?
        }
    };
    #[cfg(not(windows))]
    let (ok, output) = service_backend().action(def, verb)?;
    Ok(serde_json::json!({ "ok": ok, "output": output }))
}

// ---------------------------------------------------------------------------
// 一键安装（brew install，流式输出事件 install://progress）
// ---------------------------------------------------------------------------

/// WIN-INST：Windows 安装脚本（scoop 单命令；包名经 brew 家族校验，无注入面）
/// scoop_ps1：shim 绝对路径（ scoop 刚代装完、进程 PATH 未刷新时用 `& path install` 直调；None 走 PATH 裸命令）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_win_install_script(pkg: &str, scoop_ps1: Option<&str>) -> String {
    match scoop_ps1 {
        Some(p) => format!("& '{}' install '{}' 2>&1", p, pkg),
        None => format!("scoop install '{}' 2>&1", pkg),
    }
}

/// WIN-ScoopSetup：scoop 根目录定位（SCOOP 环境变量 → 注册表用户 SCOOP → HOME\scoop → USERPROFILE\scoop）
/// r17-35 加注册表直读：代装完（变量写注册表）本进程 env 未刷新的场景
#[cfg(windows)]
fn scoop_root_dir() -> Option<std::path::PathBuf> {
    std::env::var("SCOOP")
        .ok()
        .or_else(|| crate::util::registry_user_env("SCOOP"))
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .ok()
                .map(|h| std::path::PathBuf::from(h).join("scoop"))
        })
}

/// WIN-ScoopSetup：scoop apps 目录已**完整**安装的包名集合（apps/<id>/current 就绪）——
/// 绿色/便携形态的 installed 判定源。r17-38 修正：scoop 在安装一开始就建 apps/<id> 目录，
/// 下载中/解压中的半成品也曾被计入 → UI 提前出现启动按钮（用户报告）；current 链接是
/// scoop 安装完成的权威标志，以此为准
#[cfg(windows)]
fn scoop_installed_set() -> std::collections::HashSet<String> {
    scoop_apps_set(|dir| dir.join("current").exists())
}

/// r17-38：apps/<id> 目录存在但 current 未就绪（下载中/解压中/上次安装中断的半成品）——
/// 供启动动作给出「安装未完成」引导文案，与「完全未安装」区分
#[cfg(windows)]
fn scoop_half_installed_set() -> std::collections::HashSet<String> {
    scoop_apps_set(|dir| !dir.join("current").exists())
}

#[cfg(windows)]
fn scoop_apps_set(f: impl Fn(&std::path::Path) -> bool) -> std::collections::HashSet<String> {
    let Some(root) = scoop_root_dir() else {
        return Default::default();
    };
    let Ok(rd) = std::fs::read_dir(root.join("apps")) else {
        return Default::default();
    };
    rd.flatten()
        .filter(|e| f(&e.path()))
        .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase())
        .collect()
}

/// WIN-ScoopSetup：scoop 代装脚本构造（纯函数，可断言；双源：官方失败自动 gitee 镜像）
/// dir 指定时持久化 SCOOP 用户变量 + 以 -ScoopDir 参数传入安装器（官方与 gitee 脚本同签名）
/// r17-64（mac 修复）：Windows 专有 helper
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_scoop_setup_script(dir: Option<&str>, gitee: bool) -> String {
    let ps_quote = |s: &str| format!("'{}'", s.replace('\'', "''"));
    const OFFICIAL: &str = "https://get.scoop.sh";
    // r17-35 修正：gitee 镜像分支为 master（raw/main 404）
    const GITEE: &str = "https://gitee.com/scoop-installer/install/raw/master/install.ps1";
    let mut lines: Vec<String> = vec!["$ErrorActionPreference = 'Stop'".into()];
    if let Some(d) = dir {
        if !d.trim().is_empty() {
            let q = ps_quote(d.trim());
            lines.push(format!(
                "[Environment]::SetEnvironmentVariable('SCOOP',{q},'User'); $env:SCOOP={q}"
            ));
        }
    }
    let install_param = match dir {
        Some(d) if !d.trim().is_empty() => format!(" -ScoopDir {}", ps_quote(d.trim())),
        _ => String::new(),
    };
    let run = |url: &str| -> String {
        if install_param.is_empty() {
            format!("iex (irm {})", ps_quote(url))
        } else {
            format!("iex \"& {{$(irm {})}}{}\"", ps_quote(url), install_param)
        }
    };
    lines.push(if gitee {
        run(GITEE)
    } else {
        format!("try {{ {} }} catch {{ {} }}", run(OFFICIAL), run(GITEE))
    });
    lines.join("; ")
}

/// WIN-ScoopSetup：目标目录就绪检查——已装则跳过；空/不存在放行；上次失败残留（仅 scoop 骨架子项）清理；其他非空报错
#[cfg(windows)]
fn ensure_scoop_target(target: &std::path::Path) -> Result<String, String> {
    if target.join("shims").join("scoop.ps1").is_file() {
        return Ok(format!("scoop 已存在于 {}（跳过安装）", target.display()));
    }
    if !target.exists() {
        return Ok(String::new()); // 新目录，安装器自行创建
    }
    let entries: Vec<String> = match std::fs::read_dir(target) {
        Ok(rd) => rd
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase())
            .collect(),
        Err(e) => return Err(format!("读取目录失败: {e}")),
    };
    if entries.is_empty() {
        return Ok(String::new()); // 空目录，安装器接受
    }
    const KNOWN: [&str; 6] = ["apps", "buckets", "cache", "persist", "shims", "workspace"];
    if entries.iter().all(|e| KNOWN.contains(&e.as_str())) {
        // 上次失败安装的 scoop 骨架残留 → 清理后重装（内容均由安装器生成，无用户数据）
        std::fs::remove_dir_all(target).map_err(|e| format!("清理上次失败残留失败: {e}"))?;
        return Ok(format!("已清理上次失败残留 {}；", target.display()));
    }
    Err(format!(
        "所选目录 {} 已存在且非空（非 scoop 残留）——请换一个空目录，或改用官方默认",
        target.display()
    ))
}

/// WIN-ScoopSetup：代装 scoop（用户级免提权；dir 由前端选择，空 = 官方默认 %USERPROFILE%\scoop）
/// 装完验证 <目标>\shims\scoop.ps1 存在；返回执行输出供前端展示
#[tauri::command(async)]
#[allow(clippy::needless_return)]
pub fn scoop_setup(dir: Option<String>, gitee: Option<bool>) -> Result<String, String> {
    #[cfg(windows)]
    {
        // 校验用所选目录（r17-35 修正：原 scoop_root_dir() 读父进程 env——
        // 自定义目录时 SCOOP 变量由子进程/注册表设置，父进程读不到 → 假失败）
        let dir_s = dir.clone().filter(|d| !d.trim().is_empty());
        let target: std::path::PathBuf = dir_s
            .as_deref()
            .map(std::path::PathBuf::from)
            .or_else(scoop_root_dir)
            .ok_or_else(|| "无法定位 scoop 目标目录（HOME/USERPROFILE 均未设置）".to_string())?;
        let pre = ensure_scoop_target(&target)?;
        let script = build_scoop_setup_script(dir.as_deref(), gitee.unwrap_or(false));
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .output()
            .map_err(|e| format!("执行失败: {e}"))?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        let (errt, _, _) = encoding_rs::GBK.decode(&out.stderr);
        let shim_ok = target.join("shims").join("scoop.ps1").is_file();
        if shim_ok && out.status.success() {
            Ok(format!(
                "{}scoop 安装成功{}\n{}",
                pre,
                dir.as_deref()
                    .filter(|d| !d.trim().is_empty())
                    .map(|d| format!("（SCOOP={d}）"))
                    .unwrap_or_default(),
                text.trim()
            ))
        } else if !out.status.success() {
            Err(format!("scoop 安装失败: {}{}", text.trim(), errt.trim()))
        } else {
            Err("scoop 安装流程结束但未检测到 shims\\scoop.ps1——请检查安装输出".into())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (dir, gitee);
        Err("Windows 专有功能".into())
    }
}

/// 构造安装脚本：stderr 并入 stdout（单管道读取，避免双管道死锁）
#[cfg_attr(target_os = "windows", allow(dead_code))] // WIN-INST 后 mac 专属（r15 #1）
pub fn build_install_script(brew: &str, formula: &str) -> String {
    format!(
        "exec {} install {} 2>&1",
        crate::util::shell_quote(brew),
        crate::util::shell_quote(formula)
    )
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallProgress {
    id: String,
    line: String,
    done: bool,
    ok: bool,
}

#[tauri::command(async)]
pub async fn install_service(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    formula: Option<String>,
) -> Result<serde_json::Value, String> {
    let def = catalog::find(&id).ok_or_else(|| format!("未知服务: {id}"))?;
    // WIN-INSTb：scoop 预检改 shim 直探（shims\scoop.ps1 存在或 where 命中）；缺失返回 SCOOP_SETUP_REQUIRED
    // 标记——前端识别后弹「一键安装 scoop」代装窗（r17-20，用户级免提权目录可选），不再只给文案
    #[cfg(windows)]
    let scoop_ps1: Option<String> = scoop_root_dir()
        .map(|r| r.join("shims").join("scoop.ps1"))
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned());
    #[cfg(windows)]
    {
        let where_ok = std::process::Command::new("where")
            .arg("scoop")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if scoop_ps1.is_none() && !where_ok {
            return Err("SCOOP_SETUP_REQUIRED: 未找到 scoop。可在弹窗中一键安装（用户级免提权，目录可自定义），或自行从 https://scoop.sh 安装。".into());
        }
    }
    #[cfg(windows)]
    {
        // r17-39：跨重启并发防撞——app 重启会清内存安装锁（state.installing），而 scoop 安装
        // 进程（大包下载 40min+ 级）独立存活；查运行中的 scoop install 进程（覆盖用户终端手起），
        // 命中同包 → 明确报「仍在运行」，不放行第二轮（r17-37 minio 重试撞缓存文件实测）。
        // 三子串条件（scoop+install+包名）+ 排除自身 $PID；无 Name 过滤以覆盖 cmd.exe 手起
        let pkg = def.brew.first().copied().unwrap_or(def.id).to_string();
        let script = format!(
            "(Get-CimInstance Win32_Process | Where-Object {{ $_.CommandLine -ne $null -and $_.ProcessId -ne $PID -and $_.CommandLine.ToLower().Contains('scoop') -and $_.CommandLine.ToLower().Contains('install') -and $_.CommandLine.ToLower().Contains('{pkg}') }} | Measure-Object).Count"
        );
        let running = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .output()
            .ok()
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .trim()
                    .lines()
                    .last()
                    .and_then(|l| l.trim().parse::<u32>().ok())
            })
            .unwrap_or(0);
        if running > 0 {
            return Err(format!(
                "检测到 {pkg} 的 scoop 安装进程仍在运行（大包下载耗时较长）；请等待其完成后刷新服务列表，或结束后重试"
            ));
        }
    }
    #[cfg(not(windows))]
    let Some(brew) = brew_path() else {
        return Err("未找到 Homebrew，无法安装".into());
    };
    {
        let mut inst = state.installing.lock().unwrap();
        if !inst.insert(id.clone()) {
            return Err("该服务正在安装中".into());
        }
    }
    // 未指定 formula 时安装首选候选；指定时校验属于该服务的版本家族
    let base = def.brew.first().unwrap_or(&def.id).to_string();
    let formula = match formula {
        Some(f) => {
            let allowed = def.brew.iter().any(|c| *c == f) || f.starts_with(&format!("{base}@"));
            if !allowed {
                return Err(format!("{f} 不属于 {id} 的版本家族"));
            }
            f
        }
        None => base,
    };
    #[cfg(not(windows))]
    let brew_s = brew.to_string_lossy().into_owned();
    let app2 = app.clone();
    let id2 = id.clone();

    let result = tauri::async_runtime::spawn_blocking(move || {
        // WIN-INST：Windows 走 scoop（powershell 单命令），mac 走 brew 脚本；输出单管道一致
        // WIN-ScoopSetup：shim 绝对路径优先（代装完 scoop 进程 PATH 未刷新场景）
        #[cfg(windows)]
        let script = build_win_install_script(&formula, scoop_ps1.as_deref());
        #[cfg(not(windows))]
        let script = build_install_script(&brew_s, &formula);
        // r17-36：-ExecutionPolicy Bypass 进程级放行（不改系统策略）——scoop shim 即 scoop.ps1
        // 脚本文件，Restricted 执行策略下 spawn 的 powershell 默认拒绝运行（用户报告
        // 「nginx 等服务安装一直失败」根因）；scoop 代装（run_scoop_setup）此前已带同参数
        let (prog, shell_args): (&str, &[&str]) = if cfg!(windows) {
            (
                "powershell",
                &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"],
            )
        } else {
            ("/bin/sh", &["-c"])
        };
        let child = Command::new(prog)
            .args(shell_args)
            .arg(&script)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null()) // 已被脚本 2>&1 并入 stdout
            .spawn();
        let mut collected = String::new();
        let ok = match child {
            Ok(mut c) => {
                let mut reader = c.stdout.take().map(BufReader::new);
                for r in reader.iter_mut() {
                    let mut line = String::new();
                    loop {
                        line.clear();
                        match r.read_line(&mut line) {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {
                                let l = line.trim_end().to_string();
                                collected.push_str(&l);
                                collected.push('\n');
                                let _ = app2.emit(
                                    "install://progress",
                                    InstallProgress {
                                        id: id2.clone(),
                                        line: l,
                                        done: false,
                                        ok: true,
                                    },
                                );
                            }
                        }
                    }
                }
                match c.wait() {
                    Ok(st) => st.success(),
                    Err(_) => false,
                }
            }
            Err(e) => {
                collected.push_str(&format!("启动安装进程失败: {e}"));
                false
            }
        };
        let done_line = if ok {
            "== 安装完成 ==".to_string()
        } else {
            "== 安装失败 ==".to_string()
        };
        let _ = app2.emit(
            "install://progress",
            InstallProgress {
                id: id2.clone(),
                line: done_line,
                done: true,
                ok,
            },
        );
        (ok, collected)
    })
    .await;

    // 无论成功还是任务异常，都必须释放安装锁（否则该服务永久显示"安装中"）
    state.installing.lock().unwrap().remove(&id);
    let result = result.map_err(|e| format!("安装任务失败: {e}"))?;
    let (ok, output) = result;
    if ok {
        invalidate_catalog_cache(&state);
    }
    Ok(serde_json::json!({ "ok": ok, "output": output }))
}

/// WIN-UNINST（r17-40）：scoop 卸载核心（GUI / MCP 共用；同步阻塞，调用方负责放线程池）
/// 前置：仅 scoop 完整安装（apps/<id>/current 就绪）放行；先尽力停服（进程占用会让
/// scoop uninstall 报「instances still running」）；卸载后清理托管登记/pid 残留
pub fn scoop_uninstall_inner(
    id: &str,
    formula: Option<String>,
) -> Result<serde_json::Value, String> {
    let def = catalog::find(id).ok_or_else(|| format!("未知服务: {id}"))?;
    #[cfg(windows)]
    {
        if !scoop_installed_set().contains(&def.id.to_ascii_lowercase()) {
            return Err(format!(
                "{id} 非 scoop 安装（SCM/安装器安装请用对应方式卸载）"
            ));
        }
        let base = def.brew.first().unwrap_or(&def.id).to_string();
        let pkg = match formula {
            Some(f) => {
                let allowed =
                    def.brew.iter().any(|c| *c == f) || f.starts_with(&format!("{base}@"));
                if !allowed {
                    return Err(format!("{f} 不属于 {id} 的版本家族"));
                }
                f
            }
            None => base,
        };
        // 尽力停服（托管/scoop 形态免提权；失败不阻塞——可能本来就没在跑）
        let _ = service_action_inner(id, "stop");
        std::thread::sleep(std::time::Duration::from_millis(600));
        let script = match scoop_root_dir()
            .map(|r| r.join("shims").join("scoop.ps1"))
            .filter(|p| p.is_file())
        {
            Some(shim) => format!("& '{}' uninstall '{}' 2>&1", shim.to_string_lossy(), pkg),
            None => format!("scoop uninstall '{}' 2>&1", pkg),
        };
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .output()
            .map_err(|e| format!("执行失败: {e}"))?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        let (errt, _, _) = encoding_rs::GBK.decode(&out.stderr);
        let combined = format!("{}\n{}", text.trim(), errt.trim())
            .trim()
            .to_string();
        let ok = out.status.success()
            && !combined.contains("isn't installed")
            && !combined.contains("安装失败");
        // 托管登记/pid 残留清理（登记卡登记过该服务的场景）
        let mut paths = load_managed_paths();
        if paths.remove(id).is_some() {
            save_managed_paths(&paths).ok();
        }
        let mut pids = load_managed_pids();
        if pids.remove(id).is_some() {
            save_managed_pids(&pids).ok();
        }
        Ok(serde_json::json!({ "ok": ok, "output": combined }))
    }
    #[cfg(not(windows))]
    {
        let _ = (def, formula);
        Err("Windows 专有功能（macOS 走 brew_uninstall）".into())
    }
}

/// WIN-W2b4/r17-42：scoop 形态服务的登记建议（完整安装 + 启动表命中）——
/// 返回 {path, args} 供前端登记卡预填真实路径；未装/半成品/无表项 → None
#[tauri::command]
pub fn scoop_launch_suggestion(id: String) -> Option<serde_json::Value> {
    #[cfg(windows)]
    {
        let def = catalog::find(&id)?;
        if !scoop_installed_set().contains(&def.id.to_ascii_lowercase()) {
            return None;
        }
        let (rel_exe, args_t) = crate::catalog::win_scoop_launch(def.id)?;
        let root = scoop_root_dir()?;
        let dir = root.join("apps").join(def.id).join("current");
        let exe = dir.join(rel_exe);
        if !exe.is_file() {
            return None;
        }
        Some(serde_json::json!({
            "path": exe.to_string_lossy(),
            "args": args_t.replace("{dir}", &dir.to_string_lossy()),
            "env": crate::catalog::win_scoop_env(def.id)
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("
        "),
        }))
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        None
    }
}

/// ROADMAP B1（r17-58）：服务安装判定（与 catalog 四源判定同源的轻量版，模板/外部复用）
pub fn service_installed_bool(id: &str) -> bool {
    let Some(def) = catalog::find(id) else {
        return false;
    };
    #[cfg(windows)]
    {
        let scm_name = crate::catalog::win_scm_name(def.id)
            .or_else(|| def.brew.first().copied())
            .unwrap_or(def.id)
            .to_string();
        let q = run_sc(&["query", &scm_name]).unwrap_or_default();
        let in_scm = !q.trim().is_empty() && !q.contains("1060");
        let proc_running = def
            .processes
            .iter()
            // FB：与 build_catalog 同口径——共享进程名（java 等）不算安装证据
            .filter(|p| !crate::catalog::is_shared_process(p))
            .any(|p| {
                tasklist_image_set().contains(&p.trim_end_matches(".exe").to_ascii_lowercase())
            });
        let managed = load_managed_paths()
            .get(def.id)
            .map(|r| std::path::Path::new(&r.path).is_file())
            .unwrap_or(false);
        let in_scoop = scoop_installed_set().contains(&def.id.to_ascii_lowercase());
        // FB：与 build_catalog 同口径——binaries 命中也计为已安装（便携形态）
        let bin_present = def
            .binaries
            .iter()
            .any(|b| crate::util::find_binary(b, false).is_some());
        in_scm || proc_running || managed || in_scoop || bin_present
    }
    #[cfg(not(windows))]
    {
        let map = brew_installed_map();
        resolve_brew_name(def, &map).is_some_and(|n| map.contains_key(n))
    }
}

/// ROADMAP B1（r17-58）：同步安装核心（模板应用用；复用统一安装脚本——win=scoop(Bypass) / mac=brew）
pub fn install_service_sync(id: &str) -> Result<(bool, String), String> {
    let def = catalog::find(id).ok_or_else(|| format!("未知服务: {id}"))?;
    let formula = def.brew.first().unwrap_or(&def.id).to_string();
    #[cfg(windows)]
    {
        let scoop_ps1 = scoop_root_dir()
            .map(|r| r.join("shims").join("scoop.ps1"))
            .filter(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned());
        let where_ok = std::process::Command::new("where")
            .arg("scoop")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if scoop_ps1.is_none() && !where_ok {
            return Err("SCOOP_SETUP_REQUIRED: 未找到 scoop。可在服务页一键安装。".into());
        }
        let script = build_win_install_script(&formula, scoop_ps1.as_deref());
        Ok(run_install_capture(&script))
    }
    #[cfg(not(windows))]
    {
        let brew = brew_path().ok_or("未找到 Homebrew，无法安装")?;
        let script = build_install_script(brew.to_string_lossy().as_ref(), &formula);
        Ok(run_install_capture(&script))
    }
}

/// ROADMAP B1：安装脚本统一捕获（win=powershell Bypass / mac=sh；GBK 解码，输出合并）
fn run_install_capture(script: &str) -> (bool, String) {
    #[cfg(windows)]
    let (prog, pre): (&str, &[&str]) = (
        "powershell",
        &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"],
    );
    #[cfg(not(windows))]
    let (prog, pre): (&str, &[&str]) = ("/bin/sh", &["-c"]);
    match std::process::Command::new(prog)
        .args(pre)
        .arg(script)
        .output()
    {
        Ok(o) => {
            // r17-63（mac 修复）：encoding_rs 是 cfg(windows) 依赖——mac 走 UTF-8 lossy
            #[cfg(windows)]
            let (text, errt) = {
                let (t, _, _) = encoding_rs::GBK.decode(&o.stdout);
                let (e, _, _) = encoding_rs::GBK.decode(&o.stderr);
                (t, e)
            };
            #[cfg(not(windows))]
            let (text, errt) = (
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr),
            );
            (
                o.status.success(),
                format!(
                    "{}
{}",
                    text.trim(),
                    errt.trim()
                )
                .trim()
                .to_string(),
            )
        }
        Err(e) => (false, format!("启动安装进程失败: {e}")),
    }
}

/// WIN-UNINST：scoop 卸载（流式进度同安装——卸载输出经事件回传前端进度弹窗）
#[tauri::command(async)]
pub async fn scoop_uninstall(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    formula: Option<String>,
) -> Result<serde_json::Value, String> {
    let app2 = app.clone();
    let id2 = id.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let r = scoop_uninstall_inner(&id2, formula);
        let ok = r.as_ref().ok().map(|v| v["ok"].as_bool().unwrap_or(false));
        let _ = app2.emit(
            "install://progress",
            InstallProgress {
                id: id2.clone(),
                line: match ok {
                    Some(true) => "== 卸载完成 ==".into(),
                    Some(false) => "== 卸载失败 ==".into(),
                    None => "== 卸载出错 ==".into(),
                },
                done: true,
                ok: ok.unwrap_or(false),
            },
        );
        r
    })
    .await;
    let result = result.map_err(|e| format!("卸载任务失败: {e}"))?;
    if result.as_ref().map(|v| v["ok"].as_bool().unwrap_or(false)) == Ok(true) {
        invalidate_catalog_cache(&state);
    }
    result
}

// ---------------------------------------------------------------------------
// 多版本共存与切换（对标 FlyEnv 多版本能力）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub formula: String,
    pub installed: bool,
    pub version: Option<String>,
    pub running: bool,
}

fn brew_installed_map() -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(brew) = brew_path() {
        if let Ok(out) = run_capture(
            brew.to_string_lossy().as_ref(),
            &["list", "--formula", "--versions"],
        ) {
            map = parse_brew_versions(&String::from_utf8_lossy(&out.stdout));
        }
    }
    map
}

fn brew_services_map() -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(brew) = brew_path() {
        if let Ok(out) = run_capture(brew.to_string_lossy().as_ref(), &["services", "list"]) {
            map = parse_brew_services_table(&String::from_utf8_lossy(&out.stdout));
        }
    }
    map
}

/// 该服务是否属于版本家族（formula 在候选列表里，或是 `base@x.y` 形态）
fn in_family(def: &ServiceDef, formula: &str) -> bool {
    let base = def.brew.first().unwrap_or(&def.id);
    def.brew.contains(&formula) || formula.starts_with(&format!("{base}@"))
}

/// 列出该服务家族的全部已知版本（brew 候选 + 本机已装的 base@x 形态）
#[tauri::command(async)]
pub fn list_versions(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Vec<VersionInfo>, String> {
    let probed = state.versions.lock().unwrap().get(&id).cloned();
    list_versions_inner(&id, probed)
}

pub fn list_versions_inner(id: &str, probed: Option<String>) -> Result<Vec<VersionInfo>, String> {
    let def = catalog::find(id).ok_or_else(|| format!("未知服务: {id}"))?;
    let installed = brew_installed_map();
    let services = brew_services_map();
    let base = def.brew.first().unwrap_or(&def.id).to_string();
    // probed：PATH/opt 下真实存在的二进制版本——node/java 等非 brew 安装也能标记已安装
    let mut names: Vec<String> = def.brew.iter().map(|s| s.to_string()).collect();
    for name in installed.keys() {
        if name.starts_with(&format!("{base}@")) && !names.contains(name) {
            names.push(name.clone());
        }
    }
    names.sort();
    Ok(names
        .into_iter()
        .map(|n| {
            let inst =
                installed
                    .get(&n)
                    .cloned()
                    .or_else(|| if n == base { probed.clone() } else { None });
            VersionInfo {
                running: services.get(&n).map(|s| s == "started").unwrap_or(false),
                installed: inst.is_some(),
                version: inst,
                formula: n,
            }
        })
        .collect())
}

/// 切换默认版本：unlink 无版本号 formula，link 目标版本（keg-only 需 --force）
#[tauri::command(async)]
pub fn switch_version(id: String, formula: String) -> Result<serde_json::Value, String> {
    let def = catalog::find(&id).ok_or_else(|| format!("未知服务: {id}"))?;
    if !in_family(def, &formula) {
        return Err(format!("{formula} 不属于 {id} 的版本家族"));
    }
    let Some(brew) = brew_path() else {
        return Err("未找到 Homebrew".into());
    };
    let installed = brew_installed_map();
    if !installed.contains_key(&formula) {
        return Err(format!("{formula} 未安装，请先安装"));
    }
    let base = def.brew.first().unwrap_or(&def.id).to_string();
    let brew_s = brew.to_string_lossy().into_owned();
    let mut log = String::new();

    if base != formula && installed.contains_key(&base) {
        let out = run_capture(&brew_s, &["unlink", &base]).map_err(|e| e.to_string())?;
        log.push_str(&format!(
            "$ brew unlink {base} → {}\n",
            if out.status.success() { "ok" } else { "failed" }
        ));
    }
    let out = run_capture(&brew_s, &["link", "--overwrite", "--force", &formula])
        .map_err(|e| e.to_string())?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    log.push_str(&format!(
        "$ brew link --overwrite --force {formula} → {}\n{}",
        if out.status.success() { "ok" } else { "failed" },
        text.trim()
    ));
    if base != formula {
        log.push_str(&format!(
            "\n提示：如需切换后台服务实例，请 brew services start {formula}"
        ));
    }
    Ok(serde_json::json!({ "ok": out.status.success(), "output": log.trim() }))
}

// ---------------------------------------------------------------------------
// brew / 应用信息
// ---------------------------------------------------------------------------

#[tauri::command(async)]
pub fn app_info(app: AppHandle) -> serde_json::Value {
    let os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let brew = brew_path();
    let brew_version = brew.as_ref().and_then(|bp| {
        run_capture(bp.to_string_lossy().as_ref(), &["--version"])
            .ok()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_string()
            })
    });
    serde_json::json!({
        "os": os,
        "name": app.package_info().name,
        "version": app.package_info().version.to_string(),
        "brewPath": brew.map(|p| p.to_string_lossy().into_owned()),
        "brewVersion": brew_version,
        // MCP Server 入口：AI 客户端（ZCode/Claude 等）可直接以此命令启动
        "mcpCommand": std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().into_owned()),
    })
}

/// 服务进程详情（F14）：每 PID 完整命令行 + 打开文件数（只读）
#[derive(Debug, Clone, serde::Serialize)]
pub struct ProcDetail {
    pub pid: u32,
    pub command: String,
    pub open_files: u32,
}

/// ps command 提取（纯函数）
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_ps_command(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().to_string()
}

/// lsof -p 输出行数 → 打开文件数（纯函数）
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn count_open_files(text: &str) -> u32 {
    text.lines().filter(|l| !l.trim().is_empty()).count() as u32
}

pub fn process_detail(id: &str) -> Result<Vec<ProcDetail>, String> {
    let def = catalog::find(id).ok_or_else(|| format!("未知服务: {id}"))?;
    // PD-1：Windows 走 tasklist（映像名匹配；openFiles 无原生等价留 0）；mac 走 pgrep+ps+lsof
    #[cfg(windows)]
    {
        let table = Command::new("tasklist")
            .args(["/FO", "CSV", "/NH"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let mut out = vec![];
        for (pid, image, _) in crate::ports::parse_tasklist_rows(&table) {
            let base = image.strip_suffix(".exe").unwrap_or(&image);
            if def.processes.iter().any(|pr| base.eq_ignore_ascii_case(pr)) {
                out.push(ProcDetail {
                    pid,
                    command: image,
                    open_files: 0,
                });
            }
        }
        Ok(out)
    }
    #[cfg(not(windows))]
    let pids: Vec<u32> = {
        let mut pids: Vec<u32> = vec![];
        for proc_name in def.processes {
            if let Ok(out) = run_capture("/usr/bin/pgrep", &["-x", proc_name]) {
                if out.status.success() {
                    for line in String::from_utf8_lossy(&out.stdout).lines() {
                        if let Ok(pid) = line.trim().parse::<u32>() {
                            if !pids.contains(&pid) {
                                pids.push(pid);
                            }
                        }
                    }
                }
            }
        }
        pids
    };
    #[cfg(not(windows))]
    {
        let mut out = vec![];
        for pid in pids {
            let pid_s = pid.to_string();
            let command = run_capture("/bin/ps", &["-p", &pid_s, "-o", "command="])
                .map(|o| parse_ps_command(&String::from_utf8_lossy(&o.stdout)))
                .unwrap_or_default();
            let open_files = run_capture("/usr/sbin/lsof", &["-p", &pid_s])
                .map(|o| count_open_files(&String::from_utf8_lossy(&o.stdout)))
                .unwrap_or(0);
            out.push(ProcDetail {
                pid,
                command,
                open_files,
            });
        }
        Ok(out)
    }
}

#[tauri::command(async)]
pub fn service_process_detail(id: String) -> Result<Vec<ProcDetail>, String> {
    process_detail(&id)
}

#[cfg(test)]
mod scm_tests {
    use super::*;

    #[test]
    fn test_win_scm_name_mapping() {
        assert_eq!(crate::catalog::win_scm_name("mysql"), Some("MySQL80"));
        assert_eq!(
            crate::catalog::win_scm_name("nginx"),
            None,
            "无 SCM 服务的项回退 brew 名"
        );
    }

    #[test]
    fn test_parse_sc_query() {
        let running = "SERVICE_NAME: nginx\n        TYPE               : 10  WIN32_OWN_PROCESS\n        STATE              : 4  RUNNING\n";
        assert_eq!(parse_sc_query(running), Some(4));
        let stopped = "        STATE              : 1  STOPPED\n";
        assert_eq!(parse_sc_query(stopped), Some(1));
        assert_eq!(parse_sc_query("no state here"), None);
    }

    /// WIN-W2b 状态层：sc query state= all 全表解析——多服务块 / 状态关键词 / 服务名小写归一
    #[test]
    fn test_parse_sc_all() {
        let all = "SERVICE_NAME: MySQL80\nDISPLAY_NAME: MySQL80\n        TYPE               : 10  WIN32_OWN_PROCESS\n        STATE              : 4  RUNNING\n        EXIT_CODE          : 0\n\nSERVICE_NAME: Memurai\nDISPLAY_NAME: Memurai Developer\n        STATE              : 1  STOPPED\n\nSERVICE_NAME: ScmPause\n        STATE              : 6  PAUSED\n";
        let m = parse_sc_all(all);
        assert_eq!(m.get("mysql80").map(String::as_str), Some("RUNNING"));
        assert_eq!(m.get("memurai").map(String::as_str), Some("STOPPED"));
        assert_eq!(m.get("scmpause").map(String::as_str), Some("PAUSED"));
        assert!(!m.contains_key("display_name"));
        assert!(parse_sc_all("no blocks").is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WIN-MANAGED：真实托管往返——登记 ping.exe（带 -n 30 自持参数）→ 托管启动（pid 落盘+进程存活）→ 托管停止（树杀）→ 清理
    /// ping 自持 30 秒且不读 stdin，稳定验证「spawn + args + 进程存活 + 停止」全链；无窗口（继承隐藏控制台）
    #[test]
    #[cfg(windows)]
    fn test_managed_roundtrip() {
        // 登记到临时 id（避开真实 catalog id；直接操作存储函数）
        let mut paths = load_managed_paths();
        paths.insert(
            "__smoke_managed".into(),
            ManagedReg {
                path: "C:\\Windows\\System32\\ping.exe".into(),
                args: "-n 30 127.0.0.1".into(),
                env: String::new(),
            },
        );
        save_managed_paths(&paths).unwrap();
        let def = catalog::find("redis").unwrap();
        let (ok, out) = managed_start(&def, "__smoke_managed").unwrap();
        assert!(ok, "{out}");
        std::thread::sleep(std::time::Duration::from_millis(600));
        let pids = load_managed_pids();
        let rec = pids.get("__smoke_managed").expect("pid 应落盘");
        // 进程真实存活（tasklist 按映像匹配）——args 生效（无参 ping 会 usage 退出）
        let alive = tasklist_image_set().contains(&rec.image);
        assert!(
            alive,
            "托管进程应存活（args 生效）: {} pid={}",
            rec.image, rec.pid
        );
        // 托管停止：映像校验通过 → 树杀 → 记录清除
        let (ok2, out2) = managed_stop("__smoke_managed").unwrap();
        assert!(ok2, "{out2}");
        assert!(!load_managed_pids().contains_key("__smoke_managed"));
        // 登记清理
        let mut paths2 = load_managed_paths();
        paths2.remove("__smoke_managed");
        save_managed_paths(&paths2).unwrap();
    }

    #[test]
    fn test_proc_detail_parsers() {
        assert_eq!(
            parse_ps_command("nginx: master process nginx -g daemon off;\n"),
            "nginx: master process nginx -g daemon off;"
        );
        assert_eq!(parse_ps_command(""), "");
        assert_eq!(
            parse_ps_command("  /opt/homebrew/bin/redis-server *:6379\n"),
            "/opt/homebrew/bin/redis-server *:6379"
        );
        assert_eq!(
            count_open_files("COMMAND PID USER\nnginx 100 root\nnginx 100 root\n"),
            3
        );
        assert_eq!(count_open_files(""), 0);
    }

    #[test]
    fn test_build_install_script() {
        let s = build_install_script("/opt/homebrew/bin/brew", "php@8.3");
        // exec + 2>&1 合并流（单管道读取防死锁）+ 参数 shell 转义
        assert!(
            s.starts_with("exec '/opt/homebrew/bin/brew' install 'php@8.3' 2>&1"),
            "{s}"
        );
        // 带空格/特殊字符的路径被正确转义
        let s2 = build_install_script("/my brew/brew", "x");
        assert!(s2.contains("'"), "{s2}");
    }

    #[test]
    fn test_parse_process_creation() {
        // 2026-11-07 00:00:00 UTC = 1794009600（python calendar.timegm 复核）
        let sample = "\"ProcessId\",\"CreationDate\"\r\n\"1234\",\"20261107000000.500000+480\"\r\n\"abc\",\"bad\"";
        let rows = parse_process_creation(sample);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, 1234);
        assert_eq!(rows[0].1, 1794009600);
        assert!(parse_process_creation("garbage").is_empty());
    }

    #[test]
    fn test_parse_perf_rows() {
        let sample = "\"IDProcess\",\"Name\",\"PercentProcessorTime\",\"WorkingSet\"\r\n\"1234\",\"nginx\",\"12\",\"104857600\"\r\n\"_Total\",\"_Total\",\"96\",\"8589934592\"\r\n\"5678\",\"mysqld\",\"3\",\"524288000\"";
        let rows = parse_perf_rows(sample);
        assert_eq!(rows.len(), 2); // _Total 过滤
        assert_eq!(rows[0].0, 1234);
        assert_eq!(rows[0].1, "nginx");
        assert!((rows[0].2 - 12.0).abs() < 0.01);
        assert!((rows[0].3 - 100.0).abs() < 0.01); // 104857600 / 1024^2 = 100 MB
        assert!(parse_perf_rows("garbage").is_empty());
    }

    #[test]
    fn test_build_win_install_script() {
        assert_eq!(
            build_win_install_script("mysql", None),
            "scoop install 'mysql' 2>&1"
        );
        assert_eq!(
            build_win_install_script("php@8.3", None),
            "scoop install 'php@8.3' 2>&1"
        );
        // WIN-ScoopSetup：shim 绝对路径直调（PATH 未刷新场景）
        assert_eq!(
            build_win_install_script("mysql", Some("D:\\scoop\\shims\\scoop.ps1")),
            "& 'D:\\scoop\\shims\\scoop.ps1' install 'mysql' 2>&1"
        );
    }

    /// WIN-SVCQC：sc qc 解析——字段提取 / 多依赖续行 / START_TYPE 映射 / DELAYED / 引号路径
    #[test]
    fn test_parse_sc_qc() {
        let sample = "SERVICE_NAME: Spooler\n        TYPE               : 110  WIN32_OWN_PROCESS (interactive)\n        START_TYPE         : 2   AUTO_START\n        ERROR_CONTROL      : 1   NORMAL\n        BINARY_PATH_NAME   : C:\\WINDOWS\\System32\\spoolsv.exe\n        LOAD_ORDER_GROUP   : SpoolerGroup\n        TAG                : 0\n        DISPLAY_NAME       : Print Spooler\n        DEPENDENCIES       : RPCSS\n                           : http\n        SERVICE_START_NAME : LocalSystem\n";
        let d = parse_sc_qc(sample);
        assert_eq!(d.service_name, "Spooler");
        assert_eq!(d.start_type, "自动");
        assert_eq!(d.binary_path, "C:\\WINDOWS\\System32\\spoolsv.exe");
        assert_eq!(d.display_name, "Print Spooler");
        assert_eq!(d.dependencies, vec!["RPCSS", "http"]);
        assert_eq!(d.start_account, "LocalSystem");
        // 手动/禁用/延迟
        assert_eq!(start_type_desc(3, false), "手动");
        assert_eq!(start_type_desc(4, false), "已禁用");
        assert_eq!(start_type_desc(2, true), "自动（延迟启动）");
        // 值含冒号的引号路径（BINARY_PATH_NAME 值里再有 : 号——binPath= "C:\a:b" 罕见；labels split(':') nth(1) 只取首个冒号后整段）
        let with_colon = "SERVICE_NAME: X\n        BINARY_PATH_NAME   : C:\\a\\b.exe -k \"ns:v\"\n        SERVICE_START_NAME : NT AUTHORITY\\LocalService\n";
        let d2 = parse_sc_qc(with_colon);
        assert!(d2.binary_path.contains("b.exe"), "{:?}", d2.binary_path);
        assert_eq!(d2.start_account, "NT AUTHORITY\\LocalService");
        assert!(parse_sc_qc("no fields").service_name.is_empty());
    }

    /// WIN-MANAGED：启动组导出脚本——SCM net start / 托管 start / 未安装 rem 三态
    #[test]
    fn test_build_group_cmd() {
        let items = vec![
            (
                "mysql".to_string(),
                "mysql".to_string(),
                Some("MySQL80".to_string()),
                None,
                true,
            ),
            (
                "redis".to_string(),
                "redis".to_string(),
                Some("Memurai".to_string()),
                None,
                false,
            ),
            (
                "caddy".to_string(),
                "caddy".to_string(),
                Some("caddy".to_string()),
                Some("\"D:\\soft\\caddy\\caddy.exe\" run".to_string()),
                true,
            ),
            (
                "nginx".to_string(),
                "nginx".to_string(),
                Some("nginx".to_string()),
                None,
                false,
            ),
        ];
        let s = build_group_cmd("日常开发", &items);
        assert!(s.starts_with("@echo off"), "{s}");
        assert!(s.contains("rem StackDeck 启动组「日常开发」"), "{s}");
        assert!(s.contains("net start \"MySQL80\""), "{s}");
        assert!(
            s.contains("start \"\" \"D:\\soft\\caddy\\caddy.exe\" run"),
            "{s}"
        );
        // SCM 有名但未安装 → 跳注释；SCM 未注册也未托管 → 跳注释
        assert!(s.matches("rem ").count() >= 2, "{s}");
        assert!(s.contains("rem redis 未安装"), "{s}");
        assert!(s.contains("rem nginx 未安装"), "{s}");
        assert!(s.contains("启动组全部处理完成"), "{s}");
        // 顺序保持
        let mysql_i = s.find("net start").unwrap();
        let caddy_i = s.find("caddy.exe").unwrap();
        assert!(mysql_i < caddy_i);
    }

    /// r17-45：登记环境变量解析（KEY=VALUE 行 / 注释跳过 / 空 key 剔除 / 首个 = 分割）
    #[test]
    fn test_parse_env_pairs() {
        let text = "MINIO_ROOT_USER=admin

# 注释行
MINIO_ROOT_PASSWORD=s3cret with spaces
BADLINE
 = empty key
";
        let pairs = parse_env_pairs(text);
        assert_eq!(
            pairs,
            vec![
                ("MINIO_ROOT_USER".to_string(), "admin".to_string()),
                (
                    "MINIO_ROOT_PASSWORD".to_string(),
                    "s3cret with spaces".to_string()
                ),
            ]
        );
        assert!(parse_env_pairs("").is_empty());
    }

    /// WIN-SVCCFG：启动类型切换参数——四态映射 / 非法拒绝 / sc config 参数序
    #[test]
    fn test_build_sc_config_args() {
        let auto = build_sc_config_args("MySQL80", "auto").unwrap();
        assert_eq!(auto, vec!["config", "MySQL80", "start=", "auto"]);
        let delayed = build_sc_config_args("MySQL80", "delayed").unwrap();
        assert_eq!(delayed, vec!["config", "MySQL80", "start=", "delayed-auto"]);
        for m in ["demand", "disabled"] {
            assert!(build_sc_config_args("X", m).is_ok());
        }
        assert!(build_sc_config_args("X", "boot").is_err());
        assert!(build_sc_config_args("X", "").is_err());
    }

    /// WIN-ScoopSetup：代装脚本构造——SCOOP 持久化 / 双源 fallback / 空目录=官方默认
    #[test]
    fn test_build_scoop_setup_script() {
        // 自定义目录：SCOOP 用户变量持久化 + -ScoopDir 参数 + 官方源（失败自动 gitee）
        let s = build_scoop_setup_script(Some("D:\\scoop"), false);
        assert!(
            s.contains("SetEnvironmentVariable('SCOOP','D:\\scoop','User')"),
            "{s}"
        );
        assert!(s.contains("-ScoopDir 'D:\\scoop'"), "{s}");
        assert!(s.contains("get.scoop.sh") && s.contains("gitee.com"), "{s}");
        // r17-35：gitee 镜像分支为 master（raw/main 404）
        assert!(
            s.contains("gitee.com/scoop-installer/install/raw/master/install.ps1"),
            "{s}"
        );
        assert!(!s.contains("raw/main/install.ps1"), "{s}");
        // gitee 直连源（raw/master）
        let g = build_scoop_setup_script(None, true);
        assert!(
            g.contains("gitee.com/scoop-installer/install/raw/master/install.ps1"),
            "{g}"
        );
        assert!(!g.contains("get.scoop.sh"), "{g}");
        // 无目录：无 -ScoopDir 参数
        assert!(!build_scoop_setup_script(None, false).contains("-ScoopDir"));
        // PS 单引号转义
        let q = build_scoop_setup_script(Some("C:\\O'Brien"), false);
        assert!(q.contains("'C:\\O''Brien'"), "{q}");
    }

    #[test]
    fn test_parse_brew_services_table() {
        let sample = "Name    Status  User File\nredis   started thyme /opt/homebrew/opt/redis/homebrew.mxcl.redis.plist\nmysql@8.4 stopped\nnginx   error   root /Library/LaunchDaemons/homebrew.mxcl.nginx.plist\n";
        let map = parse_brew_services_table(sample);
        assert_eq!(map.get("redis").unwrap(), "started");
        assert_eq!(map.get("mysql@8.4").unwrap(), "stopped");
        assert_eq!(map.get("nginx").unwrap(), "error");
        assert!(!map.contains_key("Name"));
    }

    #[test]
    fn test_parse_brew_versions() {
        let sample = "redis 7.4.1\nmysql@8.4 8.4.3\nphp 8.3.14_1\n";
        let map = parse_brew_versions(sample);
        assert_eq!(map.get("redis").unwrap(), "7.4.1");
        assert_eq!(map.get("mysql@8.4").unwrap(), "8.4.3");
    }

    #[test]
    fn test_parse_lsof_listen() {
        let sample = "COMMAND PID USER FD TYPE DEVICE SIZE/OFF NODE NAME\nrapportd 929 thyme 4u IPv4 0xabc 0t0 TCP *:49152 (LISTEN)\nmysqld 4566 thyme 25u IPv6 0xdef 0t0 TCP *:3306 (LISTEN)\nNode 1234 thyme 21u IPv4 0xfff 0t0 TCP localhost:5173 (LISTEN)\n";
        let map = parse_lsof_listen(sample);
        assert_eq!(map.get(&49152).unwrap().0, "rapportd");
        assert_eq!(map.get(&49152).unwrap().1, 929);
        assert_eq!(map.get(&3306).unwrap().0, "mysqld");
        assert_eq!(map.get(&3306).unwrap().1, 4566);
        assert_eq!(map.get(&5173).unwrap().0, "Node");
    }

    #[test]
    fn test_parse_lsof_empty() {
        assert!(parse_lsof_listen("").is_empty());
        assert!(
            parse_lsof_listen("COMMAND PID USER FD TYPE DEVICE SIZE/OFF NODE NAME\n").is_empty()
        );
    }

    #[test]
    fn test_format_uptime() {
        assert_eq!(format_uptime(42), "42 秒");
        assert_eq!(format_uptime(65), "1:05");
        assert_eq!(format_uptime(3600 * 3 + 240), "3:04:00");
        assert_eq!(format_uptime(86400 + 3661), "1天 01:01:01");
        assert_eq!(format_uptime(9 * 86400), "9天 00:00:00");
    }

    // 真机 e2e（--ignored 显式运行）：minio 脚本启动时运行时探测应带出真实数据目录
    #[test]
    #[ignore]
    fn test_minio_runtime_detection_real() {
        let state = AppState::default();
        let groups = build_catalog(&state);
        let minio = groups
            .iter()
            .flat_map(|g| &g.services)
            .find(|s| s.id == "minio")
            .expect("minio 在目录中");
        if minio.running {
            let has_runtime = minio
                .configs
                .iter()
                .any(|c| c.exists && c.is_dir && c.path.contains("MinIO/data"));
            assert!(
                has_runtime,
                "运行中 minio 应带出真实数据目录: {:?}",
                minio.configs
            );
        }
    }

    #[test]
    fn test_parse_minio_cmd() {
        // brew services 形态：certs inline、目录在末尾
        let cmd = "/opt/homebrew/bin/minio server --certs-dir=/opt/homebrew/etc/minio/certs --address=:9000 --console-address=:9001 /opt/homebrew/var/minio";
        let (data, certs) = parse_minio_cmd(cmd);
        assert_eq!(data.as_deref(), Some("/opt/homebrew/var/minio"));
        assert_eq!(certs.as_deref(), Some("/opt/homebrew/etc/minio/certs"));
        // 脚本形态：目录紧跟 server，flag 带独立值
        let cmd2 = "/opt/homebrew/bin/minio server /Volumes/DiskA/Data/ObjectStorage/MinIO/data --console-address :9001 --license /Users/thyme/soft/minio/minio.license";
        let (data2, certs2) = parse_minio_cmd(cmd2);
        assert_eq!(
            data2.as_deref(),
            Some("/Volumes/DiskA/Data/ObjectStorage/MinIO/data")
        );
        assert_eq!(certs2, None);
        // 独立 --certs-dir 值不被误认为数据目录
        let (data3, certs3) = parse_minio_cmd("minio server --certs-dir /etc/certs /data/x");
        assert_eq!(data3.as_deref(), Some("/data/x"));
        assert_eq!(certs3.as_deref(), Some("/etc/certs"));
        // 非 server 命令
        assert_eq!(parse_minio_cmd("minio --version"), (None, None));
    }

    #[test]
    #[cfg(unix)]
    fn test_expand_paths_missing() {
        // 存在的路径：exists=true
        let got = expand_paths(&["/bin/sh"], 12, false);
        assert_eq!(got.len(), 1);
        assert!(got[0].exists);
        assert!(!got[0].is_dir);

        // 不存在的显式路径：include_missing=false 剔除，true 保留并标记
        let missing = "/tmp/stackdeck-test-nonexistent-8f3a/definitely-not-here";
        assert!(expand_paths(&[missing], 12, false).is_empty());
        let got = expand_paths(&[missing], 12, true);
        assert_eq!(got.len(), 1);
        assert!(!got[0].exists);
        assert!(!got[0].is_dir);

        // glob 未命中：始终为空（不产生 exists=false 条目）
        assert!(expand_paths(&["/tmp/stackdeck-test-nonexistent-8f3a/*.log"], 12, true).is_empty());
    }

    /// FB7：手动实例启动命令记忆（停止时记录 → 下次启动按原参数拉起）
    #[test]
    fn test_launch_cmd_memory_roundtrip() {
        let dir = std::env::temp_dir().join(format!("stackdeck-launchcmd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("cmds.json");

        assert_eq!(load_launch_cmd_from(&p, "minio"), None);
        save_launch_cmd_to(&p, "minio", "/opt/homebrew/bin/minio server /data/x");
        assert_eq!(
            load_launch_cmd_from(&p, "minio").as_deref(),
            Some("/opt/homebrew/bin/minio server /data/x")
        );
        // 多服务互不覆盖
        save_launch_cmd_to(&p, "kafka", "/usr/bin/java -jar /opt/kafka.jar");
        assert_eq!(
            load_launch_cmd_from(&p, "minio").as_deref(),
            Some("/opt/homebrew/bin/minio server /data/x")
        );
        // 覆盖更新（同一 id 换参数）
        save_launch_cmd_to(&p, "minio", "/opt/homebrew/bin/minio server /data/y");
        assert_eq!(
            load_launch_cmd_from(&p, "minio").as_deref(),
            Some("/opt/homebrew/bin/minio server /data/y")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// FB7 实机 E2E（显式 `-- --ignored` 运行；仅 mac + 本机已装 minio 场景）：
    /// stop → 进程消失 → start（按记录命令拉起）→ 进程回来。
    /// 会真实中断本机 minio 约 2 秒后自动恢复。
    #[test]
    #[cfg(unix)]
    #[ignore]
    fn fb7_manual_minio_stop_start_roundtrip() {
        let Some(def) = crate::catalog::find("minio") else {
            return;
        };
        let before = running_service_pids(def);
        if before.is_empty() {
            eprintln!("[fb7] minio 未在运行，跳过实机往返");
            return;
        }
        let r = service_action_inner("minio", "stop").expect("stop 应成功");
        assert!(r["ok"].as_bool().unwrap_or(false), "{r}");
        std::thread::sleep(std::time::Duration::from_millis(800));
        assert!(running_service_pids(def).is_empty(), "stop 后进程应消失");

        let r = service_action_inner("minio", "start").expect("start 应成功");
        assert!(r["ok"].as_bool().unwrap_or(false), "{r}");
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let after = running_service_pids(def);
        assert!(!after.is_empty(), "start 后进程应存活");
        eprintln!("[fb7] ok before={before:?} after={after:?}");
    }
}
