//! 网络工具（对标 FlyEnv 网络工具）：Ping 延迟测试 + DNS 查询。
//! 参数经 Command args 数组传递（不经 shell），无注入面；host/domain 做字符校验。

use std::process::Command;

use serde::Serialize;

fn valid_host(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && !h.starts_with('-')
        && h.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_'))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResult {
    pub ok: bool,
    /// "4 packets transmitted, 4 received · min/avg/max = 0.1/0.2/0.3 ms"
    pub summary: String,
    pub output: String,
}

/// ping 统计缺失时的兜底文案（两平台共用，避免 cfg 双份闭包）
fn ping_fallback(success: bool) -> impl FnOnce() -> String {
    move || {
        if success {
            "完成（无统计信息）".into()
        } else {
            "无响应（主机不可达）".into()
        }
    }
}

/// 解析 macOS ping 输出的统计行
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_ping_summary(out: &str) -> Option<String> {
    let packets = out
        .lines()
        .find(|l| l.contains("packets transmitted"))
        .map(|l| l.trim().to_string())?;
    let rtt = out.lines().find(|l| l.contains("round-trip")).map(|l| {
        l.split('=')
            .nth(1)
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    });
    Some(match rtt {
        Some(r) if !r.is_empty() => format!("{packets} · {r}"),
        _ => packets,
    })
}

/// WIN-PING2：解析 Windows ping.exe 统计行（zh-CN GBK 与 en-US 双语兼容；纯函数）
/// zh-CN 实机样本（0.38.0 Windows 机采集）：`数据包: 已发送 = 4，已接收 = 4，丢失 = 0 (0% 丢失)，` + `平均 = 0ms`
/// en-US 样本：`Packets: Sent = 4, Received = 4, Lost = 0 (0% loss),` + `Average = 0ms`
/// r17-64（mac 修复）：Windows ping 输出解析（mac 无此调用路径）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_windows_ping_summary(out: &str) -> Option<String> {
    let stat_line = out.lines().find(|l| {
        (l.contains("已发送") && l.contains("已接收"))
            || (l.contains("Sent =") && l.contains("Received ="))
    })?;
    // 「已发送 = 4，…」→ 键后截段、剥「= 」前导、按全角/半角逗号截尾取数
    let num_after = |line: &str, key: &str| -> Option<u32> {
        let seg = line.split(key).nth(1)?;
        seg.trim_start_matches([' ', '='])
            .split(['，', ','])
            .next()?
            .trim()
            .parse()
            .ok()
    };
    let sent = num_after(stat_line, "已发送").or_else(|| num_after(stat_line, "Sent ="))?;
    let recv = num_after(stat_line, "已接收").or_else(|| num_after(stat_line, "Received ="))?;
    let pct: Option<u32> = stat_line
        .split('(')
        .nth(1)
        .and_then(|seg| seg.split('%').next())
        .and_then(|s| s.trim().parse().ok());
    let avg_ms = out
        .lines()
        .find(|l| l.contains("平均") || l.contains("Average"))
        .and_then(|l| {
            // 行尾形如「…平均 = 0ms」/「…Average = 0ms」——最后一个 '=' 后取数
            l.rsplit('=')
                .next()
                .and_then(|seg| seg.trim().trim_end_matches("ms").trim().parse::<u32>().ok())
        });
    Some(match (pct, avg_ms) {
        (Some(p), Some(a)) => format!("{sent}/{recv} 丢 {p}% · 平均 {a}ms"),
        (Some(p), None) => format!("{sent}/{recv} 丢 {p}%"),
        _ => format!("{sent}/{recv}"),
    })
}

