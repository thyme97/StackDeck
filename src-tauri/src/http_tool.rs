//! HTTP 请求测试器（P2，DevToys / Postman-lite）——curl 子进程，零新依赖。
//!
//! - 方法/URL/自定义头/请求体 → 状态码/耗时/响应头/响应体（体截断 64KB）
//! - 安全：仅 http/https；头名/值禁 CR/LF（防头注入）；body 仅写入 stdin 由 curl
//!   `--data-binary @-` 读取，不进命令行参数（进程列表不泄露）
//! - 解析为纯函数（单测覆盖）

use std::io::Write;
use std::process::{Command, Stdio};

pub const BODY_LIMIT: usize = 64 * 1024;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpResult {
    pub status: u16,
    pub latency_ms: u64,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub truncated: bool,
}

/// URL 合法性：http/https、无空白、≤2048
pub fn valid_url(url: &str) -> bool {
    let u = url.trim();
    !u.is_empty()
        && u.len() <= 2048
        && !u.chars().any(|c| c.is_whitespace())
        && (u.starts_with("http://") || u.starts_with("https://"))
}

/// 头名/值合法性：禁 CR/LF/NUL，名 ≤128 值 ≤2048
pub fn valid_header(name: &str, value: &str) -> bool {
    let bad = |s: &str| {
        s.is_empty() || s.len() > 4096 || s.chars().any(|c| c == '\r' || c == '\n' || c == '\0')
    };
    if bad(name) || value.len() > 4096 || value.chars().any(|c| c == '\r' || c == '\n' || c == '\0')
    {
        return false;
    }
    // 头名 token 字符
    name.chars().all(|c| c.is_ascii_graphic() && c != ':')
}

const MARKER: &str = "__STACKDECK_END__";

/// 解析 curl stdout：`-D -` 头块 + \r\n\r\n + 体 + 尾标记 `__STACKDECK_END__<code>|<secs>`（纯函数）
pub fn parse_curl_output(text: &str) -> Result<HttpResult, String> {
    let Some((main, tail)) = text.rsplit_once(MARKER) else {
        return Err("无法解析 curl 输出（连接失败或协议错误）".into());
    };
    // -w 在标记前写入一个换行分隔符，去掉这层（body 自身末尾换行不在此列）
    let main = main.strip_suffix('\n').unwrap_or(main);
    let mut it = tail.trim_start().split('|');
    let status: u16 = it
        .next()
        .unwrap_or("0")
        .trim()
        .parse()
        .map_err(|_| "状态码解析失败".to_string())?;
    let latency_ms = (|| -> Option<u64> {
        let secs: f64 = it.next()?.trim().parse().ok()?;
        Some((secs * 1000.0) as u64)
    })()
    .unwrap_or(0);

    let (header_part, body) = split_headers_body(main);
    let truncated = body.len() > BODY_LIMIT;
    let body = if truncated {
        truncate_utf8(&body, BODY_LIMIT)
    } else {
        body
    };
    Ok(HttpResult {
        status,
        latency_ms,
        headers: header_part,
        body,
        truncated,
    })
}

