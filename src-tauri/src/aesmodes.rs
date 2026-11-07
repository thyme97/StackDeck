//! AES-CBC / ECB 模式扩展（KitBox 对称加密补齐，P2）。
//! 与 GCM 卡不同：Key/IV 显式输入（hex），Key 支持 128/192/256 位；
//! CBC 输出 = IV 前缀 + 密文（base64），ECB = 纯 PKCS7 密文（base64）。
//! CBC/ECB 基于 aes-gcm 的 aes re-export 手写（镜像源缺 aes/cbc 直依赖，
//! 且避免 cipher 版本地狱）；PKCS7 填充自实现并有 RFC 向量单测。

use aes_gcm::aes::cipher::generic_array::typenum::U16;
use aes_gcm::aes::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use base64::engine::general_purpose::STANDARD as B64;
pub(crate) use base64::engine::general_purpose::STANDARD as B64_SHARED;
use base64::Engine;

/// hex 解码（容忍大小写、空格、0x 前缀）
pub(crate) fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let clean = clean
        .strip_prefix("0x")
        .or_else(|| clean.strip_prefix("0X"))
        .unwrap_or(&clean);
    if clean.is_empty() {
        return Err("hex 为空".into());
    }
    if !clean.len().is_multiple_of(2) {
        return Err("hex 长度必须为偶数".into());
    }
    (0..clean.len() / 2)
        .map(|i| {
            u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).map_err(|e| format!("非法 hex: {e}"))
        })
        .collect()
}

fn encode_hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

/// 解析 key：hex（16/24/32 字节 = AES-128/192/256）
fn parse_key(key_hex: &str) -> Result<Vec<u8>, String> {
    let k = decode_hex(key_hex)?;
    if !matches!(k.len(), 16 | 24 | 32) {
        return Err(format!(
            "Key 需为 16/24/32 字节（AES-128/192/256），当前 {} 字节",
            k.len()
        ));
    }
    Ok(k)
}

fn parse_iv(iv_hex: &str) -> Result<[u8; 16], String> {
    let iv = decode_hex(iv_hex)?;
    if iv.len() != 16 {
        return Err(format!("IV 需为 16 字节，当前 {} 字节", iv.len()));
    }
    let mut out = [0u8; 16];
    out.copy_from_slice(&iv);
    Ok(out)
}

type Block = GenericArray<u8, U16>;

fn encrypt_block(key: &[u8], block: &mut Block) -> Result<(), String> {
    match key.len() {
        16 => aes_gcm::aes::Aes128::new_from_slice(key)
            .map_err(|e| e.to_string())?
            .encrypt_block(block),
        24 => aes_gcm::aes::Aes192::new_from_slice(key)
            .map_err(|e| e.to_string())?
            .encrypt_block(block),
        32 => aes_gcm::aes::Aes256::new_from_slice(key)
            .map_err(|e| e.to_string())?
            .encrypt_block(block),
        n => return Err(format!("非法 Key 长度 {n}")),
    }
    Ok(())
}

fn decrypt_block(key: &[u8], block: &mut Block) -> Result<(), String> {
    match key.len() {
        16 => aes_gcm::aes::Aes128::new_from_slice(key)
            .map_err(|e| e.to_string())?
            .decrypt_block(block),
        24 => aes_gcm::aes::Aes192::new_from_slice(key)
            .map_err(|e| e.to_string())?
            .decrypt_block(block),
        32 => aes_gcm::aes::Aes256::new_from_slice(key)
            .map_err(|e| e.to_string())?
            .decrypt_block(block),
        n => return Err(format!("非法 Key 长度 {n}")),
    }
    Ok(())
}

/// PKCS7 填充（整块也补一整块）
pub fn pkcs7_pad(data: &[u8]) -> Vec<u8> {
    let pad = 16 - (data.len() % 16);
    let mut out = data.to_vec();
    out.extend(std::iter::repeat_n(pad as u8, pad));
    out
}

/// PKCS7 去填充（校验每字节都等于 pad 长度）
pub fn pkcs7_unpad(data: &[u8]) -> Result<&[u8], String> {
    if data.is_empty() || !data.len().is_multiple_of(16) {
        return Err("数据长度不是 16 的倍数".into());
    }
    let pad = *data.last().unwrap() as usize;
    if pad == 0 || pad > 16 || data.len() < pad {
        return Err("PKCS7 填充非法".into());
    }
    if data[data.len() - pad..]
        .iter()
        .any(|b| (*b as usize) != pad)
    {
        return Err("PKCS7 填充非法".into());
    }
    Ok(&data[..data.len() - pad])
}

