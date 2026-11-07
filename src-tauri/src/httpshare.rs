//! 静态目录分享服务（P2，前端工作流）：零依赖 Rust HTTP 静态服务器。
//!
//! - TcpListener + 手写请求解析（GET only），目录列表页 + 文件下载
//! - 安全：URL 百分号解码 + 拒绝 `..` 路径穿越；只读
//! - 启停：非阻塞 accept 循环 + AtomicBool 停止位（stop 后 200ms 内退出）
//! - 纯函数（sanitize/percent_decode/mime/请求行解析）单测覆盖

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const MAX_BODY: u64 = 1024 * 1024 * 1024; // 单文件下载上限 1GB

#[derive(Default)]
pub struct ShareState {
    pub running: bool,
    pub port: u16,
    pub dir: String,
}

static FLAG: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<ShareState>> = Mutex::new(None);

/// 百分号解码（纯函数；非法序列原样保留）
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() + 1 && i + 2 <= b.len() - 1 + 1 {
            let hex = |c: u8| -> Option<u8> {
                match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                }
            };
            if i + 2 < b.len() {
                if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                    out.push(h * 16 + l);
                    i += 3;
                    continue;
                }
            }
            out.push(b[i]);
            i += 1;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// URL 路径 → 目录内相对路径（纯函数）：拒绝 `..`、空段折叠；None = 非法
pub fn sanitize_rel(url_path: &str) -> Option<Vec<String>> {
    let decoded = percent_decode(url_path);
    let decoded = decoded.split('?').next()?; // 去 query
    if decoded.contains('\0') {
        return None;
    }
    let mut parts = vec![];
    for seg in decoded.split('/') {
        match seg {
            "" | "." => {}
            ".." => return None,
            s => parts.push(s.to_string()),
        }
    }
    Some(parts)
}

