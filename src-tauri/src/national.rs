//! 国密 SM3/SM4 + Jasypt 兼容加解密（方向调整批次 C 批）。
//! SM3/SM4 手写实现（零新依赖，GB/T 标准向量单测兜底）；
//! Jasypt 兼容 PBEWITHHMACSHA512ANDAES_256：key = PBKDF2-HMAC-SHA512(password, salt, iter, 32B)，
//! 输出 = base64(salt[16] || iv[16] || AES-256-CBC ciphertext)，与 jasypt 3.x 互通（标准算法族）。

use crate::aesmodes::B64_SHARED as B64;
use crate::aesmodes::{decode_hex, pkcs7_pad, pkcs7_unpad};
use base64::Engine;

// ---------------------------------------------------------------------------
// SM3
// ---------------------------------------------------------------------------

const SM3_IV: [u32; 8] = [
    0x7380166f, 0x4914b2b9, 0x172442d7, 0xda8a0600, 0xa96f30bc, 0x163138aa, 0xe38dee4d, 0xb0fb0e4e,
];

fn sm3_p0(x: u32) -> u32 {
    x ^ x.rotate_left(9) ^ x.rotate_left(17)
}

fn sm3_p1(x: u32) -> u32 {
    x ^ x.rotate_left(15) ^ x.rotate_left(23)
}

fn sm3_compress(state: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 68];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
    }
    for j in 16..68 {
        w[j] = sm3_p1(w[j - 16] ^ w[j - 9] ^ w[j - 3].rotate_left(15))
            ^ w[j - 13].rotate_left(7)
            ^ w[j - 6];
    }
    let [a, b, c, d, e, f, g, h] = state;
    let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (*a, *b, *c, *d, *e, *f, *g, *h);
    for j in 0..64 {
        let tj: u32 = if j < 16 { 0x79cc4519 } else { 0x7a879d8a };
        let ss1 = a
            .rotate_left(12)
            .wrapping_add(e)
            .wrapping_add(tj.rotate_left((j as u32) % 32))
            .rotate_left(7);
        let ss2 = ss1 ^ a.rotate_left(12);
        let (ff, gg) = if j < 16 {
            (a ^ b ^ c, e ^ f ^ g)
        } else {
            ((a & b) | (a & c) | (b & c), (e & f) | ((!e) & g))
        };
        let tt1 = ff
            .wrapping_add(d)
            .wrapping_add(ss2)
            .wrapping_add(w[j] ^ w[j + 4]);
        let tt2 = gg.wrapping_add(h).wrapping_add(ss1).wrapping_add(w[j]);
        let a2 = tt1;
        let b2 = a;
        let c2 = b.rotate_left(9);
        let d2 = c;
        let e2 = sm3_p0(tt2);
        let f2 = e;
        let g2 = f.rotate_left(19);
        let h2 = g;
        a = a2;
        b = b2;
        c = c2;
        d = d2;
        e = e2;
        f = f2;
        g = g2;
        h = h2;
    }
    state[0] ^= a;
    state[1] ^= b;
    state[2] ^= c;
    state[3] ^= d;
    state[4] ^= e;
    state[5] ^= f;
    state[6] ^= g;
    state[7] ^= h;
}

/// SM3 摘要（32 字节）
pub fn sm3_digest(msg: &[u8]) -> [u8; 32] {
    let mut state = SM3_IV;
    let bitlen = (msg.len() as u64) * 8;
    let mut data = msg.to_vec();
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in data.as_chunks::<64>().0 {
        sm3_compress(&mut state, chunk);
    }
    let mut out = [0u8; 32];
    for (i, v) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn to_hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        s.push_str(&format!("{x:02x}"));
    }
    s
}

// ---------------------------------------------------------------------------
// SM4
// ---------------------------------------------------------------------------

