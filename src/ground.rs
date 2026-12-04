//! 開始時の下地（GDR-FIT-025）: `--ground auto|色|画像|動画` の読み分け・画像と動画のコマを読む・画面に合わせる・
//! 描く場所の部分を切る・背景の濃さ（フェード）・SVG に埋める BMP と base64。
//! 下地の絵は RGBA（色は 0〜255・不透明度は 0〜1）で持ち、絵の無い所（`contain` の余り・透明な所）は不透明度 0

use crate::opts::{Set, Spec, Ty};

/// 下地の調整の値（`--ground-*`。`--ground` そのものは手書きのオプション）
pub const PREFIX: &str = "--ground-";
pub const SPECS: &[Spec] = &[
    Spec { name: "at", ty: Ty::Text("end"), help: "動画の下地のどのコマか（end 最後のコマ・秒。長さを超えたら最後のコマ）" },
    Spec { name: "fit", ty: Ty::Choice(&["cover", "contain", "stretch"], "cover"), help: "画像・動画の下地を画面に合わせる方法（cover 覆って真ん中を切る・contain 全体が入る大きさで真ん中に・stretch 縦横を別に伸ばす）" },
    Spec { name: "fade", ty: Ty::Num(0.0, 600.0, 10.0), help: "部品箱の動画で、画像・動画の下地（背景）が消える長さ（秒。0 で消さずに下地として残し、探索・SVG にも効かせる。写真へ移り始めるまでに消えるよう縮める）" },
    Spec { name: "fade-start", ty: Ty::Num(0.0, 600.0, 0.0), help: "背景が消え始める時刻（秒）" },
    Spec { name: "fade-curve", ty: Ty::Choice(&["ease", "linear"], "ease"), help: "背景の薄くなり方" },
    Spec { name: "margin-fade", ty: Ty::Num(0.0, 10.0, 0.7), help: "下地を残すとき（--ground-fade 0）、余白だけを今の地の色へ移す長さ（秒。0 で余白も残す）" },
    Spec { name: "ui-in", ty: Ty::Num(0.0, 5.0, 0.3), help: "ストリーム UI・撃ち込む UI の重ね（列・照準・弾数など）を始めに現す長さ（秒。始まりのコマを下地そのものにする）" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// `--ground` の値
#[derive(Clone, Debug, PartialEq)]
pub enum Src {
    Auto,
    Color([f64; 3]),
    Image(String),
    Video(String),
}

/// 動画として読む拡張子
pub const VIDEO_EXT: &[&str] = &["mp4", "mov", "m4v"];

/// 値を読み分ける: `auto` → 色（`rrggbb`・`#rrggbb`）→ パス（拡張子で動画か画像か）
pub fn parse(v: &str) -> Src {
    if v == "auto" {
        return Src::Auto;
    }
    if let Some(c) = crate::opts::color(v) {
        return Src::Color(c);
    }
    let ext = std::path::Path::new(v).extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    if VIDEO_EXT.contains(&ext.as_str()) { Src::Video(v.to_string()) } else { Src::Image(v.to_string()) }
}

impl Src {
    /// 画像か動画か（画面全体に合わせ、形のある下地）
    pub fn is_pic(&self) -> bool {
        matches!(self, Src::Image(_) | Src::Video(_))
    }
}

/// 下地の絵
#[derive(Clone, Debug, PartialEq)]
pub struct Pic {
    pub w: usize,
    pub h: usize,
    /// RGBA（色は 0〜255・不透明度は 0〜1）
    pub px: Vec<[f64; 4]>,
}

/// 画像か動画のコマを読む（色と auto は None）。at は `--ground-at`（`end` か秒）
pub fn load(src: &Src, at: &str) -> Result<Option<Pic>, String> {
    match src {
        Src::Image(p) => {
            let b = std::fs::read(p).map_err(|e| format!("--ground {p}: {e}"))?;
            let (w, h, px) = crate::platform::image_load(&b).ok_or_else(|| format!("--ground {p}: 色（rrggbb）でも、読める画像でもありません"))?;
            Ok(Some(Pic { w, h, px: px.iter().map(|q| [q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64 / 255.0]).collect() }))
        }
        Src::Video(p) => frame(p, at).map(Some),
        _ => Ok(None),
    }
}

/// 動画のコマ（向きを直した大きさ）。`end` は最後のコマ: 終わりの 1 秒前から尽きるまで読み、出なければ頭から読み直す（長さは音で延びうる）
fn frame(path: &str, at: &str) -> Result<Pic, String> {
    let info = crate::platform::video_info(path).map_err(|e| format!("--ground {path}: {e}"))?;
    let (w, h) = if info.rot.rem_euclid(180) == 90 { (info.h, info.w) } else { (info.w, info.h) };
    let read = |start: f64, t: f64| -> Result<Vec<u8>, String> {
        let mut f = crate::grain::Frames::open(path, &info, start, w, h)?;
        Ok(f.at(t)?.to_vec())
    };
    let rgb = match at {
        "end" => read((info.dur - 1.0).max(0.0), f64::INFINITY).or_else(|_| read(0.0, f64::INFINITY)),
        s => {
            let t: f64 = s.parse().map_err(|_| format!("--ground-at は end か秒です: {s}"))?;
            if t > info.dur {
                eprintln!("--ground-at {t} 秒は動画の長さ（{:.2} 秒）を超えるので、最後のコマを使います", info.dur);
            }
            read(t.min(info.dur), t)
        }
    }
    .map_err(|e| format!("--ground {path}: {e}"))?;
    Ok(Pic { w, h, px: rgb.as_chunks::<3>().0.iter().map(|q| [q[0] as f64, q[1] as f64, q[2] as f64, 1.0]).collect() })
}

/// 画面への合わせ方（`--ground-fit`）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    Cover,
    Contain,
    Stretch,
}

impl Fit {
    pub fn parse(s: &str) -> Fit {
        match s {
            "contain" => Fit::Contain,
            "stretch" => Fit::Stretch,
            _ => Fit::Cover,
        }
    }
}

/// 下地の絵を画面（sw×sh）に合わせた RGBA（絵の無い所は不透明度 0）。倍率が 1 で同じ大きさなら補間せずに写す
pub fn place(pic: &Pic, sw: usize, sh: usize, fit: Fit) -> Vec<[f64; 4]> {
    if pic.w == sw && pic.h == sh {
        return pic.px.clone();
    }
    let (kx, ky) = match fit {
        Fit::Stretch => (sw as f64 / pic.w as f64, sh as f64 / pic.h as f64),
        Fit::Cover => {
            let k = (sw as f64 / pic.w as f64).max(sh as f64 / pic.h as f64);
            (k, k)
        }
        Fit::Contain => {
            let k = (sw as f64 / pic.w as f64).min(sh as f64 / pic.h as f64);
            (k, k)
        }
    };
    // 画面の画素の真ん中 → 絵の座標（真ん中どうしを合わせる）
    let (ox, oy) = ((sw as f64 - pic.w as f64 * kx) / 2.0, (sh as f64 - pic.h as f64 * ky) / 2.0);
    let mut out = vec![[0.0; 4]; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let u = (x as f64 + 0.5 - ox) / kx - 0.5;
            let v = (y as f64 + 0.5 - oy) / ky - 0.5;
            if u < -0.5 || v < -0.5 || u > pic.w as f64 - 0.5 || v > pic.h as f64 - 0.5 {
                continue;
            }
            out[y * sw + x] = bilinear(pic, u, v);
        }
    }
    out
}