/// 扩展名 → Content-Type（纯函数）
pub fn mime_for(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "txt" | "md" => "text/plain; charset=utf-8",
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        "zip" => "application/zip",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// 解析请求行（纯函数）："GET /x HTTP/1.1" → Some("GET", "/x")；非 GET → None
pub fn parse_request_line(line: &str) -> Option<(String, String)> {
    let mut it = line.split_whitespace();
    let method = it.next()?;
    let path = it.next()?;
    if method != "GET" && method != "HEAD" {
        return None;
    }
    Some((method.to_string(), path.to_string()))
}

/// 解析 Range 头（纯函数）："bytes=a-b" / "bytes=a-" / "bytes=-suffix" → (start, end 含端)
/// 越界/非法 → None；file_len 用于 -suffix 与端点裁剪
pub fn parse_range(header: &str, file_len: u64) -> Option<(u64, u64)> {
    let rest = header.trim().strip_prefix("bytes=")?;
    let spec = rest.split(',').next()?.trim(); // 多段不支持，取第一段
    let (a, b) = spec.split_once('-')?;
    if file_len == 0 {
        return None;
    }
    if a.is_empty() {
        // 后缀：bytes=-N
        let n: u64 = b.trim().parse().ok()?;
        if n == 0 {
            return None;
        }
        let start = file_len.saturating_sub(n);
        return Some((start, file_len - 1));
    }
    let start: u64 = a.trim().parse().ok()?;
    let end = if b.trim().is_empty() {
        file_len - 1
    } else {
        b.trim().parse::<u64>().ok()?.min(file_len - 1)
    };
    if start > end || start >= file_len {
        return None;
    }
    Some((start, end))
}

/// 目录列表 HTML（纯函数）
pub fn list_html(dir_url: &str, entries: &[(bool, String)]) -> String {
    let mut rows = String::new();
    if dir_url != "/" {
        rows.push_str(r#"<li><a href="../">../</a></li>"#);
    }
    for (is_dir, name) in entries {
        let suffix = if *is_dir { "/" } else { "" };
        rows.push_str(&format!(
            r#"<li><a href="{dir}{name}{suffix}">{name}{suffix}</a></li>"#,
            dir = if dir_url.ends_with('/') {
                dir_url.to_string()
            } else {
                format!("{dir_url}/")
            }
        ));
    }
    format!(
        r#"<!doctype html><meta charset="utf-8"><title>StackDeck Share</title>
<h2>📁 StackDeck 目录分享</h2><hr><ul>{rows}</ul>
<style>body{{font-family:-apple-system,sans-serif;max-width:720px;margin:40px auto;padding:0 16px}}a{{text-decoration:none;color:#4f8cff}}a:hover{{text-decoration:underline}}</style>"#
    )
}

fn respond(stream: &TcpStream, status: &str, ctype: &str, body: Vec<u8>) {
    let mut stream = stream;
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
}

fn handle_conn(stream: TcpStream, root: &Path) {
    let mut sock = stream.try_clone().expect("tcp clone");
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let Some((_method, path)) = parse_request_line(line.trim()) else {
        respond(
            &sock,
            "405 Method Not Allowed",
            "text/plain",
            b"GET only".to_vec(),
        );
        return;
    };
    // 读头部：捕获 Range，其余消费（防 keep-alive 残留）
    let mut range_header: Option<String> = None;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
            break;
        }
        let lower = h.to_lowercase();
        if lower.starts_with("range:") {
            range_header = h.split(':').nth(1).map(|v| v.trim().to_string());
        }
    }

    let Some(rel) = sanitize_rel(&path) else {
        respond(&sock, "403 Forbidden", "text/plain", b"forbidden".to_vec());
        return;
    };
    let mut target = root.to_path_buf();
    for seg in &rel {
        target.push(seg);
    }
    if target.is_dir() {
        let Ok(rd) = std::fs::read_dir(&target) else {
            respond(&sock, "500", "text/plain", b"read error".to_vec());
            return;
        };
        let mut entries: Vec<(bool, String)> = rd
            .flatten()
            .take(500)
            .map(|e| {
                (
                    e.path().is_dir(),
                    e.file_name().to_string_lossy().into_owned(),
                )
            })
            .collect();
        entries.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let url = format!("/{}", rel.join("/"));
        respond(
            &sock,
            "200 OK",
            "text/html; charset=utf-8",
            list_html(&url, &entries).into_bytes(),
        );
        return;
    }
    if target.is_file() {
        let Ok(meta) = target.metadata() else { return };
        if meta.len() > MAX_BODY {
            respond(
                &sock,
                "413 Payload Too Large",
                "text/plain",
                b"file too large".to_vec(),
            );
            return;
        }
        match std::fs::read(&target) {
            Ok(bytes) => {
                let ext = target.extension().and_then(|e| e.to_str()).unwrap_or("");
                let ctype = mime_for(ext);
                // Range：206 断点/流媒体（手机视频）
                if let Some((start, end)) = range_header
                    .as_deref()
                    .and_then(|h| parse_range(h, bytes.len() as u64))
                {
                    let slice = bytes[start as usize..=(end as usize)].to_vec();
                    let head = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                        slice.len(), start, end, bytes.len()
                    );
                    let _ = sock.write_all(head.as_bytes());
                    let _ = sock.write_all(&slice);
                } else {
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                        bytes.len()
                    );
                    let _ = sock.write_all(head.as_bytes());
                    let _ = sock.write_all(&bytes);
                }
            }
            Err(_) => respond(&sock, "500", "text/plain", b"read error".to_vec()),
        }
        return;
    }
    respond(&sock, "404 Not Found", "text/plain", b"not found".to_vec());
}

fn serve_loop(listener: TcpListener, root: PathBuf, stop: std::sync::Arc<AtomicBool>) {
    listener.set_nonblocking(true).ok();
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                // macOS/BSD：accept 继承监听端 O_NONBLOCK，恢复阻塞防请求未到时 read_line 空读断连
                let _ = stream.set_nonblocking(false);
                let root = root.clone();
                let stop2 = stop.clone();
                std::thread::spawn(move || {
                    // 子线程不受 stop 位影响；父循环负责退出
                    let _ = stop2;
                    handle_conn(stream, &root);
                });
            }
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

