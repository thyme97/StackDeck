//! 工具箱后端（参考 KitBox 移植，去掉密钥库管理）：
//! 哈希/HMAC、AES-256-GCM、假数据生成、密码/随机密钥、雪花 ID、文件哈希/Base64、保存 PNG。

use std::io::Read;
use std::path::Path;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::json;

fn hex_bytes(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len() * 2);
    for b in data {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

// ---------------------------------------------------------------------------
// 摘要 / HMAC
// ---------------------------------------------------------------------------

#[tauri::command(async)]
pub fn hash_text(text: String, algo: String) -> Result<String, String> {
    use sha2::Digest;
    let bytes = text.as_bytes();
    let out = match algo.as_str() {
        "md5" => {
            use md5::Md5;
            hex_bytes(&Md5::digest(bytes))
        }
        "sha1" => {
            use sha1::Sha1;
            hex_bytes(&Sha1::digest(bytes))
        }
        "sha224" => hex_bytes(&sha2::Sha224::digest(bytes)),
        "sha256" => hex_bytes(&sha2::Sha256::digest(bytes)),
        "sha384" => hex_bytes(&sha2::Sha384::digest(bytes)),
        "sha512" => hex_bytes(&sha2::Sha512::digest(bytes)),
        _ => return Err(format!("不支持的算法: {algo}")),
    };
    Ok(out)
}

#[tauri::command(async)]
pub fn hmac_text(text: String, key: String, algo: String) -> Result<String, String> {
    use hmac::{Hmac, Mac};
    let key = key.as_bytes();
    let msg = text.as_bytes();
    let out = match algo.as_str() {
        "sha256" | "" => {
            let mut mac =
                Hmac::<sha2::Sha256>::new_from_slice(key).map_err(|e| e.to_string())?;
            mac.update(msg);
            hex_bytes(&mac.finalize().into_bytes())
        }
        "sha512" => {
            let mut mac =
                Hmac::<sha2::Sha512>::new_from_slice(key).map_err(|e| e.to_string())?;
            mac.update(msg);
            hex_bytes(&mac.finalize().into_bytes())
        }
        "sha1" => {
            let mut mac = Hmac::<sha1::Sha1>::new_from_slice(key).map_err(|e| e.to_string())?;
            mac.update(msg);
            hex_bytes(&mac.finalize().into_bytes())
        }
        "md5" => {
            let mut mac = Hmac::<md5::Md5>::new_from_slice(key).map_err(|e| e.to_string())?;
            mac.update(msg);
            hex_bytes(&mac.finalize().into_bytes())
        }
        _ => return Err(format!("不支持的 HMAC 算法: {algo}")),
    };
    Ok(out)
}

// ---------------------------------------------------------------------------
// AES-256-GCM（key 任意文本 → SHA-256 派生 32 字节；nonce 随机 12 字节，前缀拼接后 base64）
// ---------------------------------------------------------------------------

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

fn derive_key(key: &str) -> [u8; 32] {
    use sha2::Digest;
    let d = sha2::Sha256::digest(key.as_bytes());
    let mut out = [0u8; 32];
    out.copy_from_slice(&d);
    out
}

#[tauri::command(async)]
pub fn aes_gcm_encrypt(text: String, key: String) -> Result<String, String> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};

    let key_bytes = derive_key(&key);
    let cipher = Aes256Gcm::new_from_slice(&key_bytes).map_err(|e| e.to_string())?;
    let mut nonce_bytes = [0u8; 12];
    rand::rng().fill(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ct = cipher
        .encrypt(nonce, text.as_bytes())
        .map_err(|e| format!("加密失败: {e}"))?;
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(B64.encode(out))
}