fn bilinear(pic: &Pic, u: f64, v: f64) -> [f64; 4] {
    let u = u.clamp(0.0, (pic.w - 1) as f64);
    let v = v.clamp(0.0, (pic.h - 1) as f64);
    let (x0, y0) = (u.floor() as usize, v.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(pic.w - 1), (y0 + 1).min(pic.h - 1));
    let (fx, fy) = (u - x0 as f64, v - y0 as f64);
    let at = |x: usize, y: usize| pic.px[y * pic.w + x];
    std::array::from_fn(|c| (at(x0, y0)[c] * (1.0 - fx) + at(x1, y0)[c] * fx) * (1.0 - fy) + (at(x0, y1)[c] * (1.0 - fx) + at(x1, y1)[c] * fx) * fy)
}

/// 画面に合わせた下地から、四角（ox, oy, pw, ph。画面の座標）を w×h に縮めて切る（探索の始めの絵・SVG の地）
pub fn crop(scr: &[[f64; 4]], sw: usize, sh: usize, r: (f64, f64, f64, f64), w: usize, h: usize) -> Vec<[f64; 4]> {
    let pic = Pic { w: sw, h: sh, px: scr.to_vec() };
    let (kx, ky) = (r.2 / w as f64, r.3 / h as f64);
    (0..w * h).map(|i| bilinear(&pic, r.0 + ((i % w) as f64 + 0.5) * kx - 0.5, r.1 + ((i / w) as f64 + 0.5) * ky - 0.5)).collect()
}

