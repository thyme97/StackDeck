//! 通用工具：二进制查找、命令执行、brew 探测。
//! GUI 应用启动时不继承 shell 的 PATH，因此所有外部命令都按绝对路径解析。

use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

/// 常见的二进制搜索目录（Apple Silicon 与 Intel 的 brew 前缀都覆盖）
#[cfg(target_os = "macos")]
const SEARCH_DIRS: &[&str] = &[
    "/opt/homebrew/bin",
    "/opt/homebrew/sbin",
    "/usr/local/bin",
    "/usr/local/sbin",
    "/usr/bin",
    "/bin",
    "/usr/sbin",
    "/sbin",
    "/opt/homebrew/opt/node/bin",
    "/opt/homebrew/opt/openjdk/bin",
    "/opt/homebrew/opt/python/bin",
];

/// Windows 搜索目录（W2a 首批：choco/scoop/npm 常见落点；按 WIN-PORTING.md W2 扩充）
#[cfg(windows)]
const SEARCH_DIRS: &[&str] = &[
    "C:\\Windows\\System32",
    "C:\\Program Files",
    "C:\\Program Files\\nodejs",
    "C:\\ProgramData\\chocolatey\\bin",
    "C:\\ProgramData\\chocolatey\\lib",
];

/// 当前平台是否为 Windows（前端/后端共享判断入口，避免散落 cfg!）
pub fn is_windows() -> bool {
    cfg!(windows)
}

/// 平台可执行文件后缀（Windows 为 ".exe"，其余为空）
pub fn exe_suffix() -> &'static str {
    if cfg!(windows) {
        ".exe"
    } else {
        ""
    }
}

/// 平台可执行文件名（name + 平台后缀）
pub fn exe_name(name: &str) -> String {
    format!("{name}{}", exe_suffix())
}

/// 经用户登录+交互 shell 解析命令路径（FB2：nvm 等在 ~/.zshrc 初始化，
/// GUI/launchd 进程 PATH 不含 → $SHELL -lic 加载 rc 后 command -v）
pub fn shell_which(cmd: &str) -> Option<PathBuf> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let out = Command::new(&shell)
        .args(["-lic", &format!("command -v {cmd}")])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if p.is_empty() || !p.starts_with('/') {
        return None;
    }
    Some(PathBuf::from(p))
}

/// 一次会话内的 which 缓存
static BIN_CACHE: OnceLock<std::sync::Mutex<std::collections::HashMap<String, Option<PathBuf>>>> =
    OnceLock::new();

