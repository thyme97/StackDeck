//! 端口工具：监听列表、单端口检查、结束进程。

use std::process::Command;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortEntry {
    pub port: u16,
    pub pid: u32,
    pub command: String,
    pub user: String,
    pub addr: String,
}

/// 解析 `lsof -nP -iTCP -sTCP:LISTEN` 为结构化条目
pub fn parse_lsof_entries(text: &str) -> Vec<PortEntry> {
    let mut out = vec![];
    for line in text.lines().skip(1) {
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.len() < 8 {
            continue;
        }
        let Some(node_idx) = t.iter().position(|c| *c == "TCP") else {
            continue;
        };
        if node_idx + 1 >= t.len() {
            continue;
        }
        let name = t[node_idx + 1];
        let Some(port) = name.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()) else {
            continue;
        };
        let pid = t[1].parse().unwrap_or(0);
        out.push(PortEntry {
            port,
            pid,
            command: t[0].to_string(),
            user: t[2].to_string(),
            addr: name.split(" (").next().unwrap_or(name).to_string(),
        });
    }
    out.sort_by_key(|e| e.port);
    out
}

fn lsof_entries() -> Vec<PortEntry> {
    let Some(lsof) = crate::util::platform::lsof_path() else {
        return vec![];
    };
    let out = Command::new(lsof)
        .args(["-nP", "-iTCP", "-sTCP:LISTEN"])
        .output();
    match out {
        Ok(o) => parse_lsof_entries(&String::from_utf8_lossy(&o.stdout)),
        Err(_) => match Command::new("lsof")
            .args(["-nP", "-iTCP", "-sTCP:LISTEN"])
            .output()
        {
            Ok(o) => parse_lsof_entries(&String::from_utf8_lossy(&o.stdout)),
            Err(_) => vec![],
        },
    }
}

#[tauri::command(async)]
pub fn get_ports() -> Vec<PortEntry> {
    lsof_entries()
}

#[tauri::command(async)]
pub fn check_port(port: u16) -> Option<PortEntry> {
    lsof_entries().into_iter().find(|e| e.port == port)
}

/// 结束占用端口的进程（kill -9）
#[tauri::command(async)]
pub fn kill_port(port: u16) -> Result<serde_json::Value, String> {
    let entries: Vec<PortEntry> = lsof_entries()
        .into_iter()
        .filter(|e| e.port == port)
        .collect();
    if entries.is_empty() {
        return Ok(serde_json::json!({ "ok": false, "output": "该端口当前无监听进程" }));
    }
    let mut results = vec![];
    let mut all_ok = true;
    for e in &entries {
        let out = Command::new("/bin/kill").args(["-9", &e.pid.to_string()]).output();
        match out {
            Ok(o) if o.status.success() => {
                results.push(format!("已结束 {} (pid {})", e.command, e.pid));
            }
            Ok(o) => {
                all_ok = false;
                let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
                results.push(format!(
                    "结束 {} (pid {}) 失败: {}{}",
                    e.command,
                    e.pid,
                    msg,
                    if msg.contains("Operation not permitted") || msg.contains("不允许") {
                        "（进程属于系统或其他用户，需在终端执行 sudo kill -9）"
                    } else {
                        ""
                    }
                ));
            }
            Err(err) => {
                all_ok = false;
                results.push(format!("kill 执行失败: {err}"));
            }
        }
    }
    Ok(serde_json::json!({ "ok": all_ok, "output": results.join("\n") }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_lsof_entries() {
        let sample = "COMMAND PID USER FD TYPE DEVICE SIZE/OFF NODE NAME\nrapportd 929 thyme 4u IPv4 0xabc 0t0 TCP *:49152 (LISTEN)\nmysqld 4566 thyme 25u IPv6 0xdef 0t0 TCP *:3306 (LISTEN)\n";
        let entries = parse_lsof_entries(sample);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].port, 3306); // 已排序
        assert_eq!(entries[0].command, "mysqld");
        assert_eq!(entries[0].pid, 4566);
        assert_eq!(entries[0].user, "thyme");
        assert_eq!(entries[1].addr, "*:49152");
    }

    #[test]
    fn test_parse_lsof_entries_garbage() {
        assert!(parse_lsof_entries("").is_empty());
        assert!(parse_lsof_entries("random text without table").is_empty());
    }
}
