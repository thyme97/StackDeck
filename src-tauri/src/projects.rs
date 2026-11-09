//! 项目扫描与一键启动 dev server（吸取 Laragon Quick App 思路）：
//! 扫描目录识别项目类型（package.json / artisan / docker-compose / Cargo / go.mod），
//! 以独立进程组启动 dev 命令（可整组终止，防孤儿进程），日志落盘可 tail。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    /// node | php | docker | rust | go | git | manual
    #[serde(rename = "type")]
    pub kind: String,
    /// 启动命令（sh -c 执行；为空表示无 dev 脚本，仅收录展示）
    pub command: String,
    pub auto_detected: bool,
    /// 框架徽章（G8：Next.js/Vue/Laravel…；手动收录为 None）
    #[serde(default)]
    pub framework: Option<String>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            path: String::new(),
            kind: "manual".into(),
            command: String::new(),
            auto_detected: false,
            framework: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningInfo {
    pub pid: u32,
    pub started_at: u64,
    /// 启动时的 `ps -o lstart=` 串：停止前比对，防止 PID 被系统复用后误杀无关进程
    #[serde(default)]
    pub start_lstart: String,
}

/// 运行状态只存 path；running 记录持久化在 running.json，
/// 使 GUI 进程与 MCP Server 进程看到一致的运行状态。
#[derive(Default)]
pub struct ProjectsState {
    path: Mutex<Option<PathBuf>>,
}

/// M46：供数据迁移读取项目列表（app_data_dir/projects.json）
pub fn load_projects_for(app: &AppHandle) -> Vec<Project> {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    load_projects(&dir.join("projects.json"))
}

pub fn init(app: &AppHandle) -> ProjectsState {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    ProjectsState {
        path: Mutex::new(Some(dir.join("projects.json"))),
    }
}

/// MCP Server 入口：直接指定数据目录
pub fn new_with_path(path: PathBuf) -> ProjectsState {
    ProjectsState {
        path: Mutex::new(Some(path)),
    }
}

fn projects_path(state: &ProjectsState) -> PathBuf {
    state
        .path
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(|| std::path::PathBuf::from("projects.json"))
}

fn running_path(projects_file: &Path) -> PathBuf {
    projects_file.with_file_name("running.json")
}

