//! 二维码识别（P3）：图片文件 → rqrr 解码 → 文本列表。
//! 支持 PNG/JPEG（image crate 按需特性），拖入或选择图片即可。

use image::DynamicImage;

/// 从 luma 像素解码二维码文本（纯函数便于测试）
pub fn decode_luma(width: u32, height: u32, luma: Vec<u8>) -> Result<Vec<String>, String> {
    if width == 0 || height == 0 || luma.len() != (width as usize) * (height as usize) {
        return Err("图片尺寸非法".into());
    }
    // rqrr 0.8：prepare_from_bitmap(x, y) -> bool，true = 黑色；阈值 128
    let mut prepared =
        rqrr::PreparedImage::prepare_from_bitmap(width as usize, height as usize, |x, y| {
            luma[y * width as usize + x] < 128
        });
    let mut out = vec![];
    for grid in prepared.detect_grids() {
        match grid.decode() {
            Ok((_, text)) => out.push(text),
            Err(e) => out.push(format!("<解码失败: {e}>")),
        }
    }
    if out.is_empty() {
        return Err("未在图片中识别到二维码".into());
    }
    Ok(out)
}

/// 从图片字节解码（PNG/JPEG）
pub fn decode_bytes(bytes: &[u8]) -> Result<Vec<String>, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("图片解析失败: {e}"))?;
    to_luma_decode(&img)
}

/// 从图片文件解码
pub fn decode_file(path: &str) -> Result<Vec<String>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("图片读取失败: {e}"))?;
    decode_bytes(&bytes)
}

fn to_luma_decode(img: &DynamicImage) -> Result<Vec<String>, String> {
    let luma = img.to_luma8();
    let (w, h) = (luma.width(), luma.height());
    decode_luma(w, h, luma.into_raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// qrcode(npm) 生成的已知二维码固件，内容 https://stackdeck.local/test
    #[test]
    fn test_decode_fixture() {
        let bytes = include_bytes!("../testdata/qr.png");
        let texts = decode_bytes(bytes).unwrap();
        assert_eq!(texts, vec!["https://stackdeck.local/test".to_string()]);
    }

    #[test]
    fn test_decode_garbage() {
        assert!(decode_bytes(b"not an image").is_err());
        // 1x1 白图：无二维码
        let white = image::DynamicImage::new_luma8(1, 1);
        assert!(to_luma_decode(&white).is_err());
    }
}

#[tauri::command(async)]
pub fn qr_decode_file(path: String) -> Result<Vec<String>, String> {
    if !std::path::Path::new(&path).is_file() {
        return Err(format!("文件不存在: {path}"));
    }
    decode_file(&path)
}
