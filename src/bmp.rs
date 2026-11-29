//! 24 / 32 bit の非圧縮 BMP を読む（標準ライブラリだけで済ませるため、入力は BMP に限る）。

/// 読んだ画像。px は RGB（0〜255）
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f64; 3]>,
}

pub fn read(path: &str) -> Result<Image, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    parse(&b).map_err(|e| format!("{path}: {e}"))
}

pub fn parse(b: &[u8]) -> Result<Image, String> {
    if b.len() < 54 || &b[0..2] != b"BM" {
        return Err("BMP ではありません".into());
    }
    let u32le = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let off = u32le(10) as usize;
    if u32le(14) < 40 {
        return Err("古い形式の BMP は読めません".into());
    }
    let w = u32le(18) as i32 as i64;
    let h = u32le(22) as i32 as i64;
    let bpp = u16::from_le_bytes([b[28], b[29]]) as usize / 8;
    let comp = u32le(30);
    if !(bpp == 3 || bpp == 4) || !(comp == 0 || comp == 3) {
        return Err("24 / 32 bit の非圧縮 BMP だけ読めます".into());
    }
    // 幅は 1 以上。高さは 0 でない（負は上から下の並び）
    if w < 1 || h == 0 {
        return Err(format!("大きさが正しくありません: {w}×{h}"));
    }
    let (w, top_down, h) = (w as usize, h < 0, h.unsigned_abs() as usize);
    let stride = w.checked_mul(bpp).and_then(|v| v.checked_add(3)).ok_or("大きすぎます")? / 4 * 4;
    let end = stride.checked_mul(h).and_then(|v| v.checked_add(off)).ok_or("大きすぎます")?;
    if b.len() < end {
        return Err("画素のデータが足りません".into());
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

#[cfg(test)]
pub fn encode(w: usize, h: i32, px: &[[u8; 3]]) -> Vec<u8> {
    let stride = (w * 3 + 3) / 4 * 4;
    let hh = h.unsigned_abs() as usize;
    let mut data = vec![0u8; stride * hh];
    for y in 0..hh {
        let row = if h < 0 { y } else { hh - 1 - y };
        for x in 0..w {
            let [r, g, b] = px[y * w + x];
            data[row * stride + x * 3..row * stride + x * 3 + 3].copy_from_slice(&[b, g, r]);
        }
    }
    let mut out = b"BM".to_vec();
    out.extend((54 + data.len() as u32).to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend((w as i32).to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(24u16.to_le_bytes());
    out.extend([0u8; 24]);
    out.extend(data);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_orders() {
        let px = [[1, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12], [13, 14, 15], [16, 17, 18]];
        for h in [2, -2] {
            let im = parse(&encode(3, h, &px)).unwrap();
            assert_eq!((im.w, im.h), (3, 2));
            assert_eq!(im.px[4], [13.0, 14.0, 15.0]);
        }
    }

    #[test]
    fn rejects_bad_sizes() {
        let mut b = encode(1, 1, &[[0, 0, 0]]);
        b[18..22].copy_from_slice(&0i32.to_le_bytes());
        assert!(parse(&b).is_err());
        b[18..22].copy_from_slice(&(-3i32).to_le_bytes());
        assert!(parse(&b).is_err());
        b[18..22].copy_from_slice(&1i32.to_le_bytes());
        b[22..26].copy_from_slice(&0i32.to_le_bytes());
        assert!(parse(&b).is_err());
        b[18..22].copy_from_slice(&i32::MAX.to_le_bytes());
        b[22..26].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(parse(&b).is_err());
        assert!(parse(&b[..40]).is_err());
    }
}
