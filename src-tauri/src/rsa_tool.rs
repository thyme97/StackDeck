//! RSA 非对称加密（KitBox 补齐，P2）：密钥对生成（PKCS#8 PEM）、
//! 公钥加密 / 私钥解密（PKCS#1 v1.5）、私钥签名 / 公钥验签（SHA-256）。
//!
//! PEM 格式兼容 OpenSSL（-----BEGIN PUBLIC KEY/PRIVATE KEY-----），
//! 可与 openssl / 其他语言互操作。

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rsa::pkcs1::DecodeRsaPrivateKey as _;
use rsa::pkcs1v15::{Signature, SigningKey, VerifyingKey};
use rsa::pkcs8::DecodePublicKey as _;
use rsa::pkcs8::EncodePrivateKey as _;
use rsa::pkcs8::EncodePublicKey as _;
use rsa::pkcs8::LineEnding;
use rsa::signature::{SignatureEncoding, Signer, Verifier};
use rsa::{RsaPrivateKey, RsaPublicKey};
use sha2::Sha256;

/// 生成 RSA 密钥对，返回 (私钥 PEM PKCS#8, 公钥 PEM SPKI)
pub fn generate_pair(bits: usize) -> Result<(String, String), String> {
    if !matches!(bits, 1024 | 2048 | 3072 | 4096) {
        return Err(format!("不支持的密钥长度: {bits}（1024/2048/3072/4096）"));
    }
    let mut rng = rand::thread_rng();
    let priv_key = RsaPrivateKey::new(&mut rng, bits).map_err(|e| format!("生成失败: {e}"))?;
    let pub_key = RsaPublicKey::from(&priv_key);
    let sk = priv_key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|e| e.to_string())?;
    let pk = pub_key
        .to_public_key_pem(LineEnding::LF)
        .map_err(|e| e.to_string())?;
    Ok((sk.to_string(), pk))
}

fn parse_private_key(pem: &str) -> Result<RsaPrivateKey, String> {
    let trimmed = pem.trim();
    // 同时兼容 PKCS#8（BEGIN PRIVATE KEY）与 PKCS#1（BEGIN RSA PRIVATE KEY）
    if trimmed.contains("BEGIN RSA PRIVATE KEY") {
        RsaPrivateKey::from_pkcs1_pem(trimmed).map_err(|e| format!("PKCS#1 私钥解析失败: {e}"))
    } else {
        rsa::pkcs8::DecodePrivateKey::from_pkcs8_pem(trimmed)
            .map_err(|e| format!("PKCS#8 私钥解析失败: {e}"))
    }
}

fn parse_public_key(pem: &str) -> Result<RsaPublicKey, String> {
    // 公钥统一 SPKI（BEGIN PUBLIC KEY）格式；PKCS#1 公钥少见，不支持
    RsaPublicKey::from_public_key_pem(pem.trim()).map_err(|e| format!("公钥解析失败: {e}"))
}

/// 公钥加密（PKCS#1 v1.5）→ base64
pub fn encrypt(text: &str, public_pem: &str) -> Result<String, String> {
    let pub_key = parse_public_key(public_pem)?;
    let mut rng = rand::thread_rng();
    let ct = pub_key
        .encrypt(&mut rng, rsa::Pkcs1v15Encrypt, text.as_bytes())
        .map_err(|e| format!("加密失败: {e}"))?;
    Ok(B64.encode(ct))
}

/// 私钥解密（base64 密文）→ 明文
pub fn decrypt(cipher_b64: &str, private_pem: &str) -> Result<String, String> {
    let priv_key = parse_private_key(private_pem)?;
    let data = B64
        .decode(cipher_b64.trim())
        .map_err(|e| format!("base64 解码失败: {e}"))?;
    let pt = priv_key
        .decrypt(rsa::Pkcs1v15Encrypt, &data)
        .map_err(|_| "解密失败（密文与私钥不匹配）".to_string())?;
    String::from_utf8(pt).map_err(|_| "解密结果不是合法 UTF-8".into())
}

