//! LaunchAgents 自启动清单（F10）：用户级 + 系统级 plist 解析 + launchctl 运行态匹配。
//! 只读排障视角：「谁开机自启」。plist 用轻量键提取（非完整 XML 解析）。

use crate::util::run_capture;

#[derive(Debug, Clone, serde::Serialize)]
pub struct LaunchAgentInfo {
    pub label: String,
    pub path: String,
    pub scope: String, // user | system
    pub program: String,
    pub run_at_load: bool,
    pub keep_alive: bool,
    pub running_pid: Option<u64>,
    pub last_exit: Option<i64>,
}

/// plist 轻量键提取（纯函数）：取 `<key>K</key>` 后首个 `<string>V</string>` / `<true/>` / `<false/>`
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn plist_get_string(text: &str, key: &str) -> Option<String> {
    let needle = format!("<key>{key}</key>");
    let pos = text.find(&needle)? + needle.len();
    let rest = &text[pos..];
    let open = "<string>";
    let start = rest.find(open)? + open.len();
    let end = rest[start..].find("</string>")? + start;
    Some(xml_unescape(&rest[start..end]))
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn plist_get_bool(text: &str, key: &str) -> bool {
    let needle = format!("<key>{key}</key>");
    let Some(pos) = text.find(&needle) else {
        return false;
    };
    let rest = &text[pos + needle.len()..];
    // true/真值：紧跟 <true/>；false：紧跟 <false/>；其余（dict 等复杂值）视为 true（KeepAlive dict 常见）
    let seg = rest.trim_start();
    if seg.starts_with("<false/>") {
        false
    } else if seg.starts_with("<true/>") {
        true
    } else {
        seg.starts_with('<') && !seg.starts_with("</") && !seg.starts_with("<string>")
    }
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Program 或 ProgramArguments 首元素（纯函数优先级：Program → ProgramArguments → 无）
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn plist_program(text: &str) -> String {
    plist_get_string(text, "Program")
        .or_else(|| {
            let needle = "<key>ProgramArguments</key>";
            let pos = text.find(needle)? + needle.len();
            let rest = &text[pos..];
            let arr = rest.find("<array>")? + "<array>".len();
            let seg = &rest[arr..];
            let start = seg.find("<string>")? + "<string>".len();
            let end = seg[start..].find("</string>")? + start;
            Some(xml_unescape(&seg[start..end]))
        })
        .unwrap_or_default()
}

/// launchctl list 输出 → (label → (pid, last_exit))（纯函数）
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_launchctl_list(text: &str) -> Vec<(String, Option<u64>, Option<i64>)> {
    text.lines()
        .skip(1) // header: PID	Status	Label
        .filter_map(|l| {
            let mut it = l.split('\t');
            let pid = it.next()?.trim();
            let exit = it.next()?.trim();
            let label = it.next()?.trim().to_string();
            if label.is_empty() {
                return None;
            }
            Some((label, pid.parse::<u64>().ok(), exit.parse::<i64>().ok()))
        })
        .collect()
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
fn scan_dir(
    dir: &str,
    scope: &str,
    ctl: &[(String, Option<u64>, Option<i64>)],
) -> Vec<LaunchAgentInfo> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut out: Vec<LaunchAgentInfo> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if !name.ends_with(".plist") {
                return None;
            }
            let text = std::fs::read_to_string(e.path()).ok()?;
            let label = plist_get_string(&text, "Label")
                .unwrap_or_else(|| name.trim_end_matches(".plist").to_string());
            let (running_pid, last_exit) = ctl
                .iter()
                .find(|(l, _, _)| *l == label)
                .map(|(_, p, x)| (*p, *x))
                .unwrap_or((None, None));
            Some(LaunchAgentInfo {
                label,
                path: e.path().to_string_lossy().into_owned(),
                scope: scope.to_string(),
                program: plist_program(&text),
                run_at_load: plist_get_bool(&text, "RunAtLoad"),
                keep_alive: plist_get_bool(&text, "KeepAlive"),
                running_pid,
                last_exit,
            })
        })
        .collect();
    out.sort_by(|a, b| a.label.cmp(&b.label));
    out
}