fn load_running(projects_file: &Path) -> HashMap<String, RunningInfo> {
    std::fs::read_to_string(running_path(projects_file))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_running(projects_file: &Path, running: &HashMap<String, RunningInfo>) {
    if let Ok(json) = serde_json::to_string_pretty(running) {
        let _ = std::fs::write(running_path(projects_file), json);
    }
}

fn load_projects(path: &Path) -> Vec<Project> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_projects(path: &Path, projects: &[Project]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(projects).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// 类型探测（纯 fs 逻辑，可单测）
// ---------------------------------------------------------------------------

/// 识别目录的项目类型与默认启动命令
pub fn detect_project(dir: &Path) -> Option<(String, String, Option<String>)> {
    if dir.join("package.json").is_file() {
        let cmd = std::fs::read_to_string(dir.join("package.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v.get("scripts").cloned())
            .and_then(|scripts| {
                let has = |k: &str| {
                    scripts
                        .get(k)
                        .and_then(|s| s.as_str())
                        .is_some_and(|s| !s.is_empty())
                };
                if has("dev") {
                    Some("npm run dev")
                } else if has("start") {
                    Some("npm start")
                } else {
                    None
                }
            })
            .unwrap_or("")
            .to_string();
        let pkg = std::fs::read_to_string(dir.join("package.json")).unwrap_or_default();
        let framework = parse_framework_from_pkgjson(&pkg);
        return Some(("node".into(), cmd, framework));
    }
    if dir.join("artisan").is_file() {
        let fw = std::fs::read_to_string(dir.join("composer.json"))
            .ok()
            .and_then(|c| parse_framework_from_composer(&c));
        return Some(("php".into(), "php artisan serve".into(), fw));
    }
    if dir.join("docker-compose.yml").is_file() || dir.join("compose.yaml").is_file() {
        return Some(("docker".into(), "docker compose up".into(), None));
    }
    if dir.join("Cargo.toml").is_file() {
        return Some(("rust".into(), "cargo run".into(), None));
    }
    if dir.join("go.mod").is_file() {
        return Some(("go".into(), "go run .".into(), None));
    }
    if dir.join(".git").exists() {
        return Some(("git".into(), String::new(), None));
    }
    None
}

/// 扫描 root（最多两层深）下的项目目录
pub fn scan_dirs(root: &Path) -> Vec<(String, PathBuf, String, String, Option<String>)> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(root) else {
        return out;
    };
    let mut entries: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && !p
                    .file_name()
                    .map(|n| n.to_string_lossy().starts_with('.'))
                    .unwrap_or(true)
        })
        .collect();
    entries.sort();
    for dir in entries {
        if let Some((kind, cmd, framework)) = detect_project(&dir) {
            out.push((
                dir.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                dir.clone(),
                kind,
                cmd,
                framework,
            ));
            continue; // 项目根不再向下扫
        }
        // 第二层
        if let Ok(sub) = std::fs::read_dir(&dir) {
            let mut subs: Vec<PathBuf> = sub
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_dir()
                        && !p
                            .file_name()
                            .map(|n| n.to_string_lossy().starts_with('.'))
                            .unwrap_or(true)
                })
                .collect();
            subs.sort();
            for sdir in subs {
                if let Some((kind, cmd, framework)) = detect_project(&sdir) {
                    out.push((
                        sdir.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        sdir.clone(),
                        kind,
                        cmd,
                        framework,
                    ));
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWithState {
    #[serde(flatten)]
    pub project: Project,
    pub running: Option<RunningInfo>,
}

#[tauri::command(async)]
pub fn get_projects(state: tauri::State<'_, ProjectsState>) -> Vec<ProjectWithState> {
    list_projects(&state)
}

/// 核心实现（GUI 与 MCP 共用）
pub fn list_projects(state: &ProjectsState) -> Vec<ProjectWithState> {
    let path = projects_path(state);
    let running = load_running(&path);
    let alive = alive_pid_set(); // r17-72：单次全表代替 N 次 /bin/ps
    load_projects(&path)
        .into_iter()
        .map(|p| {
            let running = running
                .get(&p.id)
                .cloned()
                .filter(|r| alive.contains(&r.pid));
            ProjectWithState {
                project: p,
                running,
            }
        })
        .collect()
}

/// 扫描目录并合并进项目列表（保留用户自定义 command）
#[tauri::command(async)]
pub fn scan_projects(
    state: tauri::State<'_, ProjectsState>,
    root: Option<String>,
) -> Result<Vec<ProjectWithState>, String> {
    scan_projects_inner(&state, root)
}

/// 核心实现（GUI 与 MCP 共用）
pub fn scan_projects_inner(
    state: &ProjectsState,
    root: Option<String>,
) -> Result<Vec<ProjectWithState>, String> {
    let root_s = root
        .map(|r| crate::util::expand_home(&r))
        .or_else(|| dirs::home_dir().map(|h| h.join("Projects").to_string_lossy().into_owned()))
        .unwrap_or_default();
    let root_path = PathBuf::from(&root_s);
    if !root_path.is_dir() {
        return Err(format!("扫描目录不存在: {root_s}"));
    }
    let path = projects_path(state);
    let mut projects = load_projects(&path);
    for (name, dir, kind, cmd, framework) in scan_dirs(&root_path) {
        let dir_s = dir.to_string_lossy().into_owned();
        if projects.iter().any(|p| p.path == dir_s) {
            continue;
        }
        projects.push(Project {
            id: format!("proj-{}", md5ish(&dir_s)),
            name,
            path: dir_s,
            kind,
            command: cmd,
            auto_detected: true,
            framework,
        });
    }
    save_projects(&path, &projects)?;
    let running = load_running(&path);
    let alive = alive_pid_set(); // r17-76：扫描 N 项目单查全表
    Ok(projects
        .into_iter()
        .map(|p| {
            let running = running
                .get(&p.id)
                .cloned()
                .filter(|r| alive.contains(&r.pid));
            ProjectWithState {
                project: p,
                running,
            }
        })
        .collect())
}

#[tauri::command(async)]
pub fn save_project(
    state: tauri::State<'_, ProjectsState>,
    project: Project,
) -> Result<Project, String> {
    if project.name.is_empty() || project.path.is_empty() {
        return Err("名称与路径必填".into());
    }
    if !Path::new(&project.path).is_dir() {
        return Err(format!("路径不存在: {}", project.path));
    }
    let path = projects_path(&state);
    let mut projects = load_projects(&path);
    let mut project = project;
    if project.id.is_empty() {
        project.id = format!("proj-{}", md5ish(&project.path));
        project.auto_detected = false;
    }
    match projects.iter_mut().find(|p| p.id == project.id) {
        Some(old) => *old = project.clone(),
        None => projects.push(project.clone()),
    }
    save_projects(&path, &projects)?;
    crate::settings::record_service_event(
        path.parent().unwrap_or(std::path::Path::new(".")),
        "projects",
        &format!("save {}", project.name),
        "config",
        true,
    );
    Ok(project)
}

#[tauri::command(async)]
pub fn delete_project(state: tauri::State<'_, ProjectsState>, id: String) -> Result<(), String> {
    let path = projects_path(&state);
    let mut projects = load_projects(&path);
    projects.retain(|p| p.id != id);
    save_projects(&path, &projects)?;
    crate::settings::record_service_event(
        path.parent().unwrap_or(std::path::Path::new(".")),
        "projects",
        &format!("delete {}", id),
        "config",
        true,
    );
    let _ = stop_inner(&state, &id);
    Ok(())
}

fn md5ish(s: &str) -> String {
    // 轻量稳定 id：FNV-1a 十六进制（非加密用途）
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

// ---------------------------------------------------------------------------
// 进程管理：独立进程组启动 / 整组终止
// ---------------------------------------------------------------------------

#[cfg(unix)]
use std::os::unix::process::CommandExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Windows：CREATE_NEW_PROCESS_GROUP（独立进程组等效；进程树清理由 taskkill /T 负责）
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;

/// 跨平台终止进程树：unix=kill -SIG -pgid（sh 组长，pgid=pid）；Windows=taskkill /T /F
fn kill_tree(pid: u32, sig: &str) -> std::io::Result<std::process::Output> {
    #[cfg(windows)]
    {
        let _ = sig; // taskkill /T /F 无信号语义
        let mut c = Command::new("taskkill");
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        c.output()
    }
    #[cfg(not(windows))]
    {
        Command::new("/bin/kill")
            .args([format!("-{sig}"), format!("-{pid}")])
            .output()
    }
}

/// 读取进程的 lstart 串（进程不存在返回 None）
fn pid_lstart(pid: u32) -> Option<String> {
    let out = Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "lstart="])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// PID 归属校验：当前 lstart 与记录一致（或记录缺失——兼容旧 running.json）才允许 kill
fn pid_owned(pid: u32, recorded_lstart: &str) -> bool {
    match pid_lstart(pid) {
        None => false, // 进程已不存在
        Some(now) => recorded_lstart.is_empty() || recorded_lstart == now,
    }
}

/// 进程存活判定：ps stat 排除僵尸态（kill -0 对已死未回收的进程仍返回成功）
/// r17-72：批量进程存活表（单次全表查询 → HashSet）——
/// list_projects 每 tick 对 N 项目逐个 spawn /bin/ps 违反铁律（N spawn/拍）；单查全表压到 1 次。
/// r17-73：平台分支——win=tasklist 全表（/bin/ps 在 Windows 不存在，项目运行态曾恒 false 的潜伏缺口）
fn alive_pid_set() -> std::collections::HashSet<u32> {
    #[cfg(windows)]
    {
        match crate::util::run_capture_timeout(
            "tasklist",
            ["/FO", "CSV", "/NH"].as_slice(),
            std::time::Duration::from_secs(10),
        ) {
            Some(o) => crate::ports::parse_tasklist_rows(&String::from_utf8_lossy(&o.stdout))
                .into_iter()
                .map(|(pid, _, _)| pid)
                .collect(),
            None => Default::default(),
        }
    }
    #[cfg(not(windows))]
    {
        // 僵尸态排除（doc 语义）：kill 后未回收的子进程仍在 ps 表中——stat 以 Z 开头不算存活
        match crate::util::run_capture_timeout(
            "/bin/ps",
            ["-axo", "pid=,stat="].as_slice(),
            std::time::Duration::from_secs(10),
        ) {
            Some(o) => String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| {
                    let mut it = l.split_whitespace();
                    let pid = it.next()?.parse::<u32>().ok()?;
                    let stat = it.next().unwrap_or("");
                    if stat.starts_with('Z') {
                        None
                    } else {
                        Some(pid)
                    }
                })
                .collect(),
            None => Default::default(),
        }
    }
}

fn pid_alive(pid: u32) -> bool {
    // r17-76：复用批量全表（1 spawn + 超时 + Windows 分支）——原 /bin/ps 裸调用在 Windows 恒 false 且无超时
    alive_pid_set().contains(&pid)
}

fn logs_dir(base: &Path) -> PathBuf {
    let dir = base.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub(crate) fn app_data_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
}

#[tauri::command(async)]
pub fn start_project(
    state: tauri::State<'_, ProjectsState>,
    app: AppHandle,
    id: String,
) -> Result<RunningInfo, String> {
    start_project_inner(&state, &app_data_dir(&app), &id)
}

/// 核心实现（GUI 与 MCP 共用）
pub fn start_project_inner(
    state: &ProjectsState,
    data_dir: &Path,
    id: &str,
) -> Result<RunningInfo, String> {
    let id = id.to_string();
    {
        let running = load_running(&projects_path(state));
        if let Some(r) = running.get(&id) {
            if pid_alive(r.pid) {
                return Err("项目已在运行中".into());
            }
        }
    }
    let path = projects_path(state);
    let Some(project) = load_projects(&path).into_iter().find(|p| p.id == id) else {
        return Err("项目不存在".into());
    };
    if project.command.trim().is_empty() {
        return Err("该项目没有配置启动命令".into());
    }
    if !Path::new(&project.path).is_dir() {
        return Err(format!("项目路径不存在: {}", project.path));
    }
    let log_path = logs_dir(data_dir).join(format!("{id}.log"));
    // 追加分隔线，区分多次启动
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&log_path)
    {
        use std::io::Write;
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(
            f,
            "\n===== StackDeck 启动 @ {ts} :: {} =====",
            project.command
        );
    }
    let log_file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&log_path)
        .map_err(|e| e.to_string())?;
    let log_file_err = log_file.try_clone().map_err(|e| e.to_string())?;

    // unix：sh -lc + process_group(0)（sh 成为组长，之后 kill(-pgid) 终止整棵树）
    // Windows（WIN 报告 r1 修复）：cmd /C + CREATE_NEW_PROCESS_GROUP；清理由 kill_tree→taskkill /T
    // 应用级环境变量覆盖（settings.json envOverrides）注入到启动进程
    let mut cmd = Command::new(if cfg!(windows) { "cmd" } else { "/bin/sh" });
    #[cfg(windows)]
    cmd.args(["/C", &project.command])
        .current_dir(&project.path)
        .creation_flags(CREATE_NEW_PROCESS_GROUP);
    #[cfg(unix)]
    cmd.args(["-lc", &project.command])
        .current_dir(&project.path)
        .process_group(0);
    cmd.stdout(log_file).stderr(log_file_err);
    for v in crate::envs::load_overrides(data_dir) {
        cmd.env(&v.key, &v.value);
    }
    let child = cmd.spawn().map_err(|e| format!("启动失败: {e}"))?;
    let info = RunningInfo {
        pid: child.id(),
        started_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        start_lstart: pid_lstart(child.id()).unwrap_or_default(),
    };
    let ppath = projects_path(state);
    let mut running = load_running(&ppath);
    running.insert(id, info.clone());
    save_running(&ppath, &running);
    Ok(info)
}

#[tauri::command(async)]
pub fn stop_project(state: tauri::State<'_, ProjectsState>, id: String) -> Result<String, String> {
    stop_inner(&state, &id).map(|_| "已停止".into())
}

pub(crate) fn stop_inner(state: &ProjectsState, id: &str) -> Result<Option<u32>, String> {
    let ppath = projects_path(state);
    let mut running = load_running(&ppath);
    let info = running.remove(id);
    save_running(&ppath, &running);
    let Some(info) = info else {
        return Ok(None);
    };
    kill_owned_group(&info);
    Ok(Some(info.pid))
}

/// 终止一个已记录的进程组；PID 归属校验失败（复用）则跳过
fn kill_owned_group(info: &RunningInfo) {
    if !pid_owned(info.pid, &info.start_lstart) {
        return; // PID 已被系统复用或进程不存在，不误杀
    }
    let _ = kill_tree(info.pid, "TERM");
    std::thread::sleep(std::time::Duration::from_millis(800));
    if pid_owned(info.pid, &info.start_lstart) {
        let _ = kill_tree(info.pid, "KILL");
    }
}

/// 应用退出时终止全部项目进程
pub fn kill_all(state: &ProjectsState) {
    let ppath = projects_path(state);
    let running = load_running(&ppath);
    save_running(&ppath, &HashMap::new());
    // 先整组 TERM，等待后对仍存活的 KILL 兜底（与 stop_inner 同策略）
    for info in running.values() {
        if pid_owned(info.pid, &info.start_lstart) {
            let _ = kill_tree(info.pid, "TERM");
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(800));
    for info in running.values() {
        if pid_owned(info.pid, &info.start_lstart) {
            let _ = kill_tree(info.pid, "KILL");
        }
    }
}

/// 项目日志尾部（固定路径，停止后仍可读）
#[tauri::command(async)]
pub fn project_log(app: AppHandle, id: String, lines: Option<u32>) -> Result<String, String> {
    project_log_inner(&app_data_dir(&app), &id, lines)
}

pub fn project_log_inner(data_dir: &Path, id: &str, lines: Option<u32>) -> Result<String, String> {
    let log = logs_dir(data_dir).join(format!("{id}.log"));
    if !log.exists() {
        return Ok(String::new());
    }
    crate::files::tail_file(log.to_string_lossy().as_ref().to_string(), lines)
}

/// 框架识别（G8，纯函数）：package.json deps → 框架名；无命中 None
pub fn parse_framework_from_pkgjson(json_str: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json_str).ok()?;
    let mut deps = serde_json::Map::new();
    for key in ["dependencies", "devDependencies"] {
        if let Some(d) = v.get(key).and_then(|x| x.as_object()) {
            for (k, val) in d {
                deps.insert(k.clone(), val.clone());
            }
        }
    }
    let has = |name: &str| deps.contains_key(name);
    let framework = if has("next") {
        "Next.js"
    } else if has("nuxt") {
        "Nuxt"
    } else if has("vue") {
        "Vue"
    } else if has("react") {
        "React"
    } else if has("svelte") {
        "Svelte"
    } else if has("@tauri-apps/api") {
        "Tauri"
    } else if has("express") {
        "Express"
    } else if has("vite") {
        "Vite"
    } else {
        return None;
    };
    Some(framework.to_string())
}

/// 项目名白名单（纯函数）：字母/数字/-/_，1~64，不以 - 开头
pub fn valid_project_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// quick-create 命令构建（纯函数）：(bin 候选, 参数)
pub fn create_plan(kind: &str, name: &str) -> Result<(Vec<&'static str>, Vec<String>), String> {
    match kind {
        "laravel" => Ok((
            vec!["composer"],
            vec![
                "create-project".into(),
                "--prefer-dist".into(),
                "laravel/laravel".into(),
                name.to_string(),
            ],
        )),
        "wp" => Ok((
            vec!["wp"],
            vec!["core".into(), "download".into(), format!("--path={name}")],
        )),
        "thinkphp" => Ok((
            vec!["composer"],
            vec![
                "create-project".into(),
                "--prefer-dist".into(),
                "topthink/think".into(),
                name.into(),
            ],
        )),
        "codeigniter" => Ok((
            vec!["composer"],
            vec![
                "create-project".into(),
                "--prefer-dist".into(),
                "codeigniter4/appstarter".into(),
                name.into(),
            ],
        )),
        _ => Err("未知项目类型".into()),
    }
}

/// 快速建站（M16，对标 Laragon Quick create）：laravel/wp 走官方 CLI，plain 生成 PHP 静态骨架
#[tauri::command(async)]
pub fn project_quick_create(kind: String, name: String, parent: String) -> Result<String, String> {
    let n = name.trim();
    if !valid_project_name(n) {
        return Err("项目名不合法（仅字母/数字/-/_，1~64 位）".into());
    }
    let parent_p = std::path::Path::new(parent.trim());
    if !parent_p.is_dir() {
        return Err("父目录不存在".into());
    }
    let target = parent_p.join(n);
    if target.exists() {
        return Err(format!("目录已存在: {}", target.display()));
    }
    if kind == "plain" {
        std::fs::create_dir_all(&target).map_err(|e| format!("创建失败: {e}"))?;
        std::fs::write(
            target.join("index.php"),
            format!(
                "<?php
// Created by StackDeck quick-create
echo 'Hello from {n}';
"
            ),
        )
        .map_err(|e| format!("写入失败: {e}"))?;
        return Ok(target.to_string_lossy().into_owned());
    }
    let (bins, args) = create_plan(&kind, n)?;
    let Some(bin) = bins.iter().find_map(|b| crate::util::find_binary(b, false)) else {
        return Err(format!(
            "未找到 {}（{}）",
            bins[0],
            if kind == "wp" {
                "brew install wp-cli"
            } else {
                "brew install composer"
            }
        ));
    };
    let out = std::process::Command::new(bin)
        .current_dir(parent_p)
        .args(&args)
        .output()
        .map_err(|e| format!("执行失败: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: String = err
            .trim()
            .chars()
            .rev()
            .take(400)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        return Err(format!("创建失败: {tail}"));
    }
    Ok(target.to_string_lossy().into_owned())
}

/// 在终端打开目录（M17）
#[tauri::command(async)]
pub fn open_in_terminal(path: String) -> Result<(), String> {
    let p = std::path::Path::new(path.trim());
    if !p.is_dir() {
        return Err("目录不存在".into());
    }
    // OPEN-2：Windows 在该目录开 cmd 窗口；mac 行为不变（Terminal.app）
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args([
                "/C",
                "start",
                "",
                "cmd",
                "/K",
                &format!("/d \"{}\"", p.to_string_lossy()),
            ])
            .output()
            .map_err(|e| format!("打开失败: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("/usr/bin/open")
            .args(["-a", "Terminal", &p.to_string_lossy()])
            .output()
            .map_err(|e| format!("打开失败: {e}"))?;
        Ok(())
    }
}

/// composer.json → Laravel（纯函数）
pub fn parse_framework_from_composer(json_str: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json_str).ok()?;
    let req = v.get("require")?.as_object()?;
    req.contains_key("laravel/framework")
        .then(|| "Laravel".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("stackdeck_test_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn test_valid_project_name() {
        assert!(valid_project_name("my-app"));
        assert!(valid_project_name("blog_2026"));
        assert!(!valid_project_name(""));
        assert!(!valid_project_name("-lead"));
        assert!(!valid_project_name("a b"));
        assert!(!valid_project_name(&"x".repeat(65)));
    }

    #[test]
    fn test_create_plan() {
        let (bins, args) = create_plan("laravel", "shop").unwrap();
        assert_eq!(bins, vec!["composer"]);
        assert_eq!(args[2], "laravel/laravel");
        assert_eq!(args[3], "shop");
        let (bins2, args2) = create_plan("wp", "blog").unwrap();
        assert_eq!(bins2, vec!["wp"]);
        assert_eq!(args2[2], "--path=blog");
        let (bins3, args3) = create_plan("thinkphp", "tp").unwrap();
        assert_eq!(bins3, vec!["composer"]);
        assert_eq!(args3[2], "topthink/think");
        let (bins4, args4) = create_plan("codeigniter", "ci").unwrap();
        assert_eq!(bins4, vec!["composer"]);
        assert_eq!(args4[2], "codeigniter4/appstarter");
        assert!(create_plan("nope", "x").is_err());
    }

    #[test]
    fn test_detect_project_types() {
        let base = tmpdir("detect");
        // node dev
        let p = base.join("web");
        fs::create_dir_all(&p).unwrap();
        fs::write(
            p.join("package.json"),
            r#"{"name":"web","scripts":{"dev":"vite","build":"vite build"}}"#,
        )
        .unwrap();
        assert_eq!(
            detect_project(&p),
            Some(("node".into(), "npm run dev".into(), None))
        );
        // node start only
        let p = base.join("svc");
        fs::create_dir_all(&p).unwrap();
        fs::write(
            p.join("package.json"),
            r#"{"scripts":{"start":"node x.js"}}"#,
        )
        .unwrap();
        assert_eq!(
            detect_project(&p),
            Some(("node".into(), "npm start".into(), None))
        );
        // laravel
        let p = base.join("api");
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("artisan"), "").unwrap();
        assert_eq!(
            detect_project(&p),
            Some(("php".into(), "php artisan serve".into(), None))
        );
        // rust
        let p = base.join("tool");
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("Cargo.toml"), "[package]\nname=\"t\"\n").unwrap();
        assert_eq!(
            detect_project(&p),
            Some(("rust".into(), "cargo run".into(), None))
        );
        // go
        let p = base.join("g");
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("go.mod"), "module x\n").unwrap();
        assert_eq!(
            detect_project(&p),
            Some(("go".into(), "go run .".into(), None))
        );
        // docker
        let p = base.join("stack");
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("docker-compose.yml"), "services: {}\n").unwrap();
        assert_eq!(
            detect_project(&p),
            Some(("docker".into(), "docker compose up".into(), None))
        );
        // plain git repo
        let p = base.join("docs");
        fs::create_dir_all(p.join(".git")).unwrap();
        assert_eq!(
            detect_project(&p),
            Some(("git".into(), String::new(), None))
        );
        // empty dir
        let p = base.join("nothing");
        fs::create_dir_all(&p).unwrap();
        assert_eq!(detect_project(&p), None);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_scan_dirs_two_levels() {
        let base = tmpdir("scan");
        let group = base.join("work");
        fs::create_dir_all(group.join("app-a")).unwrap();
        fs::write(group.join("app-a").join("go.mod"), "module a\n").unwrap();
        fs::create_dir_all(base.join("top")).unwrap();
        fs::write(
            base.join("top").join("package.json"),
            r#"{"scripts":{"dev":"vite"}}"#,
        )
        .unwrap();
        // 跳过隐藏目录
        fs::create_dir_all(base.join(".hidden")).unwrap();
        fs::write(base.join(".hidden").join("go.mod"), "module h\n").unwrap();

        let found = scan_dirs(&base);
        let names: Vec<&str> = found.iter().map(|f| f.0.as_str()).collect();
        assert!(names.contains(&"app-a"), "两层深度应能发现 {names:?}");
        assert!(names.contains(&"top"));
        assert!(!names.contains(&".hidden"));
        assert_eq!(found.iter().find(|f| f.0 == "app-a").unwrap().2, "go");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_md5ish_stable() {
        assert_eq!(md5ish("abc"), md5ish("abc"));
        assert_ne!(md5ish("abc"), md5ish("abd"));
    }

    /// PID 复用防护：running.json 里的 lstart 与现进程不一致时，stop 不得误杀
    #[test]
    #[cfg(unix)]
    fn test_stop_does_not_kill_reused_pid() {
        let base = tmpdir("reused");
        let data = base.join("data");
        fs::create_dir_all(&data).unwrap();
        let proj_dir = base.join("proj");
        fs::create_dir_all(&proj_dir).unwrap();
        fs::write(
            data.join("projects.json"),
            format!(
                r#"[{{"id":"p1","name":"p","path":"{}","type":"node","command":"sleep 30 & wait","autoDetected":false}}]"#,
                proj_dir.to_string_lossy()
            ),
        )
        .unwrap();
        let state = new_with_path(data.join("projects.json"));
        start_project_inner(&state, &data, "p1").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));

        // 篡改 running.json 的 startLstart，模拟 PID 被复用后记录失配
        let mut running = load_running(&data.join("projects.json"));
        let info = running.get("p1").unwrap().clone();
        assert!(
            pid_owned(info.pid, &info.start_lstart),
            "正常记录应归属一致"
        );
        running.get_mut("p1").unwrap().start_lstart = "Mon Jan  1 00:00:00 2001".into();
        save_running(&data.join("projects.json"), &running);

        stop_inner(&state, "p1").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        // lstart 失配 → 不得误杀：进程组应仍存活
        assert!(
            pid_alive(info.pid),
            "lstart 失配时不得误杀现进程（PID 复用防护）"
        );

        // 清理：用正确的 lstart 杀掉（验证正常路径仍工作）
        kill_owned_group(&info);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!pid_alive(info.pid), "正确 lstart 的 kill 应终止进程");
        let _ = fs::remove_dir_all(&base);
    }

    /// 关键安全路径：应用退出时 kill_all 必须终止全部项目进程（防孤儿 dev server）
    #[test]
    #[cfg(unix)]
    fn test_kill_all_terminates_everything() {
        let base = tmpdir("killall");
        let data = base.join("data");
        fs::create_dir_all(&data).unwrap();
        let proj_dir = base.join("proj");
        fs::create_dir_all(&proj_dir).unwrap();
        // 两个项目，各自 sleep（sh -c 内含子进程，验证整树终止）
        let mut projects_json = String::from("[");
        for id in ["pa", "pb"] {
            projects_json.push_str(&format!(
                r#"{{"id":"{id}","name":"{id}","path":"{}","type":"node","command":"sleep 30 & wait","autoDetected":false}},"#,
                proj_dir.to_string_lossy()
            ));
        }
        projects_json.pop(); // 去尾逗号
        projects_json.push(']');
        fs::write(data.join("projects.json"), projects_json).unwrap();

        let state = new_with_path(data.join("projects.json"));
        start_project_inner(&state, &data, "pa").unwrap();
        start_project_inner(&state, &data, "pb").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));

        let running = load_running(&data.join("projects.json"));
        assert_eq!(running.len(), 2, "两个项目应都在运行");
        for (id, info) in &running {
            assert!(pid_alive(info.pid), "{id} 的进程应存活");
        }

        kill_all(&state);
        std::thread::sleep(std::time::Duration::from_millis(600));

        for (id, info) in &running {
            assert!(!pid_alive(info.pid), "{id} 的进程在 kill_all 后应已终止");
        }
        // running.json 已清空
        assert!(load_running(&data.join("projects.json")).is_empty());
        let _ = fs::remove_dir_all(&base);
    }

    /// 应用级环境变量覆盖注入：settings.json envOverrides → 启动进程环境
    #[test]
    #[cfg(unix)]
    fn test_start_project_injects_env_overrides() {
        let base = tmpdir("envinj");
        let data = base.join("data");
        fs::create_dir_all(&data).unwrap();
        fs::write(
            data.join("settings.json"),
            r#"{"envOverrides":{"STACKDECK_TEST_VAR":"hello42"}}"#,
        )
        .unwrap();
        let proj_dir = base.join("proj");
        fs::create_dir_all(&proj_dir).unwrap();
        let proj_json = format!(
            r#"[{{"id":"p1","name":"p","path":"{}","type":"node","command":"echo VAR=$STACKDECK_TEST_VAR","autoDetected":false}}]"#,
            proj_dir.to_string_lossy()
        );
        fs::write(data.join("projects.json"), proj_json).unwrap();

        let state = new_with_path(data.join("projects.json"));
        start_project_inner(&state, &data, "p1").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(800));
        let log = fs::read_to_string(data.join("logs").join("p1.log")).unwrap();
        assert!(log.contains("VAR=hello42"), "日志应包含注入的变量值: {log}");
        stop_inner(&state, "p1").unwrap();
        let _ = fs::remove_dir_all(&base);
    }

    /// 核心保证：process_group(0) 启动的 sh 及其子进程在整组 TERM 后全部退出
    /// （process_group/pgrep//bin/sh 均为 unix 专有 API，Windows 不编译此测试）
    #[test]
    #[cfg(unix)]
    fn test_process_group_kill_kills_tree() {
        use std::process::Stdio;
        let mut child = Command::new("/bin/sh")
            .args(["-c", "sleep 5 & wait"])
            .process_group(0)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        std::thread::sleep(std::time::Duration::from_millis(400));
        // 组内应有 ≥2 个成员（组长 sh + sleep 子进程）
        let out = Command::new("/usr/bin/pgrep")
            .args(["-g", &pid.to_string()])
            .output()
            .unwrap();
        let members = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "进程组应存在");
        assert!(
            members.lines().count() >= 2,
            "组长 + sleep 子进程，实际成员: {members}"
        );
        // 整组 TERM（stop_inner 的同款调用）
        let _ = Command::new("/bin/kill")
            .args(["-TERM", &format!("-{pid}")])
            .output();
        std::thread::sleep(std::time::Duration::from_millis(600));
        let out = Command::new("/usr/bin/pgrep")
            .args(["-g", &pid.to_string()])
            .output()
            .unwrap();
        assert!(!out.status.success(), "整组应已终止，残留: {members}");
        let _ = child.wait();
    }
}