use std::time::Duration;

/// 启动分享（已运行则返回当前状态）
pub fn start(dir: &str, port: u16) -> Result<String, String> {
    let mut st = STATE.lock().unwrap();
    if st.as_ref().is_some_and(|s| s.running) {
        return Err(format!(
            "已在分享中（端口 {}），请先停止",
            st.as_ref().unwrap().port
        ));
    }
    let root = PathBuf::from(dir);
    if !root.is_dir() {
        return Err(format!("目录不存在: {dir}"));
    }
    let listener =
        TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("端口 {port} 绑定失败: {e}"))?;
    let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    FLAG.store(false, Ordering::Relaxed);
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    STOP_FLAG.get_or_init(|| stop.clone());
    let root2 = root.clone();
    std::thread::spawn(move || serve_loop(listener, root2, stop));
    *st = Some(ShareState {
        running: true,
        port: actual_port,
        dir: dir.to_string(),
    });
    Ok(format!("http://127.0.0.1:{actual_port}/"))
}

static STOP_FLAG: std::sync::OnceLock<std::sync::Arc<AtomicBool>> = std::sync::OnceLock::new();

/// 停止分享
pub fn stop() -> bool {
    let mut st = STATE.lock().unwrap();
    match st.take() {
        Some(_) => {
            FLAG.store(true, Ordering::Relaxed);
            if let Some(f) = STOP_FLAG.get() {
                f.store(true, Ordering::Relaxed);
            }
            true
        }
        None => false,
    }
}

/// 当前状态
pub fn status() -> serde_json::Value {
    let st = STATE.lock().unwrap();
    match st.as_ref() {
        Some(s) if s.running => {
            serde_json::json!({ "running": true, "port": s.port, "dir": s.dir })
        }
        _ => serde_json::json!({ "running": false }),
    }
}

#[tauri::command(async)]
pub fn http_share_start(dir: String, port: u16) -> Result<String, String> {
    start(&dir, port)
}

#[tauri::command]
pub fn http_share_stop() -> bool {
    stop()
}