const SM4_SBOX: [u8; 256] = [
    0xd6, 0x90, 0xe9, 0xfe, 0xcc, 0xe1, 0x3d, 0xb7, 0x16, 0xb6, 0x14, 0xc2, 0x28, 0xfb, 0x2c, 0x05,
    0x2b, 0x67, 0x9a, 0x76, 0x2a, 0xbe, 0x04, 0xc3, 0xaa, 0x44, 0x13, 0x26, 0x49, 0x86, 0x06, 0x99,
    0x9c, 0x42, 0x50, 0xf4, 0x91, 0xef, 0x98, 0x7a, 0x33, 0x54, 0x0b, 0x43, 0xed, 0xcf, 0xac, 0x62,
    0xe4, 0xb3, 0x1c, 0xa9, 0xc9, 0x08, 0xe8, 0x95, 0x80, 0xdf, 0x94, 0xfa, 0x75, 0x8f, 0x3f, 0xa6,
    0x47, 0x07, 0xa7, 0xfc, 0xf3, 0x73, 0x17, 0xba, 0x83, 0x59, 0x3c, 0x19, 0xe6, 0x85, 0x4f, 0xa8,
    0x68, 0x6b, 0x81, 0xb2, 0x71, 0x64, 0xda, 0x8b, 0xf8, 0xeb, 0x0f, 0x4b, 0x70, 0x56, 0x9d, 0x35,
    0x1e, 0x24, 0x0e, 0x5e, 0x63, 0x58, 0xd1, 0xa2, 0x25, 0x22, 0x7c, 0x3b, 0x01, 0x21, 0x78, 0x87,
    0xd4, 0x00, 0x46, 0x57, 0x9f, 0xd3, 0x27, 0x52, 0x4c, 0x36, 0x02, 0xe7, 0xa0, 0xc4, 0xc8, 0x9e,
    0xea, 0xbf, 0x8a, 0xd2, 0x40, 0xc7, 0x38, 0xb5, 0xa3, 0xf7, 0xf2, 0xce, 0xf9, 0x61, 0x15, 0xa1,
    0xe0, 0xae, 0x5d, 0xa4, 0x9b, 0x34, 0x1a, 0x55, 0xad, 0x93, 0x32, 0x30, 0xf5, 0x8c, 0xb1, 0xe3,
    0x1d, 0xf6, 0xe2, 0x2e, 0x82, 0x66, 0xca, 0x60, 0xc0, 0x29, 0x23, 0xab, 0x0d, 0x53, 0x4e, 0x6f,
    0xd5, 0xdb, 0x37, 0x45, 0xde, 0xfd, 0x8e, 0x2f, 0x03, 0xff, 0x6a, 0x72, 0x6d, 0x6c, 0x5b, 0x51,
    0x8d, 0x1b, 0xaf, 0x92, 0xbb, 0xdd, 0xbc, 0x7f, 0x11, 0xd9, 0x5c, 0x41, 0x1f, 0x10, 0x5a, 0xd8,
    0x0a, 0xc1, 0x31, 0x88, 0xa5, 0xcd, 0x7b, 0xbd, 0x2d, 0x74, 0xd0, 0x12, 0xb8, 0xe5, 0xb4, 0xb0,
    0x89, 0x69, 0x97, 0x4a, 0x0c, 0x96, 0x77, 0x7e, 0x65, 0xb9, 0xf1, 0x09, 0xc5, 0x6e, 0xc6, 0x84,
    0x18, 0xf0, 0x7d, 0xec, 0x3a, 0xdc, 0x4d, 0x20, 0x79, 0xee, 0x5f, 0x3e, 0xd7, 0xcb, 0x39, 0x48,
];

const SM4_FK: [u32; 4] = [0xa3b1bac6, 0x56aa3350, 0x677d9197, 0xb27022dc];

fn sm4_ck(i: usize) -> u32 {
    let mut v = 0u32;
    for j in 0..4u32 {
        v = (v << 8) | (((4 * i as u32 + j) * 7) & 0xff);
    }
    v
}