/// CBC 加密：PKCS7 → 首块 XOR IV → 逐块加密链；输出 = IV + 密文（自包含）
pub fn cbc_encrypt(text: &str, key_hex: &str, iv_hex: &str) -> Result<String, String> {
    let key = parse_key(key_hex)?;
    let iv = parse_iv(iv_hex)?;
    let mut data = pkcs7_pad(text.as_bytes());
    let mut prev = iv;
    for chunk in data.as_chunks_mut::<16>().0 {
        for (b, p) in chunk.iter_mut().zip(prev.iter()) {
            *b ^= p;
        }
        encrypt_block(&key, GenericArray::from_mut_slice(chunk))?;
        prev.copy_from_slice(chunk);
    }
    let mut out = iv.to_vec();
    out.extend_from_slice(&data);
    Ok(B64.encode(out))
}

/// CBC 解密：密文自带 IV 时优先，否则用显式 IV
pub fn cbc_decrypt(cipher_b64: &str, key_hex: &str, iv_hex: &str) -> Result<String, String> {
    let key = parse_key(key_hex)?;
    let data = B64
        .decode(cipher_b64.trim())
        .map_err(|e| format!("base64 解码失败: {e}"))?;
    if data.len() < 32 || (data.len() - 16) % 16 != 0 {
        return Err("密文长度不合法（需 IV + 整块密文）".into());
    }
    let iv: [u8; 16] = if !iv_hex.trim().is_empty() {
        parse_iv(iv_hex)?
    } else {
        data[..16].try_into().unwrap()
    };
    let ct = data[16..].to_vec();
    let mut pt = vec![0u8; ct.len()];
    let mut prev: [u8; 16] = iv;
    for (i, chunk) in ct.as_chunks::<16>().0.iter().enumerate() {
        let mut block = Block::clone_from_slice(chunk);
        decrypt_block(&key, &mut block)?;
        for (b, p) in block.iter_mut().zip(prev.iter()) {
            *b ^= p;
        }
        pt[i * 16..(i + 1) * 16].copy_from_slice(&block);
        prev.copy_from_slice(chunk);
    }
    let unpadded = pkcs7_unpad(&pt)?;
    String::from_utf8(unpadded.to_vec()).map_err(|_| "解密结果不是合法 UTF-8".into())
}

/// ECB 加密：PKCS7 → 逐块独立加密
pub fn ecb_encrypt(text: &str, key_hex: &str) -> Result<String, String> {
    let key = parse_key(key_hex)?;
    let mut data = pkcs7_pad(text.as_bytes());
    for chunk in data.as_chunks_mut::<16>().0 {
        encrypt_block(&key, GenericArray::from_mut_slice(chunk))?;
    }
    Ok(B64.encode(data))
}

/// ECB 解密
pub fn ecb_decrypt(cipher_b64: &str, key_hex: &str) -> Result<String, String> {
    let key = parse_key(key_hex)?;
    let mut data = B64
        .decode(cipher_b64.trim())
        .map_err(|e| format!("base64 解码失败: {e}"))?;
    if data.is_empty() || !data.len().is_multiple_of(16) {
        return Err("密文长度必须是 16 的倍数".into());
    }
    for chunk in data.as_chunks_mut::<16>().0 {
        decrypt_block(&key, GenericArray::from_mut_slice(chunk))?;
    }
    let pt = pkcs7_unpad(&data)?;
    String::from_utf8(pt.to_vec()).map_err(|_| "解密结果不是合法 UTF-8".into())
}