#[tauri::command(async)]
pub fn ping_host(host: String) -> PingResult {
    let host = host.trim().to_string();
    if !valid_host(&host) {
        return PingResult {
            ok: false,
            summary: "主机名不合法".into(),
            output: String::new(),
        };
    }
    // WIN-PING：Windows 系统 ping.exe（-n 次数 / -w 毫秒）；mac 行为不变（/sbin/ping -c/-W 秒）
    #[cfg(target_os = "windows")]
    let ping = Command::new("ping")
        .args(["-n", "4", "-w", "1000", &host])
        .output();
    #[cfg(not(target_os = "windows"))]
    let ping = Command::new("/sbin/ping")
        .args(["-c", "4", "-W", "1000", &host])
        .output();
    match ping {
        Ok(o) => {
            // WIN-PING2：zh-CN Windows 的 ping 输出走 OEM 代码页（GBK）——GBK 解码 + 中文统计解析；
            // mac 输出 UTF-8，英文统计解析不变
            #[cfg(target_os = "windows")]
            let (text, summary) = {
                let (decoded, _, _) = encoding_rs::GBK.decode(&o.stdout);
                let decoded = decoded.into_owned();
                let s = parse_windows_ping_summary(&decoded)
                    .unwrap_or_else(ping_fallback(o.status.success()));
                (decoded, s)
            };
            #[cfg(not(target_os = "windows"))]
            let (text, summary) = {
                let decoded = String::from_utf8_lossy(&o.stdout).into_owned();
                let s =
                    parse_ping_summary(&decoded).unwrap_or_else(ping_fallback(o.status.success()));
                (decoded, s)
            };
            PingResult {
                ok: o.status.success(),
                summary,
                output: text
                    .lines()
                    .rev()
                    .take(6)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n"),
            }
        }
        Err(e) => PingResult {
            ok: false,
            summary: format!("执行失败: {e}"),
            output: String::new(),
        },
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsResult {
    pub ok: bool,
    pub records: Vec<String>,
    pub error: Option<String>,
}

/// WIN-DNS：解析 `Resolve-DnsName | ConvertTo-Csv` 输出（表头 Name,Type,TTL,...,IPAddress,NameHost...；
/// Type 1=A / 28=AAAA 取 IPAddress，5=CNAME 取 NameHost；纯函数 mac 可测）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_resolve_dns_csv(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut header: Option<Vec<String>> = None;
    for line in text.lines() {
        let l = line.trim();
        if !l.starts_with('"') {
            continue;
        }
        // 各剥一个引号（trim_end_matches 会剥掉空尾字段的引号，破坏最后的 "," 分隔符）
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
        let t = col("Type").unwrap_or_default();
        let v = match t.as_str() {
            "1" | "28" => col("IPAddress"),
            "5" => col("NameHost"),
            _ => None,
        };
        if let Some(v) = v {
            if !v.is_empty() && !out.contains(&v) {
                out.push(v);
            }
        }
    }
    out
}

#[tauri::command(async)]
pub fn dns_lookup(domain: String) -> DnsResult {
    let domain = domain.trim().to_string();
    if !valid_host(&domain) {
        return DnsResult {
            ok: false,
            records: vec![],
            error: Some("域名不合法".into()),
        };
    }
    let mut records = vec![];
    // WIN-DNS：Windows 用 Resolve-DnsName（dig 不存在）；mac 行为不变（dig +short）
    #[cfg(target_os = "windows")]
    {
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Resolve-DnsName {} | ConvertTo-Csv -NoTypeInformation",
                    domain
                ),
            ])
            .output();
        if let Ok(o) = out {
            for v in parse_resolve_dns_csv(&String::from_utf8_lossy(&o.stdout)) {
                if !records.contains(&v) {
                    records.push(v);
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    for rtype in ["A", "AAAA", "CNAME"] {
        if let Ok(o) = Command::new("/usr/bin/dig")
            .args(["+short", rtype, &domain])
            .output()
        {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                let v = line.trim().to_string();
                if !v.is_empty() && !records.contains(&v) {
                    records.push(v);
                }
            }
        }
    }
    DnsResult {
        ok: !records.is_empty(),
        records,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_resolve_dns_csv() {
        let sample = "\"Name\",\"Type\",\"TTL\",\"Section\",\"IPAddress\",\"NameHost\"\r\n\"example.com\",\"1\",\"300\",\"Answer\",\"93.184.216.34\",\"\"
\"example.com\",\"28\",\"300\",\"Answer\",\"2606:2800:220:1::1\",\"\"
\"example.com\",\"5\",\"300\",\"Answer\",\"\",\"cname.example.net\"
\"example.com\",\"16\",\"300\",\"Answer\",\"\",\"\"";
        let list = parse_resolve_dns_csv(sample);
        assert_eq!(list.len(), 3);
        assert!(list.contains(&"93.184.216.34".to_string()));
        assert!(list.contains(&"2606:2800:220:1::1".to_string()));
        assert!(list.contains(&"cname.example.net".to_string()));
        assert!(parse_resolve_dns_csv("garbage").is_empty());
    }

    #[test]
    fn test_valid_host() {
        assert!(valid_host("example.com"));
        assert!(valid_host("127.0.0.1"));
        assert!(valid_host("::1"));
        assert!(!valid_host(""));
        assert!(!valid_host("-bad"));
        assert!(!valid_host("has space"));
        assert!(!valid_host("evil;rm -rf"));
    }

    #[test]
    fn test_parse_ping_summary() {
        let sample = "PING 127.0.0.1 (127.0.0.1): 56 data bytes\n64 bytes from 127.0.0.1: icmp_seq=0 ttl=64 time=0.061 ms\n\n--- 127.0.0.1 ping statistics ---\n4 packets transmitted, 4 packets received, 0.0% packet loss\nround-trip min/avg/max/stddev = 0.061/0.075/0.089/0.011 ms\n";
        let s = parse_ping_summary(sample).unwrap();
        assert!(
            s.contains("4 packets transmitted, 4 packets received"),
            "{s}"
        );
        assert!(s.contains("0.061/0.075/0.089/0.011 ms"), "{s}");
        assert!(parse_ping_summary("no stats here").is_none());
    }

    /// WIN-PING2：Windows ping.exe 统计解析（zh-CN 实机采集样本 + en-US 样本双覆盖）
    #[test]
    fn test_parse_windows_ping_summary() {
        let zh = "正在 Ping 127.0.0.1 具有 32 字节的数据:\r\n来自 127.0.0.1 的回复: 字节=32 时间<1ms TTL=128\r\n\r\n127.0.0.1 的 Ping 统计信息:\r\n    数据包: 已发送 = 4，已接收 = 4，丢失 = 0 (0% 丢失)，\r\n往返行程的估计时间(以毫秒为单位):\r\n    最短 = 0ms，最长 = 0ms，平均 = 0ms\r\n";
        let s = parse_windows_ping_summary(zh).unwrap();
        assert!(s.contains("4/4"), "{s}");
        assert!(s.contains("丢 0%"), "{s}");
        assert!(s.contains("平均 0ms"), "{s}");
        let en = "Ping statistics for 127.0.0.1:\r\n    Packets: Sent = 4, Received = 4, Lost = 0 (0% loss),\r\nApproximate round trip times in milli-seconds:\r\n    Minimum = 0ms, Maximum = 0ms, Average = 0ms\r\n";
        let s2 = parse_windows_ping_summary(en).unwrap();
        assert!(s2.contains("4/4") && s2.contains("平均 0ms"), "{s2}");
        // 丢包场景（en）
        let loss = "    Packets: Sent = 4, Received = 2, Lost = 2 (50% loss),\r\n    Minimum = 1ms, Maximum = 3ms, Average = 2ms\r\n";
        let s3 = parse_windows_ping_summary(loss).unwrap();
        assert!(
            s3.contains("4/2") && s3.contains("丢 50%") && s3.contains("平均 2ms"),
            "{s3}"
        );
        assert!(parse_windows_ping_summary("no stats here").is_none());
    }

    #[test]
    fn test_ping_localhost_real() {
        let r = ping_host("127.0.0.1".into());
        assert!(r.ok, "本机 ping 应成功: {}", r.summary);
        if cfg!(windows) {
            // WIN-PING2：GBK 解码 + 中文统计解析——断言摘要含真实统计而非 fallback
            assert!(
                r.summary.contains("4/4") && r.summary.contains("平均"),
                "{}",
                r.summary
            );
            return;
        }
        assert!(r.summary.contains("4 packets"), "{}", r.summary);
    }

    #[test]
    fn test_ping_invalid_host() {
        let r = ping_host("bad host;rm".into());
        assert!(!r.ok);
        assert_eq!(r.summary, "主机名不合法");
    }
}

/// 进程资源占用（M74）
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcStats {
    pub pid: u32,
    pub cpu: f64,
    pub mem_mb: f64,
}

/// 按进程名查主进程资源占用（纯函数：pgrep -x 首个 PID + ps %cpu/rss）
pub fn proc_stats_for(name: &str) -> Option<ProcStats> {
    let out = std::process::Command::new("/usr/bin/pgrep")
        .args(["-x", name])
        .output()
        .ok()?;
    let pid: u32 = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()?;
    let ps = std::process::Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "%cpu=,rss="])
        .output()
        .ok()?;
    let line = String::from_utf8_lossy(&ps.stdout);
    let mut it = line.split_whitespace();
    let cpu: f64 = it.next()?.parse().ok()?;
    let rss_kb: f64 = it.next()?.parse().ok()?;
    Some(ProcStats {
        pid,
        cpu,
        mem_mb: (rss_kb / 1024.0 * 10.0).round() / 10.0,
    })
}

/// 批量服务进程资源占用（M74）：与传入 names 顺序一一对应，未运行项为 null
#[tauri::command(async)]
pub fn service_stats(names: Vec<String>) -> Vec<Option<ProcStats>> {
    names.iter().map(|n| proc_stats_for(n)).collect()
}

#[cfg(test)]
mod stats_tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn test_proc_stats_gui_proc() {
        // 注：macOS pgrep 不索引 launchd(pid 1)，用常驻 GUI 进程 WindowServer 验证
        let st = proc_stats_for("WindowServer");
        assert!(st.is_some());
        assert!(st.unwrap().pid > 1);
    }

    #[test]
    fn test_proc_stats_missing() {
        assert!(proc_stats_for("no-such-proc-stackdeck-xyz").is_none());
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn test_service_stats_batch() {
        let out = service_stats(vec![
            "WindowServer".into(),
            "no-such-proc-stackdeck-xyz".into(),
        ]);
        assert_eq!(out.len(), 2);
        assert!(out[0].is_some());
        assert!(out[1].is_none());
    }
}