#[tauri::command(async)]
pub fn aes_gcm_decrypt(cipher_b64: String, key: String) -> Result<String, String> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};

    let data = B64
        .decode(cipher_b64.trim())
        .map_err(|e| format!("密文不是合法 Base64: {e}"))?;
    if data.len() < 12 + 16 {
        return Err("密文过短（需要 nonce 12B + tag 16B）".into());
    }
    let key_bytes = derive_key(&key);
    let cipher = Aes256Gcm::new_from_slice(&key_bytes).map_err(|e| e.to_string())?;
    let nonce = Nonce::from_slice(&data[..12]);
    let pt = cipher
        .decrypt(nonce, &data[12..])
        .map_err(|_| "解密失败：密钥不匹配或密文损坏".to_string())?;
    String::from_utf8(pt).map_err(|_| "解密结果不是 UTF-8 文本".into())
}

// ---------------------------------------------------------------------------
// 假数据生成（全部随机合成，校验位按规范计算）
// ---------------------------------------------------------------------------

use rand::Rng;

fn random_range(rng: &mut impl Rng, lo: usize, hi: usize) -> usize {
    rng.random_range(lo..hi)
}

fn pick<'a>(rng: &mut impl Rng, items: &'a [&'a str]) -> &'a str {
    items[random_range(rng, 0, items.len())]
}

/// GB 11643 身份证校验位（MOD 11-2）
pub fn id_card_check_digit(body17: &str) -> Option<char> {
    if body17.len() != 17 || !body17.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let weights = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];
    let map = ['1', '0', 'X', '9', '8', '7', '6', '5', '4', '3', '2'];
    let sum: u32 = body17
        .chars()
        .zip(weights.iter())
        .map(|(c, w)| c.to_digit(10).unwrap_or(0) * w)
        .sum();
    Some(map[(sum % 11) as usize])
}

/// Luhn 校验位
pub fn luhn_check_digit(body: &str) -> Option<char> {
    if body.is_empty() || !body.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // 校验位补在末尾后，body 从右数第 2 位起（含）每隔一位加倍。
    // 等价于：body 左起索引 i，若 (len - i) 为奇数（其右移一位后的完整位置为偶数）则加倍。
    let mut sum = 0u32;
    for (i, c) in body.chars().enumerate() {
        let mut d = c.to_digit(10)?;
        if (body.len() - i) % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
    }
    char::from_digit((10 - sum % 10) % 10, 10)
}

fn fake_id_card(rng: &mut impl Rng) -> String {
    let regions = [
        "110105", "310115", "440305", "330106", "510107", "420102", "610113",
    ];
    let region = pick(rng, &regions);
    let year = random_range(rng, 1960, 2006);
    let month = random_range(rng, 1, 13);
    let day = random_range(rng, 1, 29);
    let seq = random_range(rng, 1, 1000);
    let body = format!("{region}{year:04}{month:02}{day:02}{seq:03}");
    let check = id_card_check_digit(&body).unwrap_or('0');
    format!("{body}{check}")
}

fn fake_phone(rng: &mut impl Rng) -> String {
    let prefixes = [
        "130", "131", "135", "136", "138", "139", "150", "151", "158", "159", "186", "187", "188",
        "199", "177", "133",
    ];
    let prefix = pick(rng, &prefixes);
    let rest: String = (0..8)
        .map(|_| char::from_digit(random_range(rng, 0, 10) as u32, 10).unwrap())
        .collect();
    format!("{prefix}{rest}")
}

fn fake_name(rng: &mut impl Rng) -> String {
    let surnames = [
        "王", "李", "张", "刘", "陈", "杨", "赵", "黄", "周", "吴", "徐", "孙", "胡", "朱", "高",
        "林", "何", "郭", "马", "罗",
    ];
    let given = [
        "伟", "芳", "娜", "秀英", "敏", "静", "丽", "强", "磊", "军", "洋", "勇", "艳", "杰",
        "娟", "涛", "明", "超", "秀兰", "霞",
    ];
    format!("{}{}", pick(rng, &surnames), pick(rng, &given))
}