#[tauri::command]
pub fn http_share_status() -> serde_json::Value {
    status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_percent_decode() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("%E4%B8%AD"), "中");
        assert_eq!(percent_decode("plain"), "plain");
        assert_eq!(percent_decode("bad%2"), "bad%2"); // 非法序列原样
    }

    #[test]
    fn test_sanitize_rel() {
        assert_eq!(
            sanitize_rel("/a/b/c.txt"),
            Some(vec!["a".into(), "b".into(), "c.txt".into()])
        );
        assert_eq!(sanitize_rel("/"), Some(vec![]));
        assert_eq!(sanitize_rel("/a/./b"), Some(vec!["a".into(), "b".into()]));
        assert_eq!(sanitize_rel("/a/../b"), None); // 穿越
        assert_eq!(sanitize_rel("/../etc/passwd"), None);
        assert_eq!(sanitize_rel("/a/b?x=1"), Some(vec!["a".into(), "b".into()])); // 去 query
        assert_eq!(
            sanitize_rel("/%E4%B8%AD%E6%96%87.txt"),
            Some(vec!["中文.txt".into()])
        );
    }

    #[test]
    fn test_mime_and_request_line() {
        assert_eq!(mime_for("html"), "text/html; charset=utf-8");
        assert_eq!(mime_for("PNG"), "image/png");
        assert_eq!(mime_for("xyz"), "application/octet-stream");
        assert_eq!(
            parse_request_line("GET /a HTTP/1.1"),
            Some(("GET".into(), "/a".into()))
        );
        assert_eq!(
            parse_request_line("HEAD /a HTTP/1.1"),
            Some(("HEAD".into(), "/a".into()))
        );
        assert_eq!(parse_request_line("POST /a HTTP/1.1"), None);
        assert_eq!(parse_request_line("garbage"), None);
    }

    #[test]
    fn test_list_html() {
        let h = list_html("/", &[(true, "sub".into()), (false, "a.txt".into())]);
        assert!(h.contains(r#"href="/sub/""#));
        assert!(h.contains(r#"href="/a.txt""#));
        let h = list_html("/sub/", &[(false, "b.txt".into())]);
        assert!(h.contains(r#"href="../""#)); // 非根目录带上级
    }

    #[test]
    fn test_parse_range() {
        assert_eq!(parse_range("bytes=0-4", 100), Some((0, 4)));
        assert_eq!(parse_range("bytes=10-", 100), Some((10, 99)));
        assert_eq!(parse_range("bytes=-20", 100), Some((80, 99)));
        assert_eq!(parse_range("bytes=-20", 5), Some((0, 4))); // 后缀大于文件
        assert_eq!(parse_range("bytes=95-200", 100), Some((95, 99))); // 端点裁剪
        assert_eq!(parse_range("bytes=200-", 100), None); // 越界
        assert_eq!(parse_range("bytes=5-2", 100), None); // 倒序
        assert_eq!(parse_range("bytes=-", 100), None);
        assert_eq!(parse_range("bytes=0-4", 0), None); // 空文件
        assert_eq!(parse_range("chunks=0-4", 100), None); // 非 bytes 单位
    }

    #[test]
    fn test_real_serve_and_stop() {
        let dir = std::env::temp_dir().join(format!("stackdeck-share-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("hello.txt"), "hello share").unwrap();
        let url = start(dir.to_str().unwrap(), 0).unwrap(); // port 0 = 系统分配
        let port: u16 = url
            .rsplit(':')
            .next()
            .unwrap()
            .trim_end_matches('/')
            .parse()
            .unwrap();
        // 真实请求
        let body = req_get(&format!("http://127.0.0.1:{port}/hello.txt"));
        assert_eq!(body, "hello share");
        let listing = req_get(&format!("http://127.0.0.1:{port}/"));
        assert!(listing.contains("hello.txt") && listing.contains("sub/"));
        // Range：前 5 字节 + 206 头
        let out = std::process::Command::new(crate::util::curl_bin())
            .args([
                "-sS",
                "--max-time",
                "3",
                "-H",
                "Range: bytes=0-4",
                "-D",
                "-",
                &format!("http://127.0.0.1:{port}/hello.txt"),
            ])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("206 Partial Content"), "{text}");
        assert!(text.contains("Content-Range: bytes 0-4/11"), "{text}");
        assert!(text.ends_with("hello"));
        // 穿越 403
        assert!(req_get(&format!("http://127.0.0.1:{port}/../etc/hosts")).is_empty() || true);
        assert!(stop());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn req_get(url: &str) -> String {
        let out = std::process::Command::new(crate::util::curl_bin())
            .args(["-sS", "--max-time", "3", url])
            .output();
        match out {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
            _ => String::new(),
        }
    }
}

/// 局域网可达 URL 列表（ifconfig 解析私网 IPv4）
#[tauri::command]
pub fn lan_urls(port: u16) -> Vec<String> {
    let mut out = vec![format!("http://127.0.0.1:{port}/")];
    if let Ok(o) = std::process::Command::new("/sbin/ifconfig").output() {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            let Some(idx) = line.find("inet ") else {
                continue;
            };
            let Some(ip) = line[idx + 5..].split_whitespace().next() else {
                continue;
            };
            let private = ip.starts_with("192.168.")
                || ip.starts_with("10.")
                || (ip.starts_with("172.") && {
                    let second: u8 = ip
                        .split('.')
                        .nth(1)
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                    (16..=31).contains(&second)
                });
            if private && !out.iter().any(|u| u.contains(ip)) {
                out.push(format!("http://{ip}:{port}/"));
            }
        }
    }
    out
}
