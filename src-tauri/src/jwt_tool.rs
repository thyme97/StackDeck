//! JWT 解码器（P2，DevToys / 日常工作流）——零新依赖（base64 + serde_json）。
//!
//! 只解码不验签（签名校验需要密钥/公钥，明确提示）；exp/iat/nbf 时间戳人性化展示。

use base64::Engine;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JwtInfo {
    pub header: String,
    pub payload: String,
    pub signature: String,
    /// 时间戳声明的人性化说明（exp/iat/nbf）
    pub claims_time: Vec<(String, String, bool)>, // (声明, 人性化文本, 已过期)
    pub expired: bool,
}

/// base64url 无填充解码（纯函数）
pub fn b64url_decode(part: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(part.trim())
        .map_err(|e| format!("base64url 解码失败: {e}"))
}

/// 三段式拆分与格式校验（纯函数）
pub fn split_token(token: &str) -> Result<(&str, &str, &str), String> {
    let t = token.trim();
    let parts: Vec<&str> = t.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty()) {
        return Err("JWT 应为 header.payload.signature 三段式".into());
    }
    Ok((parts[0], parts[1], parts[2]))
}

fn to_pretty_json(raw: &[u8]) -> Result<String, String> {
    let v: serde_json::Value =
        serde_json::from_slice(raw).map_err(|_| "段内容不是合法 JSON".to_string())?;
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

fn human_ts(v: &serde_json::Value) -> Option<(String, bool)> {
    let ts = v.as_i64()?;
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let expired = ts < now;
    // 无 chrono 依赖：简单格式化 UTC（YYYY-MM-DD HH:MM）
    let days = ts.div_euclid(86400);
    let secs = ts.rem_euclid(86400);
    let (h, mi, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    // civil_from_days（Howard Hinnant 算法，无第三方依赖）
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    Some((
        format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02} UTC"),
        expired,
    ))
}

/// 解码 JWT（不验签）
pub fn decode(token: &str) -> Result<JwtInfo, String> {
    let (h, p, sig) = split_token(token)?;
    let header = to_pretty_json(&b64url_decode(h)?)?;
    let payload_raw = b64url_decode(p)?;
    let payload = to_pretty_json(&payload_raw)?;
    let payload_json: serde_json::Value = serde_json::from_slice(&payload_raw)
        .map_err(|_| "payload 不是合法 JSON".to_string())?;

    let mut claims_time = vec![];
    let mut expired = false;
    for key in ["exp", "iat", "nbf"] {
        if let Some(v) = payload_json.get(key) {
            if let Some((text, is_expired)) = human_ts(v) {
                if key == "exp" && is_expired {
                    expired = true;
                }
                claims_time.push((key.to_string(), text, is_expired));
            }
        }
    }

    Ok(JwtInfo {
        header,
        payload,
        signature: sig.to_string(),
        claims_time,
        expired,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_hs256_token() {
        // header {"alg":"HS256","typ":"JWT"} / payload {"sub":"u1","exp":4102444800}
        let enc = |b: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b);
        let token = format!(
            "{}.{}.{}",
            enc(br#"{"alg":"HS256","typ":"JWT"}"#),
            enc(br#"{"sub":"u1","exp":4102444800}"#),
            enc(b"fake-sig")
        );
        let info = decode(&token).unwrap();
        assert!(info.header.contains("HS256"));
        assert!(info.payload.contains("\"u1\""));
        assert_eq!(info.claims_time.len(), 1);
        assert!(!info.expired); // 4102444800 = 2100 年
        assert!(info.claims_time[0].1.contains("UTC"));
    }

    #[test]
    fn test_expired_token() {
        let enc = |b: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b);
        let token = format!(
            "{}.{}.{}",
            enc(br#"{"alg":"HS256"}"#),
            enc(br#"{"exp":1000000000}"#), // 2001 年，已过期
            enc(b"s")
        );
        let info = decode(&token).unwrap();
        assert!(info.expired);
        assert!(info.claims_time[0].1.contains("2001"));
    }

    #[test]
    fn test_bad_tokens() {
        assert!(decode("not-a-jwt").is_err());
        assert!(decode("a.b").is_err());
        // payload 不是 JSON
        let enc = |b: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b);
        let token = format!("{}.{}.{}", enc(br#"{"alg":"none"}"#), enc(b"plain"), enc(b"s"));
        assert!(decode(&token).is_err());
    }
}

#[tauri::command]
pub fn jwt_decode(token: String) -> Result<JwtInfo, String> {
    decode(&token)
}
