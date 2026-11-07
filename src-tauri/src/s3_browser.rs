//! S3 对象浏览（B2，只读）：MinIO / RustFS 的 S3 API。
//! SigV4 手写签名（hmac/sha2 已有依赖），请求经 curl 子进程发出（零新运行时依赖，
//! 与 notify.rs 同模式）；XML 响应用轻量提取函数解析（纯函数可测）。
//! 凭据默认 minioadmin/minioadmin，前端可覆盖（存 localStorage，不落后端配置）。

use crate::util::run_capture;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("hmac key");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn sha256_hex(data: &[u8]) -> String {
    let d = Sha256::digest(data);
    to_hex(&d)
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// SigV4 URI 编码（RFC3986 非保留字符 + '/' 保留，用于 Key/Credential）
pub fn uri_encode(s: &str, keep_slash: bool) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        if unreserved || (keep_slash && b == b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// 毫秒时间戳 → (amzdate "20261101T083000Z", datestamp "20261101")（纯函数）
pub fn amz_dates(ms: u64) -> (String, String) {
    let secs = ms / 1000;
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (y, m, d) = civil_from_days(days);
    (
        format!(
            "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
            rem / 3600,
            (rem % 3600) / 60,
            rem % 60
        ),
        format!("{y:04}{m:02}{d:02}"),
    )
}

/// Unix 天数 → 平常民用日期（同 settings.rs ymd_hms 的算法）
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

struct SigV4 {
    access: String,
    secret: String,
    host: String,
    amz_date: String,
    datestamp: String,
}

impl SigV4 {
    fn new(access: &str, secret: &str, port: u16, ms: u64) -> Self {
        let (amz_date, datestamp) = amz_dates(ms);
        Self {
            access: access.to_string(),
            secret: secret.to_string(),
            host: format!("127.0.0.1:{port}"),
            amz_date,
            datestamp,
        }
    }

    /// 计算签名（path 不含 query；query 为已排序的原始键值对）
    fn sign(&self, method: &str, path: &str, query: &str, payload_hash: &str) -> String {
        let canonical_headers = format!("host:{}\n", self.host);
        let signed_headers = "host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "{method}\n{path}\n{query}\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let scope = format!("{}/us-east-1/s3/aws4_request", self.datestamp);
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{}\n{}\n{}",
            self.amz_date,
            scope,
            sha256_hex(canonical_request.as_bytes())
        );
        let k_date = hmac_sha256(
            format!("AWS4{}", self.secret).as_bytes(),
            self.datestamp.as_bytes(),
        );
        let k_region = hmac_sha256(&k_date, b"us-east-1");
        let k_service = hmac_sha256(&k_region, b"s3");
        let k_signing = hmac_sha256(&k_service, b"aws4_request");
        to_hex(&hmac_sha256(&k_signing, string_to_sign.as_bytes()))
    }

    /// Authorization 请求头（ListBuckets / ListObjectsV2 等）
    fn auth_header(&self, method: &str, path: &str, query: &str) -> (String, String, String) {
        let payload_hash = sha256_hex(b"");
        let sig = self.sign(method, path, query, &payload_hash);
        let scope = format!("{}/us-east-1/s3/aws4_request", self.datestamp);
        let auth = format!(
            "AWS4-HMAC-SHA256 Credential={}/{}\nSignedHeaders=host;x-amz-content-sha256;x-amz-date\nSignature={sig}",
            self.access, scope
        );
        (
            auth.replace('\n', ", "),
            self.amz_date.clone(),
            payload_hash,
        )
    }
}

/// curl GET（返回 body；非 200 报错带状态码与片段）
fn curl_get(
    port: u16,
    path_query: &str,
    auth: &str,
    amz_date: &str,
    payload_hash: &str,
) -> Result<String, String> {
    let url = format!("http://127.0.0.1:{port}{path_query}");
    let out = run_capture(
        "/usr/bin/curl",
        &[
            "-s",
            "-m",
            "10",
            "-w",
            "\n%{http_code}",
            "-H",
            &format!("Authorization: {auth}"),
            "-H",
            &format!("x-amz-date: {amz_date}"),
            "-H",
            &format!("x-amz-content-sha256: {payload_hash}"),
            &url,
        ],
    )
    .map_err(|e| format!("curl 启动失败: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (code, body) = match text.rsplit_once('\n') {
        Some((b, c)) => (c.trim().to_string(), b.to_string()),
        None => ("0".into(), text),
    };
    if code != "200" {
        let snippet: String = body.chars().take(300).collect();
        return Err(format!("S3 请求失败 (HTTP {code}): {snippet}"));
    }
    Ok(body)
}

// ---------- XML 轻量提取（纯函数） ----------

/// 提取 `<tag>…</tag>` 的内文（首个匹配）
pub fn xml_inner(text: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    Some(text[start..end].to_string())
}

/// 提取所有 `<tag>…</tag>` 内文
pub fn xml_all_inner(text: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = vec![];
    let mut rest = text;
    while let Some(p) = rest.find(&open) {
        let start = p + open.len();
        let Some(e) = rest[start..].find(&close) else {
            break;
        };
        out.push(rest[start..start + e].to_string());
        rest = &rest[start + e + close.len()..];
    }
    out
}

/// XML 实体反转义（S3 常见五种）
pub fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// ListBuckets 响应 → 桶名列表（只取 <Buckets> 段，避免吃掉 Owner 的 Name）
pub fn parse_buckets(xml: &str) -> Vec<String> {
    let seg = xml_inner(xml, "Buckets").unwrap_or_default();
    xml_all_inner(&seg, "Name")
        .iter()
        .map(|s| xml_unescape(s))
        .collect()
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct S3ObjectInfo {
    pub key: String,
    pub size: u64,
    pub last_modified: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct S3ObjectPage {
    pub items: Vec<S3ObjectInfo>,
    pub truncated: bool,
    pub next_token: Option<String>,
}

/// ListObjectsV2 响应 → 对象页（纯函数）
pub fn parse_objects(xml: &str) -> S3ObjectPage {
    let items = xml_all_inner(xml, "Contents")
        .iter()
        .map(|c| S3ObjectInfo {
            key: xml_unescape(&xml_inner(c, "Key").unwrap_or_default()),
            size: xml_inner(c, "Size")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            last_modified: xml_inner(c, "LastModified").unwrap_or_default(),
        })
        .collect();
    S3ObjectPage {
        items,
        truncated: xml_inner(xml, "IsTruncated").as_deref() == Some("true"),
        next_token: xml_inner(xml, "NextContinuationToken"),
    }
}

// ---------- 公开操作 ----------

/// 桶列表
pub fn list_buckets(port: u16, access: &str, secret: &str) -> Result<Vec<String>, String> {
    let v4 = SigV4::new(access, secret, port, now_ms());
    let (auth, amz_date, hash) = v4.auth_header("GET", "/", "");
    let xml = curl_get(port, "/", &auth, &amz_date, &hash)?;
    Ok(parse_buckets(&xml))
}

/// 对象分页（ListObjectsV2）
pub fn list_objects(
    port: u16,
    access: &str,
    secret: &str,
    bucket: &str,
    prefix: &str,
    token: &str,
    max_keys: u32,
) -> Result<S3ObjectPage, String> {
    if bucket.contains('/') || bucket.contains("..") || bucket.trim() != bucket || bucket.is_empty()
    {
        return Err(format!("非法桶名: {bucket}"));
    }
    let mut pairs: Vec<(String, String)> = vec![
        ("list-type".into(), "2".into()),
        ("max-keys".into(), max_keys.clamp(1, 1000).to_string()),
    ];
    if !prefix.is_empty() {
        pairs.push(("prefix".into(), prefix.to_string()));
    }
    if !token.is_empty() {
        pairs.push(("continuation-token".into(), token.to_string()));
    }
    pairs.sort();
    let query = pairs
        .iter()
        .map(|(k, v)| format!("{}={}", uri_encode(k, false), uri_encode(v, false)))
        .collect::<Vec<_>>()
        .join("&");
    let v4 = SigV4::new(access, secret, port, now_ms());
    let (auth, amz_date, hash) = v4.auth_header("GET", &format!("/{bucket}"), &query);
    let xml = curl_get(port, &format!("/{bucket}?{query}"), &auth, &amz_date, &hash)?;
    Ok(parse_objects(&xml))
}

/// 预签名 URL（GET，默认 1h；纯签名计算，不发请求）
pub fn presign(
    port: u16,
    access: &str,
    secret: &str,
    bucket: &str,
    key: &str,
    expires: u32,
) -> Result<String, String> {
    if bucket.contains('/') || bucket.contains("..") || bucket.trim() != bucket || bucket.is_empty()
    {
        return Err(format!("非法桶名: {bucket}"));
    }
    if expires == 0 || expires > 604800 {
        return Err("有效期需在 1s ~ 7d 之间".into());
    }
    let v4 = SigV4::new(access, secret, port, now_ms());
    let scope = format!("{}/us-east-1/s3/aws4_request", v4.datestamp);
    let credential = format!("{}/{}", access, scope);
    let key_encoded = uri_encode(key, true);
    let canonical_uri = format!("/{bucket}/{key_encoded}");
    let query = [
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256"),
        ("X-Amz-Credential", &credential),
        ("X-Amz-Date", &v4.amz_date),
        ("X-Amz-Expires", &expires.to_string()),
        ("X-Amz-SignedHeaders", "host"),
    ]
    .iter()
    .map(|(k, v)| format!("{}={}", uri_encode(k, false), uri_encode(v, false)))
    .collect::<Vec<_>>()
    .join("&");
    // 预签名 canonical query 需再次按编码后排序（X-Amz-Algorithm 排首位已保证字典序）
    let sig = v4.sign("GET", &canonical_uri, &query, "UNSIGNED-PAYLOAD");
    Ok(format!(
        "http://127.0.0.1:{port}{canonical_uri}?{query}&X-Amz-Signature={sig}"
    ))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_hex_and_uri_encode() {
        assert_eq!(to_hex(&[0x0f, 0xa0]), "0fa0");
        assert_eq!(uri_encode("a b+c", false), "a%20b%2Bc");
        assert_eq!(uri_encode("a/b", false), "a%2Fb");
        assert_eq!(uri_encode("a/b", true), "a/b");
        assert_eq!(uri_encode("文档.txt", true), "%E6%96%87%E6%A1%A3.txt");
    }

    #[test]
    fn test_amz_dates() {
        // 2026-11-01 00:00:00 UTC = 1793491200s
        let (amz, date) = amz_dates(1793491200000);
        assert_eq!(date, "20261101");
        assert_eq!(amz, "20261101T000000Z");
    }

    #[test]
    fn test_xml_parse() {
        let xml = r#"<?xml version="1.0"?><ListAllMyBucketsResult><Owner><ID>x</ID><DisplayName>me</DisplayName></Owner><Buckets><Bucket><Name>photos</Name></Bucket><Bucket><Name>docs &amp; stuff</Name></Bucket></Buckets></ListAllMyBucketsResult>"#;
        assert_eq!(parse_buckets(xml), vec!["photos", "docs & stuff"]);

        let obj_xml = r#"<ListBucketResult><IsTruncated>true</IsTruncated><NextContinuationToken>tok123</NextContinuationToken><Contents><Key>a.txt</Key><Size>12</Size><LastModified>2026-10-01T00:00:00.000Z</LastModified></Contents><Contents><Key>dir/b.bin</Key><Size>4096</Size><LastModified>2026-10-02T00:00:00.000Z</LastModified></Contents></ListBucketResult>"#;
        let page = parse_objects(obj_xml);
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[0].key, "a.txt");
        assert_eq!(page.items[1].size, 4096);
        assert!(page.truncated);
        assert_eq!(page.next_token.as_deref(), Some("tok123"));
        let empty =
            parse_objects("<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>");
        assert!(empty.items.is_empty() && !empty.truncated);
    }

    #[test]
    fn test_presign_shape() {
        let url = presign(
            9000,
            "minioadmin",
            "minioadmin",
            "photos",
            "dir/a b.txt",
            3600,
        )
        .unwrap();
        assert!(url.starts_with("http://127.0.0.1:9000/photos/dir/a%20b.txt?"));
        assert!(url.contains("X-Amz-Algorithm=AWS4-HMAC-SHA256"));
        assert!(url.contains("X-Amz-Signature="));
        assert!(presign(9000, "a", "b", "photos", "k", 0).is_err());
        assert!(presign(9000, "a", "b", "photos", "k", 604801).is_err());
        assert!(presign(9000, "a", "b", "../etc", "k", 3600).is_err());
    }
}

// ---------- Tauri 命令 ----------

#[tauri::command(async)]
pub fn s3_buckets(port: u16, access: String, secret: String) -> Result<Vec<String>, String> {
    list_buckets(port, &access, &secret)
}

#[tauri::command(async)]
pub fn s3_objects(
    port: u16,
    access: String,
    secret: String,
    bucket: String,
    prefix: String,
    token: String,
    max_keys: u32,
) -> Result<S3ObjectPage, String> {
    list_objects(port, &access, &secret, &bucket, &prefix, &token, max_keys)
}

#[tauri::command(async)]
pub fn s3_presign(
    port: u16,
    access: String,
    secret: String,
    bucket: String,
    key: String,
    expires: u32,
) -> Result<String, String> {
    presign(port, &access, &secret, &bucket, &key, expires)
}