fn sm4_tau(x: u32) -> u32 {
    u32::from_be_bytes([
        SM4_SBOX[((x >> 24) & 0xff) as usize],
        SM4_SBOX[((x >> 16) & 0xff) as usize],
        SM4_SBOX[((x >> 8) & 0xff) as usize],
        SM4_SBOX[(x & 0xff) as usize],
    ])
}

fn sm4_t(x: u32) -> u32 {
    let t = sm4_tau(x);
    t ^ t.rotate_left(2) ^ t.rotate_left(10) ^ t.rotate_left(18) ^ t.rotate_left(24)
}

fn sm4_t_dash(x: u32) -> u32 {
    let t = sm4_tau(x);
    t ^ t.rotate_left(13) ^ t.rotate_left(23)
}

fn sm4_expand_keys(key: &[u8; 16]) -> [u32; 32] {
    let mut k = [0u32; 4];
    for i in 0..4 {
        let mk = u32::from_be_bytes([key[i * 4], key[i * 4 + 1], key[i * 4 + 2], key[i * 4 + 3]]);
        k[i] = mk ^ SM4_FK[i];
    }
    let mut rk = [0u32; 32];
    for (i, slot) in rk.iter_mut().enumerate() {
        let nxt = k[0] ^ sm4_t_dash(k[1] ^ k[2] ^ k[3] ^ sm4_ck(i));
        k[0] = k[1];
        k[1] = k[2];
        k[2] = k[3];
        k[3] = nxt;
        *slot = nxt;
    }
    rk
}