fn fake_email(rng: &mut impl Rng) -> String {
    let domains = ["example.com", "test.local", "mail.dev", "demo.io"];
    let name: String = (0..8)
        .map(|_| {
            (b'a' + random_range(rng, 0, 26) as u8) as char
        })
        .collect();
    format!("{name}@{}", pick(rng, &domains))
}

fn fake_bankcard(rng: &mut impl Rng) -> String {
    // 62 开头（银联），长度 16~19
    let len = random_range(rng, 16, 20);
    let mut body = String::from("62");
    while body.len() < len - 1 {
        body.push(char::from_digit(random_range(rng, 0, 10) as u32, 10).unwrap());
    }
    let check = luhn_check_digit(&body).unwrap_or('0');
    format!("{body}{check}")
}

fn fake_ipv4(rng: &mut impl Rng) -> String {
    // 避开 0/10/127/255 等特殊段
    let seg = |rng: &mut dyn FnMut() -> usize| rng();
    let _ = seg;
    loop {
        let a = random_range(rng, 1, 224);
        if a == 10 || a == 127 {
            continue;
        }
        let b = random_range(rng, 0, 256);
        let c = random_range(rng, 0, 256);
        let d = random_range(rng, 1, 255);
        return format!("{a}.{b}.{c}.{d}");
    }
}

fn fake_mac(rng: &mut impl Rng) -> String {
    // 本地管理位（第一个字节 bit1=1）且单播（bit0=0）：0x02 起
    let second = random_range(rng, 0, 256);
    let bytes: Vec<String> = std::iter::once(0x02u32)
        .chain(std::iter::once(second as u32))
        .chain((0..4).map(|_| random_range(rng, 0, 256) as u32))
        .map(|b| format!("{b:02X}"))
        .collect();
    bytes.join(":")
}

#[tauri::command(async)]
pub fn fake_data(kind: String, count: usize) -> Result<Vec<String>, String> {
    if count == 0 || count > 1000 {
        return Err("数量需在 1~1000 之间".into());
    }
    let mut rng = rand::rng();
    Ok((0..count)
        .map(|_| match kind.as_str() {
            "idcard" => fake_id_card(&mut rng),
            "phone" => fake_phone(&mut rng),
            "name" => fake_name(&mut rng),
            "email" => fake_email(&mut rng),
            "bankcard" => fake_bankcard(&mut rng),
            "ipv4" => fake_ipv4(&mut rng),
            "mac" => fake_mac(&mut rng),
            _ => String::new(),
        })
        .collect())
}

// ---------------------------------------------------------------------------
// 密码 / 随机密钥
// ---------------------------------------------------------------------------