/// 私钥签名（SHA-256 + PKCS#1 v1.5）→ base64
pub fn sign(text: &str, private_pem: &str) -> Result<String, String> {
    let priv_key = parse_private_key(private_pem)?;
    let signing = SigningKey::<Sha256>::new(priv_key);
    let sig = signing.sign(text.as_bytes());
    // 注意：SignatureEncoding::to_string() 输出 hex，不是 base64——自行编码保持统一
    Ok(B64.encode(sig.to_vec()))
}

/// 公钥验签 → 是否有效
pub fn verify(text: &str, signature_b64: &str, public_pem: &str) -> Result<bool, String> {
    let pub_key = parse_public_key(public_pem)?;
    let sig_bytes = B64
        .decode(signature_b64.trim())
        .map_err(|e| format!("签名 base64 解码失败: {e}"))?;
    let sig =
        Signature::try_from(sig_bytes.as_slice()).map_err(|e| format!("签名格式非法: {e}"))?;
    let verifying = VerifyingKey::<Sha256>::new(pub_key);
    Ok(verifying.verify(text.as_bytes(), &sig).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    // 测试用 1024 位（快）；UI 仅提供 2048/4096
    fn pair() -> (String, String) {
        generate_pair(1024).unwrap()
    }

    #[test]
    fn test_generate_pair_pem_shape() {
        let (sk, pk) = pair();
        assert!(sk.contains("BEGIN PRIVATE KEY"));
        assert!(sk.contains("END PRIVATE KEY"));
        assert!(pk.contains("BEGIN PUBLIC KEY"));
        assert!(pk.contains("END PUBLIC KEY"));
        assert!(generate_pair(777).is_err());
    }

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let (sk, pk) = pair();
        let msg = "RSA 加密测试 hello 世界 123";
        let ct = encrypt(msg, &pk).unwrap();
        assert_eq!(decrypt(&ct, &sk).unwrap(), msg);
        // 两次加密密文不同（PKCS#1 v1.5 随机填充）
        let ct2 = encrypt(msg, &pk).unwrap();
        assert_ne!(ct, ct2);
        assert_eq!(decrypt(&ct2, &sk).unwrap(), msg);
        // 错误私钥解密失败
        let (sk2, _) = pair();
        assert!(decrypt(&ct, &sk2).is_err());
        // 坏 b64
        assert!(decrypt("!!!", &sk).is_err());
    }

    #[test]
    fn test_sign_verify() {
        let (sk, pk) = pair();
        let msg = "待签名内容 signature test";
        let sig = sign(msg, &sk).unwrap();
        assert!(verify(msg, &sig, &pk).unwrap());
        // 篡改内容验签失败
        assert!(!verify(&(msg.to_owned() + "x"), &sig, &pk).unwrap());
        // 篡改签名验签失败（前 4 字符替换）
        let broken = format!("AAAA{}", &sig[4..]);
        assert!(!verify(msg, &broken, &pk).unwrap());
        // 错误公钥验签失败
        let (_, pk2) = pair();
        assert!(!verify(msg, &sig, &pk2).unwrap());
    }

    #[test]
    fn test_parse_errors() {
        let (_, pk) = pair();
        assert!(encrypt("x", "not a pem").is_err());
        assert!(decrypt("AAAA", "not a pem").is_err());
        assert!(sign("x", "not a pem").is_err());
        // 3 字节伪签名 try_from 合法但验签为 false
        assert!(!verify("x", "AAAA", &pk).unwrap());
        // 公钥当私钥用 → 失败
        assert!(decrypt("AAAA", &pk).is_err());
    }
}

#[tauri::command(async)]
pub fn rsa_generate(bits: u16) -> Result<(String, String), String> {
    generate_pair(bits as usize)
}

#[tauri::command(async)]
pub fn rsa_encrypt(text: String, public_pem: String) -> Result<String, String> {
    encrypt(&text, &public_pem)
}

#[tauri::command(async)]
pub fn rsa_decrypt(cipher_b64: String, private_pem: String) -> Result<String, String> {
    decrypt(&cipher_b64, &private_pem)
}

#[tauri::command(async)]
pub fn rsa_sign(text: String, private_pem: String) -> Result<String, String> {
    sign(&text, &private_pem)
}

#[tauri::command(async)]
pub fn rsa_verify(text: String, signature_b64: String, public_pem: String) -> Result<bool, String> {
    verify(&text, &signature_b64, &public_pem)
}
