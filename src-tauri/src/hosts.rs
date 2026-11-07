//! /etc/hosts 读取与（提权）写入。
//! 写入通过 osascript 触发 macOS 管理员密码弹窗，写入前自动备份。

use std::process::Command;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostEntry {
    pub line_index: usize,
    pub ip: String,
    pub hostname: String,
    pub aliases: Vec<String>,
    pub enabled: bool,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostsFile {
    pub entries: Vec<HostEntry>,
    pub raw: String,
    pub writable_hint: String,
}

const IPV4: fn(&str) -> bool =
    |s: &str| s.split('.').count() == 4 && s.split('.').all(|p| p.parse::<u8>().is_ok());
const IPV6: fn(&str) -> bool = |s: &str| s.contains(':');

fn is_ip(s: &str) -> bool {
    IPV4(s) || IPV6(s)
}

/// 解析 /etc/hosts：保留原始行序；`# IP host` 视为被禁用的条目
pub fn parse_hosts(text: &str) -> Vec<HostEntry> {
    let mut out = vec![];
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        let (enabled, content) = if let Some(rest) = trimmed.strip_prefix('#') {
            (false, rest.trim())
        } else {
            (true, trimmed)
        };
        if content.is_empty() || !is_ip(content.split_whitespace().next().unwrap_or("")) {
            continue; // 普通注释或空行，不作为条目
        }
        let mut tokens = content.split_whitespace();
        let ip = tokens.next().unwrap_or("").to_string();
        let hostname = tokens.next().unwrap_or("").to_string();
        if hostname.is_empty() {
            continue;
        }
        let aliases: Vec<String> = tokens.map(|s| s.to_string()).collect();
        // 行内注释：aliases 中 "#xxx" 之后的内容并入 comment —— 简化：找最后一个 '#'
        let mut comment = None;
        if let Some(pos) = content.find('#') {
            comment = Some(content[pos + 1..].trim().to_string());
        }
        let aliases = aliases
            .into_iter()
            .take_while(|a| !a.starts_with('#'))
            .collect();
        out.push(HostEntry {
            line_index: i,
            ip,
            hostname,
            aliases,
            enabled,
            comment,
        });
    }
    out
}

#[tauri::command(async)]
pub fn read_hosts() -> HostsFile {
    let raw = std::fs::read_to_string(crate::util::platform::hosts_path()).unwrap_or_default();
    HostsFile {
        entries: parse_hosts(&raw),
        writable_hint:
            "保存时 macOS 会弹出管理员密码确认窗口，写入前自动备份到 /etc/hosts.stackdeck.bak"
                .into(),
        raw,
    }
}

/// WIN-W2c2：生成 Windows 提权执行脚本（备份 → 覆盖；纯函数，mac 可测）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_win_elevate_ps1(tmp: &str, target: &str, backup: &str) -> String {
    format!(
        "Copy-Item -LiteralPath '{tmp}' -Destination '{backup}' -Force\nCopy-Item -LiteralPath '{tmp}' -Destination '{target}' -Force\nexit 0"
    )
}

/// WIN-W2c2：Windows UAC 提权写入（临时 ps1 → Start-Process -Verb RunAs -PassThru，退出码判定）
#[cfg(windows)]
fn elevated_write_hosts_windows(tmp_s: &str) -> Result<(), String> {
    let target = crate::util::platform::hosts_path()
        .to_string_lossy()
        .into_owned();
    let backup = crate::util::platform::hosts_backup_path()
        .to_string_lossy()
        .into_owned();
    let ps1_path = format!("{tmp_s}.ps1");
    let ps1 = build_win_elevate_ps1(tmp_s, &target, &backup);
    std::fs::write(&ps1_path, &ps1).map_err(|e| format!("写提权脚本失败: {e}"))?;
    let runner = format!(
        "$p = Start-Process powershell -Verb RunAs -Wait -PassThru -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','{}'; exit $p.ExitCode",
        ps1_path
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", &runner])
        .output();
    let _ = std::fs::remove_file(&ps1_path);
    match out {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => {
            let code = o.status.code().unwrap_or(-1);
            if code == 1 {
                Err("已取消：未获得管理员授权（UAC）".into())
            } else {
                Err(format!("hosts 提权写入失败（exit {code}）"))
            }
        }
        Err(e) => Err(format!("powershell 执行失败: {e}")),
    }
}

/// 提权写入 hosts 的共享实现（写临时文件 → 管理员覆盖，自动备份；mac=osascript / win=UAC runas）
pub(crate) fn elevated_write_hosts(content: &str) -> Result<(), String> {
    if content.len() > 1_000_000 {
        return Err("hosts 内容过大，拒绝写入".into());
    }
    let tmp = std::env::temp_dir().join(format!("stackdeck_hosts_{}.tmp", std::process::id()));
    std::fs::write(&tmp, content).map_err(|e| format!("写临时文件失败: {e}"))?;
    let tmp_s = tmp.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        let r = elevated_write_hosts_windows(&tmp_s);
        let _ = std::fs::remove_file(&tmp);
        return r;
    }
    #[cfg(not(windows))]
    {
        let script = crate::util::platform::hosts_install_script(&crate::util::shell_quote(&tmp_s));
        let Some(osa) = crate::util::platform::osascript_path() else {
            let _ = std::fs::remove_file(&tmp);
            return Err("当前平台不支持 hosts 提权写入".into());
        };
        let out = Command::new(osa)
            .args(["-e", script.as_str()])
            .output()
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&tmp);
        if out.status.success() {
            Ok(())
        } else {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if msg.contains("User canceled") || msg.contains("-128") {
                return Err("已取消：未获得管理员授权".into());
            }
            Err(format!("保存失败: {msg}"))
        }
    }
}