#[tauri::command(async)]
pub fn password_gen(
    length: usize,
    upper: bool,
    lower: bool,
    digits: bool,
    symbols: bool,
    exclude_ambiguous: bool,
) -> Result<String, String> {
    if !(4..=128).contains(&length) {
        return Err("长度需在 4~128 之间".into());
    }
    let mut pool: Vec<char> = vec![];
    if upper {
        pool.extend("ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars());
    }
    if lower {
        pool.extend("abcdefghijklmnopqrstuvwxyz".chars());
    }
    if digits {
        pool.extend("0123456789".chars());
    }
    if symbols {
        pool.extend("!@#$%^&*()-_=+[]{};:,.?".chars());
    }
    if exclude_ambiguous {
        pool.retain(|c| !"Il1O0o".contains(*c));
    }
    if pool.is_empty() {
        return Err("至少选择一种字符类型".into());
    }
    let mut rng = rand::rng();
    Ok((0..length)
        .map(|_| pool[random_range(&mut rng, 0, pool.len())])
        .collect())
}

#[tauri::command(async)]
pub fn random_bytes(bytes: usize, encoding: String) -> Result<String, String> {
    if !(1..=1024).contains(&bytes) {
        return Err("字节数需在 1~1024 之间".into());
    }
    let mut buf = vec![0u8; bytes];
    rand::rng().fill(&mut buf[..]);
    Ok(if encoding == "hex" {
        hex_bytes(&buf)
    } else {
        B64.encode(&buf)
    })
}

// ---------------------------------------------------------------------------
// 雪花 ID（兼容 Twitter/MyBatis-Plus 纪元 1288834974657）
// ---------------------------------------------------------------------------

pub fn snowflake_parts(id: u64) -> (u64, u64, u64, u64) {
    let ts = (id >> 22) + 1288834974657;
    let dc = (id >> 17) & 0x1F;
    let worker = (id >> 12) & 0x1F;
    let seq = id & 0xFFF;
    (ts, dc, worker, seq)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnowflakeInfo {
    pub id: u64,
    pub timestamp_ms: u64,
    pub datetime: String,
    pub datacenter_id: u64,
    pub worker_id: u64,
    pub sequence: u64,
}

fn ms_to_datetime_str(ms: u64) -> String {
    // 简单转换为 UTC 字符串（无 chrono 依赖）
    let secs = ms / 1000;
    let days = secs / 86400;
    let rem = secs % 86400;
    let h = rem / 3600;
    let m = (rem % 3600) / 60;
    let s = rem % 60;
    // civil from days (Howard Hinnant 算法)
    let z = days as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if mth <= 2 { y + 1 } else { y };
    format!("{year:04}-{mth:02}-{d:02} {h:02}:{m:02}:{s:02} UTC")
}

#[tauri::command(async)]
pub fn snowflake_gen(count: usize, worker_id: u64, datacenter_id: u64) -> Result<Vec<u64>, String> {
    if !(1..=1000).contains(&count) {
        return Err("数量需在 1~1000 之间".into());
    }
    if worker_id > 31 || datacenter_id > 31 {
        return Err("worker/datacenter id 需在 0~31".into());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Ok((0..count as u64)
        .map(|i| {
            let ts = now - 1288834974657;
            (ts << 22) | (datacenter_id << 17) | (worker_id << 12) | (i & 0xFFF)
        })
        .collect())
}

#[tauri::command(async)]
pub fn snowflake_parse(id: u64) -> SnowflakeInfo {
    let (ts, dc, worker, seq) = snowflake_parts(id);
    SnowflakeInfo {
        id,
        timestamp_ms: ts,
        datetime: ms_to_datetime_str(ts),
        datacenter_id: dc,
        worker_id: worker,
        sequence: seq,
    }
}

// ---------------------------------------------------------------------------
// 文件哈希 / 文件 Base64
// ---------------------------------------------------------------------------

fn file_digest(path: &str, algo: &str) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 65536];
    use sha2::Digest;
    macro_rules! run {
        ($ty:ty) => {{
            let mut hasher = <$ty>::new();
            loop {
                let n = f.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
            hex_bytes(&hasher.finalize())
        }};
    }
    Ok(match algo {
        "md5" => {
            use md5::Md5;
            run!(Md5)
        }
        "sha1" => {
            use sha1::Sha1;
            run!(Sha1)
        }
        "sha256" | "" => run!(sha2::Sha256),
        "sha512" => run!(sha2::Sha512),
        _ => return Err(format!("不支持的算法: {algo}")),
    })
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileHashEntry {
    pub path: String,
    pub hash: String,
    pub ok: bool,
}

/// 批量文件哈希（KitBox 文件批量校验）
#[tauri::command(async)]
pub fn files_hash_batch(paths: Vec<String>, algo: String) -> Result<Vec<FileHashEntry>, String> {
    if paths.is_empty() || paths.len() > 100 {
        return Err("文件数需在 1~100 之间".into());
    }
    Ok(paths
        .iter()
        .map(|p| match file_digest(p, &algo) {
            Ok(h) => FileHashEntry { path: p.clone(), hash: h, ok: true },
            Err(e) => FileHashEntry { path: p.clone(), hash: format!("ERROR: {e}"), ok: false },
        })
        .collect())
}

/// 生成 GNU 格式校验清单文本（.sha256 等）
#[tauri::command(async)]
pub fn checksum_manifest(entries: Vec<FileHashEntry>, algo: String) -> Result<String, String> {
    let mut lines = vec![];
    for e in &entries {
        if e.ok {
            lines.push(format!("{}  {}", e.hash, e.path));
        }
    }
    Ok(lines.join("\n"))
}

/// 按清单校验：期望 hash 与实际 hash 比对
#[tauri::command(async)]
pub fn checksum_verify(entries: Vec<FileHashEntry>, expected: Vec<(String, String)>) -> Result<Vec<serde_json::Value>, String> {
    let _ = entries;
    let mut out = vec![];
    for (path, expected_hash) in &expected {
        match file_digest(path, &algo_from_manifest(expected_hash)) {
            Ok(actual) => out.push(json!({ "path": path, "expected": expected_hash, "actual": actual, "ok": actual == *expected_hash })),
            Err(e) => out.push(json!({ "path": path, "ok": false, "error": e })),
        }
    }
    Ok(out)
}

fn algo_from_manifest(hash: &str) -> &'static str {
    match hash.len() {
        32 => "md5",
        40 => "sha1",
        64 => "sha256",
        128 => "sha512",
        _ => "sha256",
    }
}

#[tauri::command(async)]
pub fn file_hash(path: String, algo: String) -> Result<serde_json::Value, String> {
    if !Path::new(&path).is_file() {
        return Err(format!("不是文件: {path}"));
    }
    let hash = file_digest(&path, &algo)?;
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(serde_json::json!({ "path": path, "algo": algo, "hash": hash, "size": size }))
}

fn guess_mime(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

#[tauri::command(async)]
pub fn file_base64(path: String, data_uri: bool) -> Result<serde_json::Value, String> {
    let p = Path::new(&path);
    if !p.is_file() {
        return Err(format!("不是文件: {path}"));
    }
    let meta = std::fs::metadata(p).map_err(|e| e.to_string())?;
    if meta.len() > 10 * 1024 * 1024 {
        return Err("文件超过 10MB，拒绝编码".into());
    }
    let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
    let b64 = B64.encode(&bytes);
    let result = if data_uri {
        format!("data:{};base64,{b64}", guess_mime(&path))
    } else {
        b64
    };
    Ok(serde_json::json!({ "path": path, "size": meta.len(), "base64": result }))
}

// ---------------------------------------------------------------------------
// 保存 PNG（data URL → 文件对话框保存）
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn save_png_base64(app: tauri::AppHandle, data_url: String, default_name: String) -> Result<String, String> {
    use tauri_plugin_dialog::DialogExt;
    let b64 = data_url
        .split(",")
        .nth(1)
        .ok_or_else(|| "不是 data URL".to_string())?;
    let bytes = B64.decode(b64.trim()).map_err(|e| e.to_string())?;
    let path = app
        .dialog()
        .file()
        .set_file_name(&default_name)
        .add_filter("PNG", &["png"])
        .blocking_save_file();
    let Some(path) = path else {
        return Err("已取消".into());
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id_card_check_digit() {
        // 已知有效号码：11010519491231002X
        assert_eq!(id_card_check_digit("11010519491231002"), Some('X'));
        assert_eq!(id_card_check_digit("110105194912310021"), None); // 18 位不是 17
        assert_eq!(id_card_check_digit("abc"), None);
    }

    #[test]
    fn test_luhn() {
        // 4111111111111111 有效
        assert_eq!(luhn_check_digit("411111111111111"), Some('1'));
        assert_eq!(luhn_check_digit(""), None);
        assert_eq!(luhn_check_digit("12a"), None);
    }

    #[test]
    fn test_hash_text() {
        assert_eq!(
            hash_text("abc".into(), "md5".into()).unwrap(),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(
            hash_text("abc".into(), "sha256".into()).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(hash_text("x".into(), "nope".into()).is_err());
    }

    #[test]
    fn test_hmac_sha256() {
        // RFC 4231 test case 1 的变体（key=key, msg=hello 手算验证 hex 长度）
        let out = hmac_text("hello".into(), "secret".into(), "sha256".into()).unwrap();
        assert_eq!(out.len(), 64);
        let out2 = hmac_text("hello".into(), "secret".into(), "sha256".into()).unwrap();
        assert_eq!(out, out2, "HMAC 应确定性");
    }

    #[test]
    fn test_aes_roundtrip() {
        let ct = aes_gcm_encrypt("敏感数据 hello 世界".into(), "my-passphrase".into()).unwrap();
        assert!(ct.len() > 20);
        let pt = aes_gcm_decrypt(ct, "my-passphrase".into()).unwrap();
        assert_eq!(pt, "敏感数据 hello 世界");
        // 错误 key 解密失败
        assert!(aes_gcm_decrypt(
            aes_gcm_encrypt("x".into(), "k1".into()).unwrap(),
            "k2".into()
        )
        .is_err());
    }

    #[test]
    fn test_fake_data_formats() {
        let ids = fake_data("idcard".into(), 20).unwrap();
        assert_eq!(ids.len(), 20);
        for id in &ids {
            assert_eq!(id.len(), 18, "{id}");
            assert_eq!(id_card_check_digit(&id[..17]), id.chars().last(), "校验位 {}", id);
        }
        for phone in fake_data("phone".into(), 10).unwrap() {
            assert_eq!(phone.len(), 11);
            assert!(phone.starts_with('1'));
        }
        for card in fake_data("bankcard".into(), 10).unwrap() {
            assert!((16..=19).contains(&card.len()));
            let body = &card[..card.len() - 1];
            assert_eq!(luhn_check_digit(body), card.chars().last());
        }
        for mac in fake_data("mac".into(), 5).unwrap() {
            let first = u8::from_str_radix(mac.split(':').next().unwrap(), 16).unwrap();
            assert_eq!(first & 0x03, 0x02, "本地管理位 + 单播位");
        }
    }

    #[test]
    fn test_password_gen() {
        let p = password_gen(16, true, true, true, false, true).unwrap();
        assert_eq!(p.chars().count(), 16);
        assert!(!p.contains('l') && !p.contains('1') && !p.contains('O') && !p.contains('0'));
        assert!(password_gen(16, false, false, false, false, false).is_err());
        assert!(password_gen(2, true, true, true, true, false).is_err());
    }

    #[test]
    fn test_snowflake_roundtrip() {
        let ids = snowflake_gen(3, 1, 2).unwrap();
        assert_eq!(ids.len(), 3);
        let info = snowflake_parse(ids[0]);
        assert_eq!(info.worker_id, 1);
        assert_eq!(info.datacenter_id, 2);
        // 时间戳应接近现在（60 秒内）
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        assert!(info.timestamp_ms + 60_000 > now && info.timestamp_ms < now + 60_000);
        assert!(info.datetime.contains('-'));
    }

    #[test]
    fn test_file_hash_and_base64() {
        let tmp = std::env::temp_dir().join("stackdeck_tools_test.txt");
        std::fs::write(&tmp, "hello").unwrap();
        let r = file_hash(tmp.to_string_lossy().into_owned(), "sha256".into()).unwrap();
        assert_eq!(
            r["hash"].as_str().unwrap(),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        let b64 = file_base64(tmp.to_string_lossy().into_owned(), false).unwrap();
        assert_eq!(b64["base64"].as_str().unwrap(), "aGVsbG8=");
        let uri = file_base64(tmp.to_string_lossy().into_owned(), true).unwrap();
        assert!(uri["base64"].as_str().unwrap().starts_with("data:"));
        let _ = std::fs::remove_file(&tmp);
    }
}
