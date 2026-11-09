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

/// WIN-W2c：解析 `netstat -ano -p tcp`（Windows）为监听条目
/// 行形：`  TCP    0.0.0.0:135    0.0.0.0:0    LISTENING    1234`（[::]:445 IPv6 同构）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_netstat_ano(text: &str) -> Vec<PortEntry> {
    let mut out = vec![];
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 || !cols[0].eq_ignore_ascii_case("tcp") {
            continue;
        }
        if !cols[3].eq_ignore_ascii_case("LISTENING") {
            continue;
        }
        // 本地地址 0.0.0.0:135 / [::]:445 → 取最后一个 ':' 后的端口
        let Some((host, port)) = cols[1]
            .rsplit_once(':')
            .and_then(|(h, p)| p.parse::<u16>().ok().map(|p| (h.to_string(), p)))
        else {
            continue;
        };
        let pid: u32 = cols[4].parse().unwrap_or(0);
        if pid == 0 {
            continue;
        }
        out.push(PortEntry {
            port,
            pid,
            command: String::new(),
            user: String::new(),
            addr: format!("{host}:{port}"),
        });
    }
    out
}

/// WIN-W2c：解析 `tasklist /FO CSV /NH` 行 `"nginx.exe","1234","Console",...` → pid→镜像名
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_tasklist_csv(text: &str) -> std::collections::HashMap<u32, String> {
    let mut map = std::collections::HashMap::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split("\",\"").collect();
        if cols.len() < 2 {
            continue;
        }
        let name = cols[0].trim_start_matches('"').trim().to_string();
        let Ok(pid) = cols[1].trim_end_matches('"').trim().parse::<u32>() else {
            continue;
        };
        if !name.is_empty() {
            map.insert(pid, name);
        }
    }
    map
}

/// WIN-RES：tasklist /FO CSV /NH 全表 → (pid, 映像名, 内存 MB)（纯函数 mac 可测）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_tasklist_rows(text: &str) -> Vec<(u32, String, f32)> {
    let mut out = vec![];
    for line in text.lines() {
        let l = line.trim();
        if !l.starts_with('"') {
            continue;
        }
        let Some(inner) = l.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
            continue;
        };
        let cols: Vec<&str> = inner.split("\",\"").collect();
        if cols.len() < 5 {
            continue;
        }
        let name = cols[0].trim().to_string();
        let Ok(pid) = cols[1].trim().parse::<u32>() else {
            continue;
        };
        // 内存列形如 "123,456 K"（千分位逗号 + K 单位，zh/en locale 列位一致）
        let mem_kb: f32 = cols[4]
            .trim()
            .trim_end_matches(" K")
            .trim_end_matches('K')
            .replace(',', "")
            .trim()
            .parse()
            .unwrap_or(0.0);
        out.push((pid, name, mem_kb / 1024.0));
    }
    out
}

#[cfg(windows)]
fn win_entries() -> Vec<PortEntry> {
    // r17-65（mac 侧铁律收口）：端口页轮询路径双 spawn 全接超时
    let Some(o) = crate::util::run_capture_timeout(
        "netstat",
        ["-ano", "-p", "tcp"].as_slice(),
        std::time::Duration::from_secs(10),
    ) else {
        return vec![];
    };
    let mut entries = parse_netstat_ano(&String::from_utf8_lossy(&o.stdout));
    if let Some(t) = crate::util::run_capture_timeout(
        "tasklist",
        ["/FO", "CSV", "/NH"].as_slice(),
        std::time::Duration::from_secs(10),
    ) {
        let names = parse_tasklist_csv(&String::from_utf8_lossy(&t.stdout));
        for e in &mut entries {
            if let Some(n) = names.get(&e.pid) {
                e.command = n.clone();
            }
        }
    }
    entries
}

#[tauri::command(async)]
pub fn get_ports() -> Vec<PortEntry> {
    #[cfg(windows)]
    return win_entries();
    #[cfg(not(windows))]
    lsof_entries()
}

#[tauri::command(async)]
pub fn check_port(port: u16) -> Option<PortEntry> {
    #[cfg(windows)]
    return win_entries().into_iter().find(|e| e.port == port);
    #[cfg(not(windows))]
    lsof_entries().into_iter().find(|e| e.port == port)
}

/// 跨平台终止命令（WIN-W2c）：Windows=taskkill /F /T，Unix=kill -9
fn kill_cmd(pid: &str) -> Command {
    #[cfg(windows)]
    {
        let mut c = Command::new("taskkill");
        c.args(["/PID", pid, "/F", "/T"]);
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("/bin/kill");
        c.args(["-9", pid]);
        c
    }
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
        let out = kill_cmd(&e.pid.to_string()).output();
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
mod win_tests {
    use super::*;

    #[test]
    fn test_parse_netstat_ano() {
        let sample = r#"

  Proto  Local Address          Foreign Address        State           PID
  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       1234
  TCP    192.168.1.5:8080       0.0.0.0:0              LISTENING       77
  TCP    [::]:445               [::]:0                 LISTENING       5678
  TCP    10.0.0.2:50001         20.1.2.3:443           ESTABLISHED     999
  UDP    0.0.0.0:5353           *:*                                    42
"#;
        let v = parse_netstat_ano(sample);
        assert_eq!(v.len(), 3, "{v:?}");
        assert_eq!(v[0].port, 135);
        assert_eq!(v[0].pid, 1234);
        assert_eq!(v[0].addr, "0.0.0.0:135");
        assert_eq!(v[1].port, 8080);
        assert_eq!(v[1].addr, "192.168.1.5:8080");
        assert_eq!(v[2].port, 445);
        assert!(v[2].addr.starts_with("[::]"));
    }

    #[test]
    fn test_parse_tasklist_csv() {
        let sample = r#"System Idle Process","0","Services","0","8 K"
"nginx.exe","1234","Console","1","12,345 K"
"not-a-number","abc","x","0","1 K""#;
        let m = parse_tasklist_csv(sample);
        assert_eq!(m.get(&0).map(|s| s.as_str()), Some("System Idle Process"));
        assert_eq!(m.get(&1234).map(|s| s.as_str()), Some("nginx.exe"));
        assert_eq!(m.len(), 2, "非法 pid 行跳过: {m:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_tasklist_rows() {
        let sample = "\"nginx.exe\",\"1234\",\"Services\",\"0\",\"45,678 K\"\r\n\"mysqld.exe\",\"5678\",\"Services\",\"0\",\"1,024,000 K\"\r\n\"System\",\"4\",\"Services\",\"0\",\"144 K\"";
        let rows = parse_tasklist_rows(sample);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].0, 1234);
        assert_eq!(rows[0].1, "nginx.exe");
        assert!((rows[0].2 - 45678.0 / 1024.0).abs() < 0.01);
        assert!((rows[1].2 - 1024000.0 / 1024.0).abs() < 0.01);
        assert!(parse_tasklist_rows("garbage").is_empty());
    }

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