/// git 状态（M67）：分支 + 未提交变更数
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GitStatusInfo {
    pub branch: String,
    pub dirty: u32,
    pub is_repo: bool,
}

/// 单目录 git 状态（纯函数：非 git 目录 is_repo=false；unborn HEAD 也算 repo，branch 走 symbolic-ref 兜底）
pub fn git_status_info(path: &Path) -> GitStatusInfo {
    let p = path.to_string_lossy().to_string();
    let run = |args: &[&str]| {
        std::process::Command::new("git")
            .args(["-C", &p])
            .args(args)
            .output()
    };
    let is_repo = run(&["rev-parse", "--is-inside-work-tree"])
        .ok()
        .filter(|o| o.status.success())
        .is_some();
    if !is_repo {
        return GitStatusInfo {
            branch: String::new(),
            dirty: 0,
            is_repo: false,
        };
    }
    let branch = run(&["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|b| !b.is_empty() && b != "HEAD")
        .or_else(|| {
            run(&["symbolic-ref", "--short", "HEAD"])
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        })
        .unwrap_or_default();
    let dirty = run(&["status", "--porcelain"])
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|l| !l.trim().is_empty())
                .count() as u32
        })
        .unwrap_or(0);
    GitStatusInfo {
        branch,
        dirty,
        is_repo: true,
    }
}