/// RGBA を、絵の無い所を色 fill で埋めた RGB にする（透明な所は fill の上に重ねる）
pub fn over(px: &[[f64; 4]], fill: [f64; 3]) -> Vec<f64> {
    px.iter().flat_map(|q| (0..3).map(move |c| q[c] * q[3] + fill[c] * (1.0 - q[3]))).collect()
}

/// 画面の RGB: 絵の無い所は、四角 r（描く場所）の中は fill_in、外は fill_out
pub fn screen(scr: &[[f64; 4]], sw: usize, r: (f64, f64, f64, f64), fill_in: [f64; 3], fill_out: [f64; 3]) -> Vec<f64> {
    let mut out = Vec::with_capacity(scr.len() * 3);
    for (i, q) in scr.iter().enumerate() {
        let (x, y) = ((i % sw) as f64 + 0.5, (i / sw) as f64 + 0.5);
        let f = if x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 { fill_in } else { fill_out };
        for c in 0..3 {
            out.push(q[c] * q[3] + f[c] * (1.0 - q[3]));
        }
    }
    out
}

/// 背景の濃さ（1 = 下地のまま・0 = 消えた）。v は動画の時刻・start から len 秒で消える・ease なら 3 次のなめらか
pub fn weight(v: f64, start: f64, len: f64, ease: bool) -> f64 {
    if len <= 0.0 {
        return if v < start { 1.0 } else { 0.0 };
    }
    let u = ((v - start) / len).clamp(0.0, 1.0);
    1.0 - if ease { u * u * (3.0 - 2.0 * u) } else { u }
}

/// フェードの長さを、写真へ移り始める時刻 end までに終わるように縮める（縮めたら知らせの文も返す）
pub fn fit_fade(start: f64, len: f64, end: f64) -> (f64, Option<String>) {
    if start + len <= end + 1e-9 {
        return (len, None);
    }
    let l = (end - start).max(0.0);
    (l, Some(format!("背景のフェードを {len} 秒から {l:.2} 秒に縮めました（写真へ移り始める {end:.2} 秒までに消えるように。--ground-fade）")))
}

/// 24 ビットの BMP（下から上の行・行は 4 バイトにそろえる）
pub fn bmp(rgb: &[u8], w: usize, h: usize) -> Vec<u8> {
    let row = (w * 3).div_ceil(4) * 4;
    let size = 54 + row * h;
    let mut b = Vec::with_capacity(size);
    let u32le = |b: &mut Vec<u8>, x: u32| b.extend_from_slice(&x.to_le_bytes());
    b.extend_from_slice(b"BM");
    u32le(&mut b, size as u32);
    u32le(&mut b, 0);
    u32le(&mut b, 54);
    u32le(&mut b, 40);
    u32le(&mut b, w as u32);
    u32le(&mut b, h as u32);
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    for _ in 0..6 {
        u32le(&mut b, 0);
    }
    for y in (0..h).rev() {
        for x in 0..w {
            let o = (y * w + x) * 3;
            b.extend_from_slice(&[rgb[o + 2], rgb[o + 1], rgb[o]]);
        }
        b.resize(b.len() + row - w * 3, 0);
    }
    b
}

