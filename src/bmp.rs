//! 24 / 32 bit の非圧縮 BMP を読む。BMP でない絵は macOS の sips に BMP への変換を任せる（GDR-IO-001）。

/// 読んだ画像。px は RGB（0〜255）。opaque は透明のある絵のときだけ、画素ごとの不透明（α ≥ 128。GDR-IO-008）
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f64; 3]>,
    pub opaque: Option<Vec<bool>>,
}

/// 絵を読む。BMP でなければ sips で BMP にしてから読む（向きは sips が直す）
pub fn load(path: &str) -> Result<Image, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.starts_with(b"BM") {
        return parse(&b).map_err(|e| format!("{path}: {e}"));
    }
    convert(path).map_err(|e| {
        format!("{path}: {e}\nBMP に変換してから渡してください（例: sips -s format bmp 入力.jpg --out 入力.bmp）")
    })
}

/// sips で BMP に変換して読む。成功は「終了コード 0・出力がある・BMP として読める」の 3 つで見る
fn convert(path: &str) -> Result<Image, String> {
    const SIPS: &str = "/usr/bin/sips";
    if !std::path::Path::new(SIPS).exists() {
        return Err("BMP ではありません（変換に使う sips がありません）".into());
    }
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("kasane-{}-{n}.bmp", std::process::id()));
    let out = std::process::Command::new(SIPS)
        .args(["-s", "format", "bmp"])
        .arg(path)
        .arg("--out")
        .arg(&tmp)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .output();
    let res = match out {
        Err(e) => Err(format!("sips を呼べません: {e}")),
        Ok(o) if !o.status.success() => Err(format!("sips が失敗しました: {}", String::from_utf8_lossy(&o.stderr).trim())),
        Ok(_) => match std::fs::read(&tmp) {
            Err(_) => Err("sips が絵を書き出しませんでした（絵として読めないファイルかもしれません）".into()),
            Ok(b) => parse(&b).map_err(|e| format!("sips の出力が読めません: {e}")),
        },
    };
    let _ = std::fs::remove_file(&tmp);
    res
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

    #[cfg(target_os = "macos")]
    #[test]
    fn converts_with_sips() {
        // BMP を sips で PNG にし、それを load で読み戻す
        let dir = std::env::temp_dir().join(format!("kasane-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (b, p) = (dir.join("a.bmp"), dir.join("a.png"));
        let px: Vec<[u8; 3]> = (0..12).map(|i| [i * 20, 255 - i * 20, 7]).collect();
        std::fs::write(&b, encode(4, 3, &px)).unwrap();
        let ok = std::process::Command::new("/usr/bin/sips").args(["-s", "format", "png"]).arg(&b).arg("--out").arg(&p).output().unwrap();
        assert!(ok.status.success());
        let im = load(p.to_str().unwrap()).unwrap();
        assert_eq!((im.w, im.h), (4, 3));
        assert_eq!(im.px[5], [100.0, 155.0, 7.0]);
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