fn cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, Option<PathBuf>>> {
    BIN_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// 在已知目录里查找可执行文件（带缓存，force=true 可强制重扫）
pub fn find_binary(name: &str, force: bool) -> Option<PathBuf> {
    let mut map = cache().lock().unwrap();
    if !force {
        if let Some(hit) = map.get(name) {
            return hit.clone();
        }
    }
    let mut found = None;
    // WIN-VER1 + r17-35：Windows 目录表追加动态源（scoop shims 双路径 + winget Links + 注册表用户 PATH）
    // SEARCH_DIRS 为静态表无法含环境变量路径；注册表直读解决「scoop/PATH 刚装完、本进程 env 未刷新」staleness
    #[cfg(windows)]
    let win_extra: Vec<PathBuf> = {
        let mut v = Vec::new();
        if let Some(s) = std::env::var("SCOOP")
            .ok()
            .or_else(|| registry_user_env("SCOOP"))
        {
            v.push(PathBuf::from(s).join("shims"));
        }
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            v.push(PathBuf::from(&home).join("scoop").join("shims"));
        }
        if let Ok(la) = std::env::var("LOCALAPPDATA") {
            v.push(
                PathBuf::from(la)
                    .join("Microsoft")
                    .join("WinGet")
                    .join("Links"),
            );
            // FB：官方 exe 便携落点（minio 官方下载解压常见位置；已装恒判「未安装」的补源）
            v.push(PathBuf::from(&la).join("MinIO"));
            v.push(PathBuf::from(&la).join("Programs").join("MinIO"));
        }
        // FB：官方 MSI/winget 落点与手动放置常见根目录
        v.push(PathBuf::from(r"C:\Program Files\MinIO"));
        v.push(PathBuf::from(r"C:\minio"));
        // 注册表用户 PATH 直读（进程 PATH 未刷新时兜底——scoop 安装器写入 shims 后同进程读不到）
        if let Some(path_val) = registry_user_env("Path") {
            for seg in path_val.split(';') {
                let seg = seg.trim();
                if !seg.is_empty() {
                    v.push(PathBuf::from(seg));
                }
            }
        }
        v
    };
    #[cfg(not(windows))]
    let win_extra: Vec<PathBuf> = Vec::new();
    let static_dirs = SEARCH_DIRS.iter().map(PathBuf::from);
    let all_dirs = static_dirs.chain(win_extra.iter().cloned());
    for dir in all_dirs {
        // Windows 先试 name.exe，再试裸名（如 .cmd/.bat 由 PATH 兜底覆盖）
        let p = dir.join(exe_name(name));
        if p.is_file() {
            found = Some(p);
            break;
        }
        let p = dir.join(name);
        if p.is_file() {
            found = Some(p);
            break;
        }
    }
    if found.is_none() && is_windows() {
        // Windows 兜底：遍历 PATH（W2a，替代 macOS 的登录 shell 方案）
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                let p = dir.join(exe_name(name));
                if p.is_file() {
                    found = Some(p);
                    break;
                }
            }
        }
    }
    if found.is_none() {
        // 兜底：用登录 shell 的 PATH 找一次（较慢，只在缓存未命中时发生）
        if let Ok(out) = Command::new("/bin/sh")
            .args(["-lc", &format!("command -v -- {}", shell_quote(name))])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                let p = PathBuf::from(&s);
                if p.is_file() {
                    found = Some(p);
                }
            }
        }
    }
    map.insert(name.to_string(), found.clone());
    found
}

/// 定位 brew：优先 arm64 /usr/local，找不到返回 None
pub fn brew_path() -> Option<PathBuf> {
    static BREW: OnceLock<Option<PathBuf>> = OnceLock::new();
    BREW.get_or_init(|| {
        ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
    })
    .clone()
}

pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// 执行外部命令并捕获 stdout+stderr
/// UPD-2：从 GitHub releases/latest JSON 提取 tag_name（无签名依赖的版本检查）
pub fn parse_tag_name(json_text: &str) -> Option<String> {
    // 轻量提取：找 "tag_name":"vX.Y.Z"（子串匹配，不引 serde_json）
    let key = "\"tag_name\":";
    let pos = json_text.find(key)? + key.len();
    let rest = json_text[pos..].trim_start();
    let q = rest.strip_prefix('"')?;
    let end = q.find('"')?;
    let tag = &q[..end];
    if tag.is_empty() {
        None
    } else {
        Some(tag.to_string())
    }
}

/// WIN-CURL：curl 可执行路径（Win10+ 系统自带 curl.exe，参数与 GNU curl 兼容）
pub fn curl_bin() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "curl.exe"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "/usr/bin/curl"
    }
}

/// WIN-UAC：以管理员运行一段 PowerShell 脚本（临时 ps1 → Start-Process -Verb RunAs -PassThru；退出码透传，1=UAC 取消）
#[cfg_attr(not(target_os = "windows"), allow(dead_code))] // 调用点在 cfg(windows) 分支（同型第 7 次）
pub fn win_run_elevated_ps1(script: &str) -> std::io::Result<std::process::Output> {
    let ps1 = std::env::temp_dir().join(format!("stackdeck_elevate_{}.ps1", std::process::id()));
    std::fs::write(&ps1, script)?;
    let runner = format!(
        "$p = Start-Process powershell -Verb RunAs -Wait -PassThru -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','{}'; exit $p.ExitCode",
        ps1.to_string_lossy()
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &runner])
        .output();
    let _ = std::fs::remove_file(&ps1);
    out
}

