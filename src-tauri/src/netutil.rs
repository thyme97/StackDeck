//! 网络工具（对标 FlyEnv 网络工具）：Ping 延迟测试 + DNS 查询。
//! 参数经 Command args 数组传递（不经 shell），无注入面；host/domain 做字符校验。

use std::process::Command;

use serde::Serialize;

fn valid_host(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && !h.starts_with('-')
        && h
            .chars()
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

/// 解析 macOS ping 输出的统计行
pub fn parse_ping_summary(out: &str) -> Option<String> {
    let packets = out
        .lines()
        .find(|l| l.contains("packets transmitted"))
        .map(|l| l.trim().to_string())?;
    let rtt = out
        .lines()
        .find(|l| l.contains("round-trip"))
        .map(|l| {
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
    match Command::new("/sbin/ping")
        .args(["-c", "4", "-W", "1000", &host])
        .output()
    {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout).into_owned();
            PingResult {
                ok: o.status.success(),
                summary: parse_ping_summary(&text).unwrap_or_else(|| {
                    if o.status.success() {
                        "完成（无统计信息）".into()
                    } else {
                        "无响应（主机不可达）".into()
                    }
                }),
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
        assert!(s.contains("4 packets transmitted, 4 packets received"), "{s}");
        assert!(s.contains("0.061/0.075/0.089/0.011 ms"), "{s}");
        assert!(parse_ping_summary("no stats here").is_none());
    }

    #[test]
    fn test_ping_localhost_real() {
        let r = ping_host("127.0.0.1".into());
        assert!(r.ok, "本机 ping 应成功: {}", r.summary);
        assert!(r.summary.contains("4 packets"), "{}", r.summary);
    }

    #[test]
    fn test_ping_invalid_host() {
        let r = ping_host("bad host;rm".into());
        assert!(!r.ok);
        assert_eq!(r.summary, "主机名不合法");
    }
}
