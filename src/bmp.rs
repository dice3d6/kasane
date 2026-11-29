//! 24 / 32 bit の非圧縮 BMP を読む（標準ライブラリだけで済ませるため、入力は BMP に限る）。

/// 読んだ画像。px は RGB（0〜255）
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f64; 3]>,
}

pub fn read(path: &str) -> Result<Image, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.len() < 54 || &b[0..2] != b"BM" {
        return Err(format!("{path}: BMP ではありません"));
    }
    let u32le = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let off = u32le(10) as usize;
    let w = u32le(18) as i32 as i64;
    let h = u32le(22) as i32 as i64;
    let bpp = u16::from_le_bytes([b[28], b[29]]) as usize / 8;
    let comp = u32le(30);
    if !(bpp == 3 || bpp == 4) || !(comp == 0 || comp == 3) {
        return Err(format!("{path}: 24 / 32 bit の非圧縮 BMP だけ読めます"));
    }
    let (w, top_down, h) = (w as usize, h < 0, h.unsigned_abs() as usize);
    let stride = (w * bpp + 3) / 4 * 4;
    if b.len() < off + stride * h {
        return Err(format!("{path}: 画素のデータが足りません"));
    }
    let mut px = vec![[0.0; 3]; w * h];
    for y in 0..h {
        let row = if top_down { y } else { h - 1 - y };
        for x in 0..w {
            let o = off + row * stride + x * bpp;
            px[y * w + x] = [b[o + 2] as f64, b[o + 1] as f64, b[o] as f64];
        }
    }
    Ok(Image { w, h, px })
}