/// r17-40：ShellExecuteW 统一打开（URL/文件/目录）——cmd `start` 的引号/窗口标题/协议关联
/// 坑根除（用户实测 minio 管理端打开报「找不到文件」弹窗）。返回值 >32 即成功（Shell 约定）
#[cfg(target_os = "windows")]
fn shell_execute_open(target: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    let to_wide = |s: &str| -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> isize;
    }
    let op = to_wide("open");
    let file = to_wide(target);
    let code = unsafe {
        ShellExecuteW(
            0,
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            5, // SW_SHOW
        )
    };
    if code > 32 {
        Ok(())
    } else {
        Err(format!("系统打开失败（ShellExecute code={code}）"))
    }
}

/// WIN-OPEN：用系统默认方式打开文件/目录/URL（mac=open / win=ShellExecuteW / linux=xdg-open）
#[cfg_attr(not(target_os = "windows"), allow(dead_code))] // 调用点全在 cfg(windows) 分支（open 系同型第 6 次）
pub fn open_with_system(target: &str) -> std::io::Result<std::process::Output> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::ExitStatusExt;
        shell_execute_open(target).map_err(std::io::Error::other)?;
        Ok(std::process::Output {
            status: std::process::ExitStatus::from_raw(0),
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        #[cfg(target_os = "macos")]
        let prog = "/usr/bin/open";
        #[cfg(not(target_os = "macos"))]
        let prog = "xdg-open";
        std::process::Command::new(prog).arg(target).output()
    }
}

/// WIN-MANAGED：argv 行解析（纯函数，可断言）——空白切分 + 双引号包裹保留空格，"" 内嵌引号转义
/// `--conf "C:\My Dir\x.conf" --port 6379` → ["--conf", "C:\My Dir\x.conf", "--port", "6379"]
/// r17-64（mac 修复）：Windows 专有 helper
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_arg_tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                // 双引号成对转义（"" → 字面 "）
                if in_quote && chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quote = !in_quote;
                }
            }
            ' ' | '\t' if !in_quote => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// WIN-ScoopSetup：注册表用户级环境变量直读（HKCU\Environment /v <name> → 值）
/// 解决「变量刚写入注册表、当前进程 env 未刷新」staleness——scoop/PATH 装完即查场景
#[cfg(windows)]
pub fn registry_user_env(name: &str) -> Option<String> {
    let out = Command::new("reg")
        .args(["query", "HKCU\\Environment", "/v", name])
        .output()
        .ok()?;
    let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
    for line in text.lines() {
        let l = line.trim_start();
        if l.to_ascii_uppercase()
            .starts_with(&name.to_ascii_uppercase())
        {
            // 格式：Name    REG_SZ|REG_EXPAND_SZ    <value>
            let seg = l
                .split("REG_SZ")
                .nth(1)
                .or_else(|| l.split("REG_EXPAND_SZ").nth(1))?;
            return Some(seg.trim().to_string());
        }
    }
    None
}

/// r17-64（mac 修复）：mac 桩无调用点
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg(not(windows))]
pub fn registry_user_env(_name: &str) -> Option<String> {
    None
}

pub fn run_capture(program: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new(program).args(args).output()
}

/// WIN-PERF2：带超时的外部命令捕获——超时 kill 子进程返回 None。
/// 背景：低配机/AV 实时扫描下 PowerShell/WMI 冷启动可达数十秒甚至挂死；
/// 无超时的 output() 会把 tauri async 线程池耗尽（5s 轮询持续堆叠挂死调用），
/// 症状即「所有列表/指标加载不出来」。stdout/stderr 由独立线程收容防管道满死锁。
/// （mac 侧仅测试消费——调用点全在 cfg(windows)）
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn run_capture_timeout(
    program: &str,
    args: &[&str],
    timeout: std::time::Duration,
) -> Option<std::process::Output> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    // 管道收容线程：子进程写满管道也不会卡住自身
    let mut stdout_pipe = child.stdout.take()?;
    let mut stderr_pipe = child.stderr.take()?;
    let so = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut v);
        v
    });
    let se = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut v);
        v
    });
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    break None;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(_) => break None,
        }
    };
    let Some(status) = status else {
        let _ = child.kill();
        let _ = child.wait();
        // 收容线程自然读到 EOF（kill 后管道关闭）
        let _ = so.join();
        let _ = se.join();
        return None;
    };
    Some(std::process::Output {
        status,
        stdout: so.join().unwrap_or_default(),
        stderr: se.join().unwrap_or_default(),
    })
}