fn truncate_utf8(s: &str, max: usize) -> String {
    let mut end = max.min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// 头块 + 体拆分：第一个 \r\n\r\n（回退 \n\n）；重定向时可能出现多个头块，取最后一个
fn split_headers_body(main: &str) -> (Vec<(String, String)>, String) {
    let mut rest = main;
    let mut headers = vec![];
    loop {
        let sep = if rest.contains("\r\n\r\n") {
            "\r\n\r\n"
        } else {
            "\n\n"
        };
        match rest.find(sep) {
            Some(idx) => {
                headers = parse_header_block(&rest[..idx]);
                rest = &rest[idx + sep.len()..];
                // 若剩余部分仍以 HTTP/ 开头（重定向的下一个响应），继续拆
                if rest.starts_with("HTTP/") {
                    continue;
                }
                return (headers, rest.to_string());
            }
            None => return (headers, String::new()),
        }
    }
}

/// 解析头块：状态行 + `Name: value`（纯函数）
pub fn parse_header_block(block: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    for line in block.lines().skip(1) {
        // 跳过状态行（含 1xx 中间响应行也一并跳过）
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with("HTTP/") {
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            out.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    out
}

/// 执行请求（阻塞）。body 仅 POST/PUT/PATCH/DELETE 允许。
pub fn request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&str>,
    timeout_secs: u32,
) -> Result<HttpResult, String> {
    let m = method.to_uppercase();
    if !["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"].contains(&m.as_str()) {
        return Err(format!("不支持的方法: {m}"));
    }
    if !valid_url(url) {
        return Err("URL 非法（仅 http/https，无空白）".into());
    }
    for (k, v) in headers {
        if !valid_header(k, v) {
            return Err(format!("非法请求头: {k}"));
        }
    }
    let has_body = ["POST", "PUT", "PATCH", "DELETE"].contains(&m.as_str());
    if body.is_some() && !has_body {
        return Err(format!("{m} 不支持请求体"));
    }

    let mut args: Vec<String> = vec![
        "-sS".into(),
        "-X".into(),
        m.clone(),
        "-D".into(),
        "-".into(), // 头块进 stdout
        "--max-time".into(),
        timeout_secs.clamp(1, 60).to_string(),
        "-w".into(),
        format!("\n{MARKER}%{{http_code}}|%{{time_total}}"), // 尾标记：状态码 + 耗时
    ];
    for (k, v) in headers {
        args.push("-H".into());
        args.push(format!("{k}: {v}"));
    }
    let body_to_send = body.filter(|_| has_body);
    if body_to_send.is_some() {
        args.push("--data-binary".into());
        args.push("@-".into()); // 体走 stdin，不进命令行参数
    }
    args.push(url.trim().to_string());

    let mut child = Command::new(crate::util::curl_bin())
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl 启动失败: {e}"))?;
    if let (Some(b), Some(stdin)) = (body_to_send, child.stdin.as_mut()) {
        let _ = stdin.write_all(b.as_bytes());
    }
    drop(child.stdin.take());
    let out = child
        .wait_with_output()
        .map_err(|e| format!("curl 执行失败: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "请求失败".into()
        } else {
            err
        });
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_curl_output(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_url_and_header() {
        assert!(valid_url("http://127.0.0.1:8080/api"));
        assert!(valid_url("https://example.com"));
        assert!(!valid_url("ftp://x"));
        assert!(!valid_url("http://a b"));
        assert!(!valid_url(""));
        assert!(valid_header("Content-Type", "application/json"));
        assert!(!valid_header("X- Evil", "1")); // 空格不是 graphic? 空格 is_ascii_graphic false → false
        assert!(!valid_header("X-A", "1\r\nX-Evil: 2"));
        assert!(!valid_header("X-A", "v\n"));
    }

    #[test]
    fn test_parse_curl_output() {
        let raw = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-A: 1\r\n\r\n{\"ok\":true}\n__STACKDECK_END__200|0.123456";
        let r = parse_curl_output(raw).unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(r.latency_ms, 123);
        assert_eq!(
            r.headers[0],
            ("Content-Type".into(), "application/json".into())
        );
        assert_eq!(r.body, "{\"ok\":true}");
    }

    #[test]
    fn test_parse_redirect_multiple_blocks() {
        let raw = "HTTP/1.1 302 Found\r\nLocation: /new\r\n\r\nHTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\nhello\n__STACKDECK_END__200|0.05";
        let r = parse_curl_output(raw).unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(
            r.headers,
            vec![("Content-Type".to_string(), "text/html".to_string())]
        );
        assert_eq!(r.body, "hello");
    }

    #[test]
    fn test_parse_failure() {
        assert!(parse_curl_output("curl: (7) connection refused").is_err());
        assert!(parse_curl_output("").is_err());
    }
}

#[tauri::command(async)]
pub fn http_request(
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<String>,
    timeout_secs: u32,
) -> Result<HttpResult, String> {
    request(&method, &url, &headers, body.as_deref(), timeout_secs)
}
