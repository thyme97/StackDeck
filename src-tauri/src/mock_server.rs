//! HTTP Mock Server（F8）：本地固定响应服务器，记录请求供 webhook/回调联调。
//! 复用 httpshare 的监听-stop 模式；仅绑 127.0.0.1；请求记录 ring buffer cap 50。
//! 解析纯函数可测；手写最小 HTTP/1.1（请求头+Content-Length 体，响应固定 JSON）。

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CAP: usize = 50;
const MAX_BODY: usize = 64 * 1024;
const MAX_HEAD: usize = 16 * 1024;

#[derive(Debug, Clone, serde::Serialize)]
pub struct RequestLog {
    pub ts: u64,
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

pub struct MockState {
    pub stop: Arc<AtomicBool>,
    pub requests: Arc<Mutex<Vec<RequestLog>>>,
    pub status: u16,
    pub body: String,
}

static MOCKS: std::sync::OnceLock<Mutex<HashMap<u16, Arc<MockState>>>> = std::sync::OnceLock::new();

fn mocks() -> &'static Mutex<HashMap<u16, Arc<MockState>>> {
    MOCKS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 解析结果：(method, path, headers, body)
pub type MockRequest = (String, String, Vec<(String, String)>, String);

/// 解析原始请求字节；返回 None 表示头不完整/非法（纯函数）
pub fn parse_mock_request(raw: &str) -> Option<MockRequest> {
    let (head, rest) = raw.split_once("\r\n\r\n")?;
    if head.len() > MAX_HEAD {
        return None;
    }
    let mut lines = head.split("\r\n");
    let req_line = lines.next()?.trim().to_string();
    let mut it = req_line.split_whitespace();
    let method = it.next()?.to_string();
    let path = it.next()?.to_string();
    if method.is_empty() || path.is_empty() || !method.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
        return None;
    }
    let mut headers = vec![];
    let mut content_length = 0usize;
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            let k = k.trim().to_string();
            let v = v.trim().to_string();
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.parse().unwrap_or(0);
            }
            headers.push((k, v));
        }
    }
    if content_length > MAX_BODY {
        return None;
    }
    let body = rest.chars().take(content_length).collect::<String>();
    Some((method, path, headers, body))
}

fn build_response(status: u16, body: &str) -> Vec<u8> {
    let reason = match status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "OK",
    };
    format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// 读一个请求（阻塞读直到 \r\n\r\n + 按声明长度取体；超时 5s）
fn read_request(stream: &mut std::net::TcpStream) -> Option<String> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                let s = String::from_utf8_lossy(&buf);
                if let Some(idx) = s.find("\r\n\r\n") {
                    let declared: usize = s[..idx]
                        .split("\r\n")
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.trim().eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse().ok())
                        })
                        .flatten()
                        .unwrap_or(0);
                    let need = idx + 4 + declared.min(MAX_BODY);
                    if buf.len() >= need {
                        break;
                    }
                }
                if buf.len() > MAX_HEAD + MAX_BODY {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn serve_loop(port: u16, state: Arc<MockState>) {
    let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) else {
        return;
    };
    let _ = listener.set_nonblocking(true);
    loop {
        if state.stop.load(Ordering::Relaxed) {
            return;
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let raw = read_request(&mut stream).unwrap_or_default();
                if let Some((method, path, headers, body)) = parse_mock_request(&raw) {
                    let mut reqs = state.requests.lock().unwrap();
                    reqs.insert(
                        0,
                        RequestLog {
                            ts: now_secs(),
                            method,
                            path,
                            headers,
                            body,
                        },
                    );
                    reqs.truncate(CAP);
                }
                let resp = build_response(state.status, &state.body);
                let _ = stream.write_all(&resp);
                let _ = stream.flush();
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(_) => return,
        }
    }
}

// ---------- 命令 ----------

#[tauri::command(async)]
pub fn mock_server_start(port: u16, status: u16, body: String) -> Result<String, String> {
    if port < 1024 {
        return Err("端口需 ≥ 1024".into());
    }
    let mut map = mocks().lock().unwrap();
    if map.contains_key(&port) {
        return Err(format!("端口 {port} 的 Mock 已在运行"));
    }
    // 预检占用（避免 spawn 后静默失败）
    if TcpListener::bind(("127.0.0.1", port)).is_err() {
        return Err(format!("端口 {port} 已被占用"));
    }
    let state = Arc::new(MockState {
        stop: Arc::new(AtomicBool::new(false)),
        requests: Arc::new(Mutex::new(vec![])),
        status: if status == 0 { 200 } else { status },
        body: if body.is_empty() { "{\"ok\":true}".into() } else { body },
    });
    let cloned = state.clone();
    std::thread::spawn(move || serve_loop(port, cloned));
    map.insert(port, state);
    Ok(format!("Mock 已启动: http://127.0.0.1:{port}"))
}