/// 展开路径中的 `~`
pub fn expand_home(path: &str) -> String {
    if path == "~" {
        if let Some(h) = dirs::home_dir() {
            return h.to_string_lossy().into_owned();
        }
    }
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(h) = dirs::home_dir() {
            return h.join(rest).to_string_lossy().into_owned();
        }
    }
    path.to_string()
}

#[cfg(test)]
mod upd_tests {
    use super::*;

    #[test]
    fn test_parse_tag_name() {
        let s =
            "{\"url\":\"https://api.github.com/x\",\"tag_name\":\"v0.37.0\",\"name\":\"0.37.0\"}";
        assert_eq!(parse_tag_name(s).as_deref(), Some("v0.37.0"));
        assert_eq!(parse_tag_name("{\"nope\":1}"), None);
        assert_eq!(parse_tag_name("{\"tag_name\":\"\"}"), None);
    }

    /// r17-40 人工验证位：ShellExecuteW 真实打开默认浏览器（会弹窗，cargo test 默认跳过；
    /// 显式运行：cargo test shell_execute_open_manual -- --ignored）
    #[test]
    #[ignore]
    #[cfg(target_os = "windows")]
    fn shell_execute_open_manual() {
        shell_execute_open("http://127.0.0.1:9001").unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WIN-MANAGED：argv 行解析——空白切分 / 双引号保留空格 / 内嵌 "" 转义 / 尾 token
    #[test]
    fn test_parse_arg_tokens() {
        assert_eq!(
            parse_arg_tokens("--conf \"C:\\My Dir\\x.conf\" --port 6379"),
            vec!["--conf", "C:\\My Dir\\x.conf", "--port", "6379"]
        );
        assert_eq!(parse_arg_tokens("  a   b  "), vec!["a", "b"]);
        assert_eq!(parse_arg_tokens("\"quoted arg\""), vec!["quoted arg"]);
        // cmd 风格 "" 转义：引号进出后 hi 为独立裸 token（与 Windows CommandLineToArgvW 语义对齐）
        assert_eq!(
            parse_arg_tokens("say \"\"hi\"\" now"),
            vec!["say", "hi", "now"]
        );
        assert!(parse_arg_tokens("").is_empty());
        // 引号未闭合：余下全部并入当前 token（宽容语义）
        assert_eq!(parse_arg_tokens("a \"b c"), vec!["a", "b c"]);
    }

    #[test]
    fn test_expand_home() {
        let h = dirs::home_dir().unwrap().to_string_lossy().into_owned();
        let expanded = expand_home("~/foo/bar");
        if cfg!(windows) {
            // Windows PathBuf::join 把 `~` 段归一化为反斜杠：双方统一正斜杠后比较
            assert_eq!(
                expanded.replace('\\', "/"),
                format!("{}/foo/bar", h.replace('\\', "/")),
                "{expanded}"
            );
        } else {
            assert_eq!(expanded, format!("{h}/foo/bar"));
        }
        assert_eq!(expand_home("/etc/hosts"), "/etc/hosts");
    }

    #[test]
    fn test_shell_quote() {
        assert_eq!(shell_quote("abc"), "'abc'");
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }

    #[test]
    #[cfg(unix)]
    fn test_shell_which_ls() {
        let p = shell_which("ls").expect("shell -lic 应能解析 ls");
        assert!(p.exists(), "{p:?}");
        assert!(shell_which("stackdeck-no-such-cmd-xyz").is_none());
    }

    #[test]
    fn test_find_binary_absolute() {
        // /bin/ls 任何 macOS 上都存在
        assert!(find_binary("ls", false).is_some());
        assert!(find_binary("definitely-not-a-bin-xyz", false).is_none());
    }

    #[test]
    fn test_platform_helpers() {
        // 各平台自洽：macOS 下后缀空、分隔 ':'、is_windows=false
        assert_eq!(exe_suffix() == ".exe", is_windows());
        assert_eq!(exe_name("mongosh"), format!("mongosh{}", exe_suffix()));
    }

    /// 铁律第 2 条的机械守护（r17-76）：裸 `.output()` 基线棘轮——
    /// 各文件计数不得超过基线；新增违规即红，提示改走 run_capture_timeout
    /// （或带理由下调/上调基线：例外仅限 UAC 等用户交互、按设计长任务两类）。
    #[test]
    fn test_spawn_discipline_baseline() {
        let baseline: &[(&str, usize)] = &[
            ("brew_maintain.rs", 2),
            ("certs.rs", 2),
            ("db.rs", 3),
            ("db_backup.rs", 2),
            ("db_browser.rs", 1),
            ("db_reset.rs", 2),
            ("devcache.rs", 3),
            ("diagnostics.rs", 4),
            ("disk_scan.rs", 1),
            ("dnsmasq.rs", 4),
            ("envs.rs", 15),
            ("files.rs", 5),
            ("hosts.rs", 3),
            ("httpshare.rs", 3),
            ("netproxy.rs", 5),
            ("netutil.rs", 6),
            ("notify.rs", 1),
            ("php_ext.rs", 1),
            ("ports.rs", 3),
            ("probe.rs", 1),
            ("projects.rs", 11),
            ("redis_browser.rs", 5),
            ("services.rs", 18),
            ("settings.rs", 2),
            ("sites.rs", 2),
            ("sqlite_tool.rs", 6),
            ("sysinfo.rs", 9),
            ("util.rs", 11), // 含本测试自引用字面量（matches 扫描串×2 + 报错模板×2）
        ];
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut failures: Vec<String> = vec![];
        for (file, allowed) in baseline {
            let text = std::fs::read_to_string(src.join(file)).unwrap_or_default();
            let actual = text.matches(".output()").count();
            if actual > *allowed {
                failures.push(format!(
                    "{file}: 裸 .output() {actual} 处 > 基线 {allowed}——请改走 run_capture_timeout（例外：UAC 交互/按设计长任务，需注释说明并上调基线）"
                ));
            }
        }
        // r17-77：基线外文件必须为 0——新建 .rs 文件不在表中时不得携带裸 spawn（防绕过）
        for f in std::fs::read_dir(&src).unwrap().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".rs") || baseline.iter().any(|(b, _)| *b == name) {
                continue;
            }
            let n = std::fs::read_to_string(f.path())
                .unwrap_or_default()
                .matches(".output()")
                .count();
            if n > 0 {
                failures.push(format!(
                    "{name}: 基线外文件携带裸 .output() {n} 处——改走 run_capture_timeout，或连理由加入基线表"
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "spawn 纪律基线被突破：\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn test_run_capture_timeout() {
        // 正常完成：返回输出（跨平台：win=cmd echo，mac=/bin/echo）
        let (prog, args): (&str, &[&str]) = if is_windows() {
            ("cmd", &["/C", "echo", "hello"])
        } else {
            ("/bin/echo", &["hello"])
        };
        let out = run_capture_timeout(prog, args, std::time::Duration::from_secs(5));
        assert!(out.is_some());
        assert_eq!(
            String::from_utf8_lossy(&out.unwrap().stdout).trim(),
            "hello"
        );
        // 超时：阻塞 5s / 限时 800ms → kill 返回 None（验证不挂死且明显快于阻塞）
        // （win 用 ping -n 5 ≈4s 阻塞；mac 用 /bin/sleep 5）
        let (prog2, args2): (&str, &[&str]) = if is_windows() {
            ("ping", &["-n", "5", "127.0.0.1"])
        } else {
            ("/bin/sleep", &["5"])
        };
        let t0 = std::time::Instant::now();
        let out = run_capture_timeout(prog2, args2, std::time::Duration::from_millis(800));
        assert!(out.is_none());
        assert!(
            t0.elapsed() < std::time::Duration::from_secs(3),
            "应在限时附近返回而非等满阻塞"
        );
        // 不存在的程序：None 不 panic
        assert!(
            run_capture_timeout("sd-no-such-bin-xyz", &[], std::time::Duration::from_secs(1))
                .is_none()
        );
    }

    #[test]
    fn test_find_binary_common() {
        // find_binary 缓存路径：常见工具命中、不存在返回 None
        assert!(find_binary("sh", false).is_some());
        assert!(find_binary("definitely-not-exist-xyz", false).is_none());
    }
}

/// 平台差异收拢（W2 观测层起步）：hosts 路径/提权脚本、lsof 探测。
/// 原则：路径与命令的「平台决策」只在这里做 cfg 分支，调用点保持平台无关。
pub mod platform {
    /// hosts 文件路径（Windows: System32 drivers/etc，W2c 实测后如有偏差再调）
    /// r2 报告根治：所有平台统一返回 PathBuf（此前 mac=PathBuf 视角/win=&str 撞 E0599）
    pub fn hosts_path() -> std::path::PathBuf {
        if cfg!(windows) {
            std::path::PathBuf::from("C:\\Windows\\System32\\drivers\\etc\\hosts")
        } else {
            std::path::PathBuf::from("/etc/hosts")
        }
    }

    /// hosts 写入前备份路径（与 hosts_path 同目录；统一 PathBuf）
    pub fn hosts_backup_path() -> std::path::PathBuf {
        if cfg!(windows) {
            std::path::PathBuf::from("C:\\Windows\\System32\\drivers\\etc\\hosts.stackdeck.bak")
        } else {
            std::path::PathBuf::from("/etc/hosts.stackdeck.bak")
        }
    }

    /// 提权覆盖 hosts 的 shell 片段（osascript do shell script 模板，{} 为临时文件占位）。
    /// Windows 首版：Start-Process -Verb RunAs 覆盖（W2c 实现，先返回占位模板避免误用）。
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    pub fn hosts_install_script(tmp_quoted: &str) -> String {
        if cfg!(windows) {
            format!(
                "powershell -Command \"Copy-Item -Path '{tmp_quoted}' -Destination '{}' -Force\"",
                hosts_path().display()
            )
        } else {
            format!(
                "do shell script \"cp {backup} {target} 2>/dev/null; install -m 0644 {tmp} {target}\" with administrator privileges",
                backup = hosts_backup_path().display(),
                target = hosts_path().display(),
                tmp = tmp_quoted
            )
        }
    }

    /// 恢复 hosts 备份的提权脚本
    pub fn hosts_restore_script() -> String {
        format!(
            "do shell script \"install -m 0644 {backup} {target}\" with administrator privileges",
            backup = hosts_backup_path().display(),
            target = hosts_path().display()
        )
    }

    /// osascript 可执行文件路径（Windows 无）
    pub fn osascript_path() -> Option<&'static str> {
        if cfg!(windows) {
            None
        } else {
            Some("/usr/bin/osascript")
        }
    }

    /// lsof 可执行文件路径（macOS 固定 /usr/sbin，缺失回退 PATH；Windows 无）
    pub fn lsof_path() -> Option<std::path::PathBuf> {
        if cfg!(windows) {
            return None;
        }
        let p = std::path::PathBuf::from("/usr/sbin/lsof");
        if p.is_file() {
            Some(p)
        } else {
            super::find_binary("lsof", false)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn test_hosts_paths_nonempty() {
            assert!(hosts_path().display().to_string().contains("hosts"));
            assert!(hosts_backup_path().display().to_string().ends_with(".bak"));
            let script = hosts_install_script("'/tmp/x tmp'");
            assert!(script.contains(hosts_path().display().to_string().as_str()));
            assert!(hosts_restore_script().contains(hosts_path().display().to_string().as_str()));
            if cfg!(target_os = "macos") {
                assert_eq!(hosts_path().display().to_string(), "/etc/hosts");
                assert_eq!(osascript_path(), Some("/usr/bin/osascript"));
                assert!(script.contains("administrator privileges"));
            }
        }

        #[test]
        fn test_lsof_path() {
            // macOS 必有 lsof；Windows 返回 None（分支由编译平台保证）
            let p = lsof_path();
            if cfg!(windows) {
                assert!(p.is_none());
            } else {
                assert!(p.is_some());
            }
        }
    }
}