fn sm4_crypt_block(rk: &[u32; 32], block: &mut [u8; 16], decrypt: bool) {
    let mut x = [0u32; 4];
    for i in 0..4 {
        x[i] = u32::from_be_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
    }
    for i in 0..32 {
        let k = if decrypt { rk[31 - i] } else { rk[i] };
        let nxt = x[0] ^ sm4_t(x[1] ^ x[2] ^ x[3] ^ k);
        x[0] = x[1];
        x[1] = x[2];
        x[2] = x[3];
        x[3] = nxt;
    }
    for (i, v) in [x[3], x[2], x[1], x[0]].into_iter().enumerate() {
        block[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
}

/// SM4-CBC 就地运算（data 长度须为 16 倍数）
fn sm4_cbc(data: &mut [u8], key: &[u8; 16], iv: &[u8; 16], decrypt: bool) {
    let rk = sm4_expand_keys(key);
    let mut prev = *iv;
    for chunk in data.as_chunks_mut::<16>().0 {
        let mut block: [u8; 16] = *chunk;
        if !decrypt {
            for (b, p) in block.iter_mut().zip(prev.iter()) {
                *b ^= p;
            }
        }
        sm4_crypt_block(&rk, &mut block, decrypt);
        if decrypt {
            for (b, p) in block.iter_mut().zip(prev.iter()) {
                *b ^= p;
            }
            prev = *chunk;
        } else {
            prev = block;
        }
        *chunk = block;
    }
}

// ---------------------------------------------------------------------------
// PBKDF2-HMAC-SHA512（Jasypt key 派生）
// ---------------------------------------------------------------------------

fn pbkdf2_sha512(password: &[u8], salt: &[u8], iterations: u32, out: &mut [u8]) {
    use hmac::{Hmac, Mac};
    use sha2::Sha512;
    let hlen = 64usize;
    let blocks = out.len().div_ceil(hlen);
    // 注：Hmac<Sha512> 无 Reset（可变长度 core），故每轮重建 Mac（Jasypt 默认 1000 迭代可接受）
    let hmac_u = |u_in: &[u8]| -> Vec<u8> {
        let mut mac = <Hmac<Sha512> as Mac>::new_from_slice(password).expect("hmac");
        mac.update(u_in);
        mac.finalize().into_bytes().to_vec()
    };
    for block in 1..=blocks {
        let mut mac = <Hmac<Sha512> as Mac>::new_from_slice(password).expect("hmac");
        mac.update(salt);
        mac.update(&(block as u32).to_be_bytes());
        let mut u = mac.finalize().into_bytes().to_vec();
        let mut t = u.clone();
        for _ in 1..iterations.max(1) {
            u = hmac_u(&u);
            for (ti, ui) in t.iter_mut().zip(u.iter()) {
                *ti ^= ui;
            }
        }
        let off = (block - 1) * hlen;
        let end = (off + hlen).min(out.len());
        out[off..end].copy_from_slice(&t[..end - off]);
    }
}

/// 无前缀 AES-256-CBC（Jasypt 用；data 长度须为 16 倍数）
fn aes256_cbc_raw(
    key: &[u8; 32],
    iv: &[u8; 16],
    data: &mut [u8],
    decrypt: bool,
) -> Result<(), String> {
    if !data.len().is_multiple_of(16) {
        return Err("数据长度不是 16 的倍数".into());
    }
    use aes_gcm::aes::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
    let enc = aes_gcm::aes::Aes256::new(GenericArray::from_slice(key));
    let mut prev = *iv;
    for chunk in data.as_chunks_mut::<16>().0 {
        if !decrypt {
            for (b, p) in chunk.iter_mut().zip(prev.iter()) {
                *b ^= p;
            }
            let mut block = GenericArray::clone_from_slice(chunk);
            enc.encrypt_block(&mut block);
            prev.copy_from_slice(&block);
            chunk.copy_from_slice(&block);
        } else {
            let cur = *chunk;
            let mut block = GenericArray::clone_from_slice(chunk);
            enc.decrypt_block(&mut block);
            for (b, p) in block.iter_mut().zip(prev.iter()) {
                *b ^= p;
            }
            prev = cur;
            chunk.copy_from_slice(&block);
        }
    }
    Ok(())
}

fn derive_jasypt_key(password: &str, salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut key = [0u8; 32];
    pbkdf2_sha512(password.as_bytes(), salt, iterations.max(1), &mut key);
    key
}

/// Jasypt 兼容加密：base64(salt[16] || iv[16] || AES-256-CBC ct)
pub fn jasypt_encrypt(password: &str, plain: &str, iterations: u32) -> Result<String, String> {
    use rand::RngCore;
    let mut salt = [0u8; 16];
    let mut iv = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut iv);
    let key = derive_jasypt_key(password, &salt, iterations);
    let mut data = pkcs7_pad(plain.as_bytes());
    aes256_cbc_raw(&key, &iv, &mut data, false)?;
    let mut out = salt.to_vec();
    out.extend_from_slice(&iv);
    out.extend_from_slice(&data);
    Ok(B64.encode(out))
}

/// Jasypt 兼容解密
pub fn jasypt_decrypt(password: &str, cipher_b64: &str, iterations: u32) -> Result<String, String> {
    let raw = B64
        .decode(cipher_b64.trim())
        .map_err(|e| format!("base64 解码失败: {e}"))?;
    if raw.len() < 48 || (raw.len() - 32) % 16 != 0 {
        return Err("格式无效：应为 base64(salt[16]+iv[16]+密文块)".into());
    }
    let salt: [u8; 16] = raw[0..16].try_into().expect("salt");
    let iv: [u8; 16] = raw[16..32].try_into().expect("iv");
    let key = derive_jasypt_key(password, &salt, iterations);
    let mut data = raw[32..].to_vec();
    aes256_cbc_raw(&key, &iv, &mut data, true)?;
    let pt = pkcs7_unpad(&data)?;
    String::from_utf8(pt.to_vec()).map_err(|_| "解密结果不是有效 UTF-8".into())
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

#[tauri::command(async)]
pub fn sm3_text(text: String) -> String {
    to_hex(&sm3_digest(text.as_bytes()))
}

#[tauri::command(async)]
pub fn sm4_cbc_encrypt(text: String, key_hex: String, iv_hex: String) -> Result<String, String> {
    let key_v = decode_hex(&key_hex)?;
    let iv_v = decode_hex(&iv_hex)?;
    if key_v.len() != 16 {
        return Err(format!(
            "SM4 密钥需为 16 字节（128 位），当前 {}",
            key_v.len()
        ));
    }
    if iv_v.len() != 16 {
        return Err(format!("IV 需为 16 字节，当前 {}", iv_v.len()));
    }
    let key: [u8; 16] = key_v.try_into().expect("key");
    let iv: [u8; 16] = iv_v.try_into().expect("iv");
    let mut data = pkcs7_pad(text.as_bytes());
    sm4_cbc(&mut data, &key, &iv, false);
    let mut out = iv.to_vec();
    out.extend_from_slice(&data);
    Ok(B64.encode(out))
}

#[tauri::command(async)]
pub fn sm4_cbc_decrypt(
    cipher_b64: String,
    key_hex: String,
    iv_hex: String,
) -> Result<String, String> {
    let key_v = decode_hex(&key_hex)?;
    let iv_v = decode_hex(&iv_hex)?;
    if key_v.len() != 16 {
        return Err(format!("SM4 密钥需为 16 字节，当前 {}", key_v.len()));
    }
    if iv_v.len() != 16 {
        return Err(format!("IV 需为 16 字节，当前 {}", iv_v.len()));
    }
    let key: [u8; 16] = key_v.try_into().expect("key");
    let iv: [u8; 16] = iv_v.try_into().expect("iv");
    let mut data = B64
        .decode(cipher_b64.trim())
        .map_err(|e| format!("base64 解码失败: {e}"))?;
    if data.len() < 16 || (data.len() - 16) % 16 != 0 {
        return Err("密文格式无效（IV 前缀 + 16 倍数密文）".into());
    }
    data.drain(0..16);
    sm4_cbc(&mut data, &key, &iv, true);
    let pt = pkcs7_unpad(&data)?;
    String::from_utf8(pt.to_vec()).map_err(|_| "解密结果不是有效 UTF-8".into())
}

#[tauri::command(async)]
pub fn jasypt_encrypt_text(
    password: String,
    plain: String,
    iterations: u32,
) -> Result<String, String> {
    if password.is_empty() {
        return Err("密码不能为空".into());
    }
    jasypt_encrypt(
        &password,
        &plain,
        if iterations == 0 { 1000 } else { iterations },
    )
}

#[tauri::command(async)]
pub fn jasypt_decrypt_text(
    password: String,
    cipher_b64: String,
    iterations: u32,
) -> Result<String, String> {
    if password.is_empty() {
        return Err("密码不能为空".into());
    }
    jasypt_decrypt(
        &password,
        &cipher_b64,
        if iterations == 0 { 1000 } else { iterations },
    )
}

/// JSON 字段级 Jasypt 加解密（KitBox 收口项）：任意层级 key 命中 fields 即处理其字符串值。
/// decrypt 单字段失败不整体失败，保留原值并记 warnings（便于混排文档）。
#[derive(Debug, serde::Serialize)]
pub struct JsonFieldResult {
    pub result: String,
    pub processed: usize,
    pub warnings: Vec<String>,
}

struct WalkCtx<'a> {
    fields: &'a [String],
    password: &'a str,
    iterations: u32,
    encrypt: bool,
    counter: usize,
    warnings: Vec<String>,
}

fn walk_json_fields(v: &mut serde_json::Value, ctx: &mut WalkCtx, path: &str) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, val) in map.iter_mut() {
                let child = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                if ctx.fields.iter().any(|f| f == k) {
                    if let Some(sv) = val.as_str() {
                        let out = if ctx.encrypt {
                            jasypt_encrypt(ctx.password, sv, ctx.iterations)
                        } else {
                            jasypt_decrypt(ctx.password, sv, ctx.iterations)
                        };
                        match out {
                            Ok(s) => {
                                *val = serde_json::Value::String(s);
                                ctx.counter += 1;
                            }
                            Err(e) => ctx.warnings.push(format!("{child}: {e}")),
                        }
                        continue;
                    }
                }
                walk_json_fields(val, ctx, &child);
            }
        }
        serde_json::Value::Array(arr) => {
            for (i, val) in arr.iter_mut().enumerate() {
                walk_json_fields(val, ctx, &format!("{path}[{i}]"));
            }
        }
        _ => {}
    }
}