#[tauri::command(async)]
pub fn mock_server_stop(port: u16) -> Result<(), String> {
    let mut map = mocks().lock().unwrap();
    if let Some(st) = map.remove(&port) {
        st.stop.store(true, Ordering::Relaxed);
        Ok(())
    } else {
        Err(format!("端口 {port} 没有运行中的 Mock"))
    }
}

#[derive(serde::Serialize)]
pub struct MockStatus {
    pub port: u16,
    pub status: u16,
    pub running: bool,
    pub request_count: usize,
}

#[tauri::command(async)]
pub fn mock_server_list() -> Vec<MockStatus> {
    mocks()
        .lock()
        .unwrap()
        .iter()
        .map(|(port, st)| MockStatus {
            port: *port,
            status: st.status,
            running: !st.stop.load(Ordering::Relaxed),
            request_count: st.requests.lock().unwrap().len(),
        })
        .collect()
}

#[tauri::command(async)]
pub fn mock_server_requests(port: u16) -> Result<Vec<RequestLog>, String> {
    let map = mocks().lock().unwrap();
    map.get(&port)
        .map(|st| st.requests.lock().unwrap().clone())
        .ok_or_else(|| format!("端口 {port} 没有运行中的 Mock"))
}

#[tauri::command(async)]
pub fn mock_server_clear(port: u16) -> Result<(), String> {
    let map = mocks().lock().unwrap();
    map.get(&port)
        .map(|st| {
            st.requests.lock().unwrap().clear();
        })
        .ok_or_else(|| format!("端口 {port} 没有运行中的 Mock"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_mock_request() {
        let raw = "POST /webhook HTTP/1.1\r\nHost: 127.0.0.1:18080\r\nContent-Type: application/json\r\nContent-Length: 13\r\n\r\n{\"event\":\"x\"}";
        let (m, p, h, b) = parse_mock_request(raw).unwrap();
        assert_eq!(m, "POST");
        assert_eq!(p, "/webhook");
        assert!(h.iter().any(|(k, v)| k == "Content-Type" && v == "application/json"));
        assert_eq!(b, "{\"event\":\"x\"}");
        // 头不完整
        assert!(parse_mock_request("GET / HTTP/1.1\r\n").is_none());
        // 非法方法
        assert!(parse_mock_request("lower / HTTP/1.1\r\n\r\n").is_none());
        // 无体 GET
        let (m, _, _, b) = parse_mock_request("GET /ping HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(m, "GET");
        assert!(b.is_empty());
    }

    #[test]
    fn test_build_response() {
        let r = build_response(200, "{\"ok\":true}");
        let s = String::from_utf8_lossy(&r);
        assert!(s.starts_with("HTTP/1.1 200 OK"));
        assert!(s.contains("Content-Length: 11"));
        assert!(s.ends_with("{\"ok\":true}"));
    }

    #[test]
    fn test_start_record_stop() {
        let port = 38871u16; // 高位测试端口
        let start = mock_server_start(port, 201, "{\"mock\":1}".into());
        if start.is_err() {
            return; // 端口被占则跳过（宽松）
        }
        // 发一个请求
        use std::io::Write as _;
        let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.write_all(b"POST /cb HTTP/1.1\r\nHost: t\r\nContent-Length: 5\r\n\r\nhello").unwrap();
        let mut resp = String::new();
        let _ = std::net::TcpStream::connect(("127.0.0.1", port)); // 触发 accept 节奏
        std::thread::sleep(Duration::from_millis(400));
        let _ = c.read_to_string(&mut resp);
        assert!(resp.contains("HTTP/1.1 201"));
        assert!(resp.contains("{\"mock\":1}"));
        let reqs = mock_server_requests(port).unwrap();
        assert!(!reqs.is_empty());
        assert_eq!(reqs[0].method, "POST");
        assert_eq!(reqs[0].path, "/cb");
        assert_eq!(reqs[0].body, "hello");
        mock_server_stop(port).unwrap();
        assert!(mock_server_requests(port).is_err());
    }
}
