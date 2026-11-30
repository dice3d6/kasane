//! 24 / 32 bit の非圧縮 BMP を読む。BMP でない絵は Swift の層（ImageIO）で読む（GDR-IO-012）。

/// 読んだ画像。px は RGB（0〜255）。opaque は透明のある絵のときだけ、画素ごとの不透明（α ≥ 128。GDR-IO-008）
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f64; 3]>,
    pub opaque: Option<Vec<bool>>,
}

/// 絵を読む。BMP でなければ Swift の層で読む（向きを直し、sRGB に直す）
pub fn load(path: &str) -> Result<Image, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.starts_with(b"BM") {
        return parse(&b).map_err(|e| format!("{path}: {e}"));
    }
    decode(&b).ok_or_else(|| {
        let why = if crate::platform::AVAILABLE { "絵として読めません" } else { "BMP ではありません（この OS では BMP だけ読めます）" };
        format!("{path}: {why}\nBMP に変換してから渡してください（例: macOS なら sips -s format bmp 入力.jpg --out 入力.bmp）")
    })
}

/// BMP でない絵のバイト列を Swift の層で読む
fn decode(b: &[u8]) -> Option<Image> {
    let (w, h, px) = crate::platform::image_load(b)?;
    Some(from_rgba(w, h, &px))
}

/// RGBA から Image を作る。α は、255 未満と 0 でない値の両方があるときだけ見る（BMP の読み方と同じ）
fn from_rgba(w: usize, h: usize, px: &[[u8; 4]]) -> Image {
    let al = || px.iter().map(|p| p[3]);
    let opaque = (al().any(|a| a < 255) && al().any(|a| a > 0)).then(|| al().map(|a| a >= 128).collect());
    Image { w, h, px: px.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect(), opaque }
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
    let mut al = Vec::new();
    for y in 0..h {
        let row = if top_down { y } else { h - 1 - y };
        for x in 0..w {
            let o = off + row * stride + x * bpp;
            px[y * w + x] = [b[o + 2] as f64, b[o + 1] as f64, b[o] as f64];
            if bpp == 4 {
                al.push(b[o + 3]);
            }
        }
    }
    // α は、255 未満と 0 でない値の両方があるときだけ見る（全部 0 は α を使っていない 32 bit の BMP）
    let opaque = (al.iter().any(|&a| a < 255) && al.iter().any(|&a| a > 0)).then(|| al.iter().map(|&a| a >= 128).collect());
    Ok(Image { w, h, px, opaque })
}

/// 32 bit の BMP を RGBA で読む（文字の絵。GDR-IO-005）。α は「圧縮 3 で α のマスクが 0xff000000」のときだけ読み、
/// それ以外は不透明とする。並びは B・G・R・A（sips の書く形）。α は掛けていない形として扱う
pub fn parse_rgba(b: &[u8]) -> Result<(usize, usize, Vec<[u8; 4]>), String> {
    let im = parse(b)?;
    let u32le = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let bpp = u16::from_le_bytes([b[28], b[29]]) as usize / 8;
    let has_alpha = bpp == 4 && u32le(30) == 3 && u32le(14) >= 56 && b.len() >= 70 && u32le(66) == 0xff00_0000;
    let off = u32le(10) as usize;
    let h = u32le(22) as i32 as i64;
    let (top_down, stride) = (h < 0, (im.w * bpp + 3) / 4 * 4);
    let mut out = Vec::with_capacity(im.w * im.h);
    for y in 0..im.h {
        let row = if top_down { y } else { im.h - 1 - y };
        for x in 0..im.w {
            let p = im.px[y * im.w + x];
            let a = if has_alpha { b[off + row * stride + x * bpp + 3] } else { 255 };
            out.push([p[0] as u8, p[1] as u8, p[2] as u8, a]);
        }
    }
    Ok((im.w, im.h, out))
}

/// 32 bit（B・G・R・A。圧縮なし）の BMP を書く（テスト用）
#[cfg(test)]
pub fn encode32(w: usize, h: usize, px: &[[u8; 4]]) -> Vec<u8> {
    let mut data = Vec::with_capacity(w * h * 4);
    for y in (0..h).rev() {
        for x in 0..w {
            let [r, g, b, a] = px[y * w + x];
            data.extend([b, g, r, a]);
        }
    }
    let mut out = b"BM".to_vec();
    out.extend((54 + data.len() as u32).to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend((w as i32).to_le_bytes());
    out.extend((h as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0u8; 24]);
    out.extend(data);
    out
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
    #[test]
    fn reads_alpha() {
        // 透明と不透明があれば α ≥ 128 を不透明に。α が全部 0・全部 255 なら見ない
        let px: Vec<[u8; 4]> = (0..6).map(|i| [i as u8, 0, 0, [0, 127, 128, 255, 255, 10][i]]).collect();
        let im = parse(&encode32(3, 2, &px)).unwrap();
        assert_eq!(im.opaque, Some(vec![false, false, true, true, true, false]));
        assert_eq!(im.px[2], [2.0, 0.0, 0.0]);
        assert!(parse(&encode32(2, 1, &[[1, 2, 3, 0], [4, 5, 6, 0]])).unwrap().opaque.is_none());
        assert!(parse(&encode32(2, 1, &[[1, 2, 3, 255], [4, 5, 6, 255]])).unwrap().opaque.is_none());
    }

    use super::*;

    /// sips で BMP にした絵（答え）
    #[cfg(target_os = "macos")]
    fn sips_bmp(src: &std::path::Path, dir: &std::path::Path) -> Image {
        let out = dir.join(format!("{}.bmp", src.file_name().unwrap().to_string_lossy()));
        let ok = std::process::Command::new("/usr/bin/sips").args(["-s", "format", "bmp"]).arg(src).arg("--out").arg(&out).output().unwrap();
        assert!(ok.status.success());
        parse(&std::fs::read(&out).unwrap()).unwrap()
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reads_like_sips() {
        // PNG（透明あり）と、向き 1〜8 の JPEG を Swift の層で読み、sips で BMP にした絵と画素が同じ（GDR-IO-012）
        let dir = std::env::temp_dir().join(format!("kasane-test-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fx = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut names: Vec<String> = (1..=8).map(|o| format!("orient{o}.jpg")).collect();
        names.push("alpha.png".into());
        for name in names {
            let p = fx.join(&name);
            let im = load(p.to_str().unwrap()).unwrap();
            let want = sips_bmp(&p, &dir);
            assert_eq!((im.w, im.h), (want.w, want.h), "{name}");
            assert!(im.px == want.px, "{name}: 色が sips と違う");
            assert_eq!(im.opaque, want.opaque, "{name}: 不透明が sips と違う");
        }
        // 向き 6 は横長の元を回して縦長に
        let o6 = load(fx.join("orient6.jpg").to_str().unwrap()).unwrap();
        assert!(o6.h > o6.w);
        // 絵でないファイルは案内つきで止める
        std::fs::write(dir.join("x.txt"), "not an image").unwrap();
        let e = load(dir.join("x.txt").to_str().unwrap()).err().unwrap();
        assert!(e.contains("BMP に変換してから"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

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