/// 生成随机 Key/IV（hex），给 UI 的一键填充
pub fn random_hex(bytes: usize) -> String {
    use rand::Rng;
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill(&mut buf[..]);
    encode_hex(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    const K128: &str = "000102030405060708090a0b0c0d0e0f";
    const K256: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const IV: &str = "f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff";

    /// NIST SP 800-38A F.2.1 CBC-AES256 已知答案向量（首块）
    #[test]
    fn test_cbc_nist_vector() {
        let key = "603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4";
        let iv = "000102030405060708090a0b0c0d0e0f";
        let pt = decode_hex("6bc1bee22e409f96e93d7e117393172a").unwrap();
        let expect = "f58c4c04d6e5f1ba779eabfb5f7bfbd6";
        let mut data = pt;
        let mut prev = parse_iv(iv).unwrap();
        for chunk in data.as_chunks_mut::<16>().0 {
            for (b, p) in chunk.iter_mut().zip(prev.iter()) {
                *b ^= p;
            }
            encrypt_block(
                &parse_key(key).unwrap(),
                GenericArray::from_mut_slice(chunk),
            )
            .unwrap();
            prev.copy_from_slice(chunk);
        }
        assert_eq!(encode_hex(&data), expect);
    }

    #[test]
    fn test_decode_hex() {
        assert_eq!(decode_hex("00ff").unwrap(), vec![0, 255]);
        assert_eq!(decode_hex("0XaB cd").unwrap(), vec![0xab, 0xcd]);
        assert!(decode_hex("abc").is_err());
        assert!(decode_hex("zz").is_err());
        assert!(decode_hex("").is_err());
    }

    #[test]
    fn test_parse_key_iv() {
        assert!(parse_key(K128).is_ok());
        assert!(parse_key(K256).is_ok());
        assert!(parse_key("0011").is_err());
        assert!(parse_iv(IV).is_ok());
        assert!(parse_iv("0011").is_err());
    }

    #[test]
    fn test_cbc_roundtrip() {
        let msg = "敏感数据 hello 世界 123";
        let ct = cbc_encrypt(msg, K256, IV).unwrap();
        let raw = B64.decode(&ct).unwrap();
        assert_eq!(&raw[..16], &decode_hex(IV).unwrap()[..]);
        assert_eq!(cbc_decrypt(&ct, K256, "").unwrap(), msg); // 密文自带 IV
        assert_eq!(cbc_decrypt(&ct, K256, IV).unwrap(), msg); // 显式 IV
        let ct128 = cbc_encrypt(msg, K128, IV).unwrap();
        assert_eq!(cbc_decrypt(&ct128, K128, "").unwrap(), msg);
        assert_eq!(ct, cbc_encrypt(msg, K256, IV).unwrap()); // 确定性
        assert!(cbc_decrypt(&ct, "ffff".repeat(16).as_str(), "").is_err()); // 错 key
        assert!(cbc_decrypt("bm90LWF1dGg", K256, IV).is_err()); // 坏长度
    }

    #[test]
    fn test_ecb_roundtrip() {
        let msg = "ECB mode test 数据";
        let ct = ecb_encrypt(msg, K128).unwrap();
        assert_eq!(ecb_decrypt(&ct, K128).unwrap(), msg);
        let ct256 = ecb_encrypt(msg, K256).unwrap();
        assert_eq!(ecb_decrypt(&ct256, K256).unwrap(), msg);
        assert!(B64.decode(&ct).unwrap().len().is_multiple_of(16));
    }

    #[test]
    fn test_pkcs7() {
        assert_eq!(pkcs7_pad(b"abcd").len(), 16);
        assert_eq!(pkcs7_pad(&[0u8; 16]).len(), 32);
        assert_eq!(pkcs7_unpad(&pkcs7_pad(b"abcd")).unwrap(), b"abcd");
        assert!(pkcs7_unpad(&[0u8; 16]).is_err());
        assert!(pkcs7_unpad(&[]).is_err());
        let padded = pkcs7_pad(b"123456789012345");
        assert_eq!(padded[15], 1);
    }

    #[test]
    fn test_random_hex() {
        let a = random_hex(16);
        let b = random_hex(16);
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        assert!(decode_hex(&a).is_ok());
    }
}

#[tauri::command(async)]
pub fn aes_cbc_encrypt(text: String, key_hex: String, iv_hex: String) -> Result<String, String> {
    cbc_encrypt(&text, &key_hex, &iv_hex)
}

#[tauri::command(async)]
pub fn aes_cbc_decrypt(
    cipher_b64: String,
    key_hex: String,
    iv_hex: String,
) -> Result<String, String> {
    cbc_decrypt(&cipher_b64, &key_hex, &iv_hex)
}

#[tauri::command(async)]
pub fn aes_ecb_encrypt(text: String, key_hex: String) -> Result<String, String> {
    ecb_encrypt(&text, &key_hex)
}

#[tauri::command(async)]
pub fn aes_ecb_decrypt(cipher_b64: String, key_hex: String) -> Result<String, String> {
    ecb_decrypt(&cipher_b64, &key_hex)
}

#[tauri::command(async)]
pub fn random_key_hex(bytes: u16) -> Result<String, String> {
    if !(1..=512).contains(&bytes) {
        return Err("bytes 范围 1-512".into());
    }
    Ok(random_hex(bytes as usize))
}
