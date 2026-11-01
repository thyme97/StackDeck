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
    for dir in SEARCH_DIRS {
        // Windows 先试 name.exe，再试裸名（如 .cmd/.bat 由 PATH 兜底覆盖）
        let p = PathBuf::from(dir).join(exe_name(name));
        if p.is_file() {
            found = Some(p);
            break;
        }
        let p = PathBuf::from(dir).join(name);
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
    BREW
        .get_or_init(|| {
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
pub fn run_capture(program: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new(program).args(args).output()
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
mod tests {
    use super::*;

    #[test]
    fn test_expand_home() {
        let h = dirs::home_dir().unwrap().to_string_lossy().into_owned();
        assert_eq!(expand_home("~/foo/bar"), format!("{h}/foo/bar"));
        assert_eq!(expand_home("/etc/hosts"), "/etc/hosts");
    }

    #[test]
    fn test_shell_quote() {
        assert_eq!(shell_quote("abc"), "'abc'");
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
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

    #[test]
    fn test_find_binary_common() {
        // find_binary 缓存路径：常见工具命中、不存在返回 None
        assert!(find_binary("sh", false).is_some());
        assert!(find_binary("definitely-not-exist-xyz", false).is_none());
    }
}