/// 全量清单（用户级 + 系统级；launchctl list 匹配当前用户会话运行态）
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn list_agents() -> Vec<LaunchAgentInfo> {
    let ctl = run_capture("/bin/launchctl", &["list"])
        .map(|o| parse_launchctl_list(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let mut out = scan_dir(&format!("{home}/Library/LaunchAgents"), "user", &ctl);
    out.extend(scan_dir("/Library/LaunchAgents", "system", &ctl));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_reg_run() {
        let sample = r#"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run

    OneDrive    REG_SZ    "C:\Users\me\OneDrive.exe" /background
    StackDeck   REG_EXPAND_SZ    C:\App\sd.exe --min
"#;
        let list = parse_reg_run(sample);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].0, "OneDrive");
        assert_eq!(list[0].1, r#""C:\Users\me\OneDrive.exe" /background"#);
        assert_eq!(list[1].0, "StackDeck");
        assert_eq!(list[1].1, "C:\\App\\sd.exe --min");
        assert!(parse_reg_run("no value lines").is_empty());
        assert!(parse_reg_run("").is_empty());
    }

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>com.example.worker</string>
    <key>ProgramArguments</key>
    <array>
        <string>/opt/homebrew/bin/node</string>
        <string>/Users/me/job.js</string>
    </array>
    <key>RunAtLoad</key><true/>
    <key>KeepAlive</key>
    <dict><key>SuccessfulExit</key><false/></dict>
</dict>
</plist>"#;

    #[test]
    fn test_plist_extract() {
        assert_eq!(
            plist_get_string(SAMPLE, "Label").as_deref(),
            Some("com.example.worker")
        );
        assert_eq!(plist_program(SAMPLE), "/opt/homebrew/bin/node");
        assert!(plist_get_bool(SAMPLE, "RunAtLoad"));
        assert!(plist_get_bool(SAMPLE, "KeepAlive")); // dict 复杂值视为 true
        assert!(!plist_get_bool("<key>RunAtLoad</key><false/>", "RunAtLoad"));
        assert_eq!(plist_get_string(SAMPLE, "Missing"), None);
        assert_eq!(plist_program("no program here"), "");
    }

    #[test]
    fn test_parse_launchctl_list() {
        let text = "PID\tStatus\tLabel\n1234\t0\tcom.example.worker\n-\t127\tcom.bad.exit\n-\t-\tcom.never.run\n";
        let list = parse_launchctl_list(text);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].0, "com.example.worker");
        assert_eq!(list[0].1, Some(1234));
        assert_eq!(list[1].2, Some(127)); // 非零退出码
        assert_eq!(list[2].1, None);
    }
}

/// WIN-W4b：解析 `reg query` Run 键输出（值行：名称 + REG_* 类型 + 数据）→ (名称, 命令) 列表
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_reg_run(text: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    for line in text.lines() {
        let Some(tpos) = line.find("REG_") else {
            continue;
        };
        let name = line[..tpos].trim().to_string();
        if name.is_empty() {
            continue; // 键路径头行 / (默认) 空名行
        }
        let rest = &line[tpos..];
        let after = rest
            .find(char::is_whitespace)
            .map(|i| rest[i..].trim())
            .unwrap_or("");
        out.push((name, after.to_string()));
    }
    out
}

/// WIN-W4b：单键枚举（reg query 只读；HKLM 普通用户可读）
#[cfg(windows)]
fn reg_run_entries(key: &str, scope: &str) -> Vec<LaunchAgentInfo> {
    // r17-66：体检检查 23 与自启卡共用——reg query 接超时（无人值守路径）
    let out = crate::util::run_capture_timeout(
        "reg",
        ["query", key].as_slice(),
        std::time::Duration::from_secs(10),
    )
    .map(|o| {
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    })
    .unwrap_or_default();
    parse_reg_run(&out)
        .into_iter()
        .map(|(name, data)| LaunchAgentInfo {
            label: name,
            path: key.to_string(),
            scope: scope.to_string(),
            program: data,
            run_at_load: true, // Run 键条目即登录自启
            keep_alive: false,
            running_pid: None,
            last_exit: None,
        })
        .collect()
}

/// WIN-W4b：开机自启 = HKCU（user）+ HKLM（system）注册表 Run 键
#[cfg(windows)]
pub fn list_agents_win() -> Vec<LaunchAgentInfo> {
    let mut out = reg_run_entries(
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        "user",
    );
    out.extend(reg_run_entries(
        r"HKLM\Software\Microsoft\Windows\CurrentVersion\Run",
        "system",
    ));
    out
}

#[tauri::command(async)]
pub fn launch_agents() -> Vec<LaunchAgentInfo> {
    #[cfg(windows)]
    {
        list_agents_win()
    }
    #[cfg(not(windows))]
    {
        list_agents()
    }
}