pub fn json_field_process(
    json_str: &str,
    password: &str,
    mode: &str,
    fields: &[String],
    iterations: u32,
) -> Result<JsonFieldResult, String> {
    if fields.is_empty() {
        return Err("请至少指定一个字段名".into());
    }
    let encrypt = match mode {
        "encrypt" => true,
        "decrypt" => false,
        other => return Err(format!("未知模式: {other}")),
    };
    let mut v: serde_json::Value =
        serde_json::from_str(json_str).map_err(|e| format!("JSON 解析失败: {e}"))?;
    let mut ctx = WalkCtx {
        fields,
        password,
        iterations,
        encrypt,
        counter: 0,
        warnings: vec![],
    };
    walk_json_fields(&mut v, &mut ctx, "");
    Ok(JsonFieldResult {
        result: serde_json::to_string_pretty(&v).unwrap_or_else(|_| v.to_string()),
        processed: ctx.counter,
        warnings: ctx.warnings,
    })
}

#[tauri::command(async)]
pub fn json_field_encrypt(
    json: String,
    password: String,
    fields: Vec<String>,
    iterations: u32,
) -> Result<JsonFieldResult, String> {
    json_field_process(&json, &password, "encrypt", &fields, iterations)
}

#[tauri::command(async)]
pub fn json_field_decrypt(
    json: String,
    password: String,
    fields: Vec<String>,
    iterations: u32,
) -> Result<JsonFieldResult, String> {
    json_field_process(&json, &password, "decrypt", &fields, iterations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_field_process_roundtrip() {
        let json = r#"{"user":{"name":"alice","password":"s3cret","tags":["a"]},"db":{"password":"pw2","port":5432}}"#;
        let fields = vec!["password".to_string()];
        let enc = json_field_process(json, "pw", "encrypt", &fields, 100).unwrap();
        assert_eq!(enc.processed, 2);
        assert!(enc.warnings.is_empty());
        assert!(!enc.result.contains("s3cret"));
        assert!(enc.result.contains("alice")); // 未命中字段不动
                                               // 混排：一个字段故意解不开（未加密值）→ warning 但成功
        let mixed = r#"{"password":"not-a-jasypt-blob"}"#;
        let dec = json_field_process(mixed, "pw", "decrypt", &fields, 100).unwrap();
        assert_eq!(dec.processed, 0);
        assert_eq!(dec.warnings.len(), 1);
        assert!(dec.result.contains("not-a-jasypt-blob")); // 保留原值
                                                           // 解密回原文
        let dec2 = json_field_process(&enc.result, "pw", "decrypt", &fields, 100).unwrap();
        assert_eq!(dec2.processed, 2);
        let back: serde_json::Value = serde_json::from_str(&dec2.result).unwrap();
        assert_eq!(back["user"]["password"], "s3cret");
        assert_eq!(back["user"]["name"], "alice");
        assert!(json_field_process("{}", "pw", "encrypt", &[], 100).is_err());
        assert!(json_field_process("{bad", "pw", "encrypt", &fields, 100).is_err());
    }

    #[test]
    fn test_sm3_standard_vectors() {
        // GB/T 3292 标准向量
        assert_eq!(
            to_hex(&sm3_digest(b"abc")),
            "66c7f0f462eeedd9d1f2d46bdc10e4e24167c4875cf2f7a2297da02b8f4ba8e0"
        );
        assert_eq!(
            to_hex(&sm3_digest(b"")),
            "1ab21d8355cfa17f8e61194831e81a8f22bec8c728fefb747ed035eb5082aa2b"
        );
        // 跨块消息（64 字节整块 + 1）
        let long = vec![b'a'; 64];
        let _ = sm3_digest(&long);
        let long2 = vec![b'b'; 65];
        let _ = sm3_digest(&long2);
    }

    #[test]
    fn test_sm4_standard_vector() {
        // 单块标准向量（iv=0 时 CBC 首块 = ECB）
        let key: [u8; 16] = decode_hex("0123456789abcdeffedcba9876543210")
            .unwrap()
            .try_into()
            .unwrap();
        let zero_iv = [0u8; 16];
        let mut data = decode_hex("0123456789abcdeffedcba9876543210").unwrap();
        sm4_cbc(&mut data, &key, &zero_iv, false);
        assert_eq!(to_hex(&data), "681edf34d206965e86b3e94f536e4246");
        // 解密还原
        sm4_cbc(&mut data, &key, &zero_iv, true);
        assert_eq!(to_hex(&data), "0123456789abcdeffedcba9876543210");
    }

    #[test]
    fn test_sm4_cbc_roundtrip_multi_block() {
        let key: [u8; 16] = decode_hex("00112233445566778899aabbccddeeff")
            .unwrap()
            .try_into()
            .unwrap();
        let iv: [u8; 16] = decode_hex("fedcba98765432100123456789abcdef")
            .unwrap()
            .try_into()
            .unwrap();
        for len in [1usize, 15, 16, 17, 48] {
            let plain: Vec<u8> = (0..len as u8).collect();
            let mut data = pkcs7_pad(&plain);
            sm4_cbc(&mut data, &key, &iv, false);
            sm4_cbc(&mut data, &key, &iv, true);
            assert_eq!(pkcs7_unpad(&data).unwrap(), plain, "len={len}");
        }
    }

    #[test]
    fn test_jasypt_roundtrip() {
        for msg in ["secret", "ENCRYPTED_VALUE", "中文内容 test 123"] {
            let ct = jasypt_encrypt("mypass", msg, 1000).unwrap();
            // 格式：base64，≥48B 解码，salt 随机（两次密文不同）
            assert!(ct.len() >= 64);
            let ct2 = jasypt_encrypt("mypass", msg, 1000).unwrap();
            assert_ne!(ct, ct2, "salt/iv 随机性");
            assert_eq!(jasypt_decrypt("mypass", &ct, 1000).unwrap(), msg);
            assert_eq!(jasypt_decrypt("mypass", &ct2, 1000).unwrap(), msg);
        }
        // 密码错 → 报错（unpad 失败）
        let ct = jasypt_encrypt("mypass", "secret", 10).unwrap();
        assert!(jasypt_decrypt("wrong", &ct, 10).is_err());
        // 迭代数不一致 → 报错
        assert!(jasypt_decrypt("mypass", &ct, 999).is_err());
        // 格式损坏
        assert!(jasypt_decrypt("mypass", "not-base64!!", 1000).is_err());
    }

    #[test]
    fn test_pbkdf2_sha512_rfc_vector() {
        // RFC 7914-style PBKDF2-HMAC-SHA512 已知向量（pass/salt/1 次迭代）
        // "password" + "salt", 1 iter, 64B →
        // 867f70cf1ade02cf...（公开向量）
        let mut out = [0u8; 64];
        pbkdf2_sha512(b"password", b"salt", 1, &mut out);
        assert_eq!(to_hex(&out[..16]), "867f70cf1ade02cff3752599a3a53dc4");
        // 2 次迭代向量
        let mut out2 = [0u8; 64];
        pbkdf2_sha512(b"password", b"salt", 2, &mut out2);
        assert_eq!(to_hex(&out2[..16]), "e1d9c16aa681708a45f5c7c4e215ceb6");
    }
}

// ---------------------------------------------------------------------------
// SM2 签名/验签（sm2 crate 0.13；DistId 用 SM2 标准默认 1234567812345678）
// ---------------------------------------------------------------------------

const SM2_DISTID: &str = "1234567812345678";

/// 生成 SM2 密钥对：返回 (私钥 hex 32B, 公钥 sec1-uncompressed hex 65B)
#[tauri::command(async)]
pub fn sm2_keygen() -> Result<serde_json::Value, String> {
    use sm2::dsa::SigningKey;
    use sm2::elliptic_curve::sec1::ToEncodedPoint;
    use sm2::SecretKey;
    let sk = SecretKey::random(&mut rand::rngs::OsRng);
    let signing = SigningKey::new(SM2_DISTID, &sk).map_err(|e| format!("密钥生成失败: {e}"))?;
    let secret = to_hex(&sk.to_bytes());
    let public = to_hex(signing.verifying_key().to_encoded_point(false).as_bytes());
    Ok(serde_json::json!({ "secretHex": secret, "publicHex": public }))
}

/// SM2 签名（r||s 64B hex）
#[tauri::command(async)]
pub fn sm2_sign(secret_hex: String, message: String) -> Result<String, String> {
    use sm2::dsa::signature::Signer;
    use sm2::dsa::SigningKey;
    let secret = decode_hex(&secret_hex)?;
    let sk = SigningKey::from_slice(SM2_DISTID, &secret).map_err(|e| format!("私钥无效: {e}"))?;
    let sig = sk.sign(message.as_bytes());
    Ok(to_hex(&sig.to_bytes()))
}

/// SM2 验签（公钥 sec1-uncompressed hex 65B）
#[tauri::command(async)]
pub fn sm2_verify(public_hex: String, message: String, sig_hex: String) -> Result<bool, String> {
    use sm2::dsa::signature::Verifier;
    use sm2::dsa::VerifyingKey;
    let public = decode_hex(&public_hex)?;
    let vk =
        VerifyingKey::from_sec1_bytes(SM2_DISTID, &public).map_err(|e| format!("公钥无效: {e}"))?;
    let sig_bytes = decode_hex(&sig_hex)?;
    let sig_arr: [u8; 64] = sig_bytes
        .as_slice()
        .try_into()
        .map_err(|_| format!("签名需为 64 字节（r||s），当前 {}", sig_bytes.len()))?;
    let sig = sm2::dsa::Signature::from_bytes(&sig_arr).map_err(|e| format!("签名无效: {e}"))?;
    Ok(vk.verify(message.as_bytes(), &sig).is_ok())
}

#[cfg(test)]
mod sm2_tests {
    use super::*;

    #[test]
    fn test_sm2_sign_verify_roundtrip() {
        let kp = sm2_keygen().unwrap();
        let secret = kp["secretHex"].as_str().unwrap();
        let public = kp["publicHex"].as_str().unwrap();
        assert_eq!(secret.len(), 64);
        assert_eq!(public.len(), 130); // 0x04 + X + Y
        let msg = "hello stackdeck";
        let sig = sm2_sign(secret.to_string(), msg.to_string()).unwrap();
        assert_eq!(sig.len(), 128);
        assert!(sm2_verify(public.to_string(), msg.to_string(), sig.clone()).unwrap());
        // 篡改消息 / 换签名 → false
        assert!(!sm2_verify(public.to_string(), "tampered".to_string(), sig).unwrap());
        let sig2 = sm2_sign(secret.to_string(), "other".to_string()).unwrap();
        assert!(!sm2_verify(public.to_string(), "hello stackdeck".to_string(), sig2).unwrap());
        // 非法输入
        assert!(sm2_sign("zz".to_string(), "m".to_string()).is_err());
        assert!(sm2_verify("0400".to_string(), "m".to_string(), "00".repeat(64)).is_err());
    }
}