/// 批量 git 状态（M67）：与传入 paths 顺序一一对应
#[tauri::command(async)]
pub fn projects_git_status(paths: Vec<String>) -> Vec<GitStatusInfo> {
    paths
        .iter()
        .map(|p| git_status_info(Path::new(p)))
        .collect()
}

#[cfg(test)]
mod git_tests {
    use super::*;

    #[test]
    fn test_git_status_non_repo() {
        let dir = std::env::temp_dir().join(format!("sd_git_non_repo_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let info = git_status_info(&dir);
        assert!(!info.is_repo);
        assert!(info.branch.is_empty());
        assert_eq!(info.dirty, 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_git_status_repo_dirty() {
        let dir = std::env::temp_dir().join(format!("sd_git_repo_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let init = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(&dir)
                .output()
                .unwrap()
        };
        init(&["init", "-b", "main"]);
        std::fs::write(dir.join("a.txt"), "x").unwrap();
        let info = git_status_info(&dir);
        assert!(info.is_repo);
        assert_eq!(info.dirty, 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_projects_git_status_batch() {
        let dir = std::env::temp_dir().join(format!("sd_git_batch_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let infos = projects_git_status(vec![
            dir.to_string_lossy().to_string(),
            "/definitely/not/exist".into(),
        ]);
        assert_eq!(infos.len(), 2);
        assert!(!infos[0].is_repo);
        assert!(!infos[1].is_repo);
        std::fs::remove_dir_all(&dir).ok();
    }
}