/// 写入 /etc/hosts（先写临时文件，再通过 osascript 管理员权限覆盖，并做备份）
#[tauri::command(async)]
pub fn write_hosts(content: String) -> Result<serde_json::Value, String> {
    elevated_write_hosts(&content)?;
    crate::settings::record_service_event(&crate::mcp_data_dir(), "hosts", "save", "config", true);
    Ok(
        serde_json::json!({ "ok": true, "output": "已保存（旧文件备份为 /etc/hosts.stackdeck.bak）" }),
    )
}

/// 从备份恢复
#[tauri::command(async)]
pub fn restore_hosts_backup() -> Result<serde_json::Value, String> {
    let script = crate::util::platform::hosts_restore_script();
    let Some(osa) = crate::util::platform::osascript_path() else {
        return Err("当前平台不支持 hosts 提权恢复".into());
    };
    let out = Command::new(osa)
        .args(["-e", script.as_str()])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(serde_json::json!({ "ok": true, "output": "已从备份恢复" }))
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(format!("恢复失败（可能没有备份文件）: {msg}"))
    }
}

#[cfg(test)]
mod win_tests {
    use super::*;

    #[test]
    fn test_build_win_elevate_ps1() {
        let ps = build_win_elevate_ps1(
            "C:\\Temp\\h.tmp",
            "C:\\Windows\\System32\\drivers\\etc\\hosts",
            "C:\\Windows\\System32\\drivers\\etc\\hosts.stackdeck.bak",
        );
        assert!(ps.contains("Copy-Item -LiteralPath 'C:\\Temp\\h.tmp' -Destination 'C:\\Windows\\System32\\drivers\\etc\\hosts.stackdeck.bak' -Force"));
        assert!(ps.contains("-Destination 'C:\\Windows\\System32\\drivers\\etc\\hosts' -Force"));
        assert!(ps.trim_end().ends_with("exit 0"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "##\n# Host Database\n#\n# localhost is used to configure the loopback interface\n# when the system is booting.  Do not change this entry.\n##\n127.0.0.1 localhost\n255.255.255.255 broadcasthost\n::1 localhost\n# 127.0.0.1 dev.local\n127.0.0.1 api.example.com # 测试注释\n";

    #[test]
    fn test_parse_hosts() {
        let entries = parse_hosts(SAMPLE);
        // localhost(127.0.0.1), broadcasthost, ::1 localhost, #dev.local, api.example.com
        assert_eq!(entries.len(), 5);
        assert!(entries[0].enabled);
        assert_eq!(entries[0].ip, "127.0.0.1");
        assert_eq!(entries[0].hostname, "localhost");
        assert!(!entries[3].enabled, "被注释的条目应为 disabled");
        assert_eq!(entries[3].ip, "127.0.0.1");
        assert_eq!(entries[3].hostname, "dev.local");
        assert!(entries[4].enabled);
        assert_eq!(entries[4].comment.as_deref(), Some("测试注释"));
    }

    #[test]
    fn test_parse_hosts_ignores_plain_comments() {
        let entries = parse_hosts("# just a comment\n\n##\n");
        assert!(entries.is_empty());
    }

    #[test]
    fn test_parse_hosts_ipv6() {
        let entries = parse_hosts("::1 localhost\nfe80::1%lo0 myhost\n");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].ip, "fe80::1%lo0");
    }
}
