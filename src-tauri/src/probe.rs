//! 服务健康探活：TCP 连接测试 + HTTP 状态码探测（独特功能之一）。

use std::net::{SocketAddr, TcpStream};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub ok: bool,
    pub kind: String, // tcp | http
    pub latency_ms: Option<u64>,
    /// HTTP 探测时的状态码
    pub status: Option<u16>,
    pub error: Option<String>,
}

fn tcp_probe(port: u16) -> (bool, u64, Option<String>) {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let start = Instant::now();
    match TcpStream::connect_timeout(&addr, Duration::from_millis(1500)) {
        Ok(_) => (true, start.elapsed().as_millis() as u64, None),
        Err(e) => (
            false,
            start.elapsed().as_millis() as u64,
            Some(e.to_string()),
        ),
    }
}

/// HTTP 探测：用 curl 拿状态码与耗时（macOS 自带 curl）
fn http_probe(port: u16, path: &str, ssl: bool) -> ProbeResult {
    let scheme = if ssl { "https" } else { "http" };
    let path = if path.is_empty() { "/" } else { path };
    let url = format!("{scheme}://127.0.0.1:{port}{path}");
    let out = Command::new(crate::util::curl_bin())
        .args([
            "-s",
            "-o",
            "/dev/null",
            "-k",
            "--max-time",
            "3",
            "-w",
            "%{http_code} %{time_total}",
            &url,
        ])
        .output();
    match out {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let mut parts = text.split_whitespace();
            let status: Option<u16> = parts.next().and_then(|s| s.parse().ok());
            let secs: Option<f64> = parts.next().and_then(|s| s.parse().ok());
            match status {
                Some(code) => ProbeResult {
                    ok: code < 500,
                    kind: "http".into(),
                    latency_ms: secs.map(|s| (s * 1000.0) as u64),
                    status: Some(code),
                    error: None,
                },
                None => ProbeResult {
                    ok: false,
                    kind: "http".into(),
                    latency_ms: None,
                    status: None,
                    error: Some(format!("无响应: {text}")),
                },
            }
        }
        Err(e) => ProbeResult {
            ok: false,
            kind: "http".into(),
            latency_ms: None,
            status: None,
            error: Some(e.to_string()),
        },
    }
}

/// 探测指定端口：http=true 时附带 HTTP 状态码探测
#[tauri::command(async)]
pub fn probe_port(port: u16, http: bool, path: Option<String>, ssl: Option<bool>) -> ProbeResult {
    if http {
        let mut r = http_probe(port, path.as_deref().unwrap_or("/"), ssl.unwrap_or(false));
        if r.error.is_some() {
            // HTTP 失败时退回 TCP 判定，区分“端口没开”与“HTTP 异常”
            let (ok, ms, err) = tcp_probe(port);
            if !ok {
                r.error = err;
                r.latency_ms = Some(ms);
            }
        }
        return r;
    }
    let (ok, ms, err) = tcp_probe(port);
    ProbeResult {
        ok,
        kind: "tcp".into(),
        latency_ms: Some(ms),
        status: None,
        error: err,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tcp_probe_closed_port() {
        // 1 ~ 65535 里挑一个基本不可能监听的端口
        let r = probe_port(65530, false, None, None);
        assert!(!r.ok);
        assert_eq!(r.kind, "tcp");
        assert!(r.error.is_some());
    }

    #[test]
    fn test_tcp_probe_open_port() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                drop(stream);
            }
        });
        let r = probe_port(port, false, None, None);
        assert!(r.ok, "should connect to local listener");
        assert!(r.latency_ms.unwrap_or(u64::MAX) < 1500);
    }
}