/// base64（標準の字・= で埋める）
pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                s.push(T[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_values() {
        assert_eq!(parse("auto"), Src::Auto);
        assert_eq!(parse("#ff0000"), Src::Color([255.0, 0.0, 0.0]));
        assert_eq!(parse("00ff00"), Src::Color([0.0, 255.0, 0.0]));
        assert_eq!(parse("prev.MP4"), Src::Video("prev.MP4".into()));
        assert_eq!(parse("a.mov"), Src::Video("a.mov".into()));
        assert_eq!(parse("./abcdef"), Src::Image("./abcdef".into()));
        assert_eq!(parse("bg.png"), Src::Image("bg.png".into()));
    }

    fn pic(w: usize, h: usize) -> Pic {
        Pic { w, h, px: (0..w * h).map(|i| [i as f64, 0.0, 0.0, 1.0]).collect() }
    }

    /// 合わせ方: 同じ大きさは写す・cover は覆って真ん中を切る・contain は余りが透明
    #[test]
    fn place_fits() {
        let p = pic(4, 2);
        assert_eq!(place(&p, 4, 2, Fit::Cover), p.px);
        // 4×2 を 2×2 に cover: 倍率 1（縦が合う）・横の真ん中 2 列（1 と 2）
        let c = place(&p, 2, 2, Fit::Cover);
        assert_eq!(c.iter().map(|q| q[0]).collect::<Vec<_>>(), [1.0, 2.0, 5.0, 6.0]);
        // 4×2 を 4×4 に contain: 倍率 1・上下 1 行ずつ余り（透明）
        let c = place(&p, 4, 4, Fit::Contain);
        assert_eq!(c[0][3], 0.0);
        assert_eq!(c[4][0], 0.0);
        assert_eq!(c[15][3], 0.0);
        // stretch は全部に絵
        assert!(place(&p, 8, 8, Fit::Stretch).iter().all(|q| q[3] == 1.0));
    }

    #[test]
    fn crop_and_screen() {
        let p = pic(4, 4);
        // 四角 (1,1,2,2) を 2×2 に: 等倍で写る
        let c = crop(&p.px, 4, 4, (1.0, 1.0, 2.0, 2.0), 2, 2);
        assert_eq!(c.iter().map(|q| q[0]).collect::<Vec<_>>(), [5.0, 6.0, 9.0, 10.0]);
        let t = vec![[0.0, 0.0, 0.0, 0.0]; 4];
        let s = screen(&t, 2, (0.0, 0.0, 1.0, 2.0), [1.0, 1.0, 1.0], [9.0, 9.0, 9.0]);
        assert_eq!(s, [1.0, 1.0, 1.0, 9.0, 9.0, 9.0, 1.0, 1.0, 1.0, 9.0, 9.0, 9.0]);
        assert_eq!(over(&[[100.0, 0.0, 0.0, 0.5]], [0.0, 0.0, 200.0]), [50.0, 0.0, 100.0]);
    }

    #[test]
    fn weights_and_fit() {
        assert_eq!(weight(0.0, 0.0, 10.0, true), 1.0);
        assert_eq!(weight(10.0, 0.0, 10.0, true), 0.0);
        assert!((weight(5.0, 0.0, 10.0, true) - 0.5).abs() < 1e-9);
        assert!((weight(2.5, 0.0, 10.0, false) - 0.75).abs() < 1e-9);
        assert_eq!(weight(1.0, 2.0, 0.0, true), 1.0);
        assert_eq!(fit_fade(0.0, 10.0, 20.0), (10.0, None));
        let (l, note) = fit_fade(1.0, 10.0, 6.0);
        assert!((l - 5.0).abs() < 1e-9 && note.is_some());
    }

    #[test]
    fn bmp_and_base64() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b""), "");
        let b = bmp(&[255, 0, 0, 0, 255, 0], 2, 1);
        assert_eq!(&b[..2], b"BM");
        assert_eq!(b.len(), 54 + 8);
        assert_eq!(&b[54..60], &[0, 0, 255, 0, 255, 0]);
    }
}
