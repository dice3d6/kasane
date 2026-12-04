//! 箱 UI の画面の割り付けと文字の並べ方（ラベル・大きな文字・題・写真の四角・ぼかした地）。`src/parts.rs` から移した（GDR-DEV-011）

use super::*;

/// 文言の絵（ラベルの帯・大きな文字）。描く指示の列を Swift の層で絵にする（GDR-IO-014）
pub(super) fn label_items(text: &str, dark: bool, w: usize) -> Vec<Item> {
    let units: f64 = text.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum::<f64>().max(1.0);
    let fs = 30.0f64.min(w as f64 * 0.85 / units);
    let rgb = if dark { [0x20, 0x20, 0x24] } else { [0xf4, 0xf4, 0xf4] };
    vec![Item::Text { x: (w / 2) as f64, y: LH as f64 / 2.0 + fs * 0.35, size: fs, weight: 600, rgb, a: 1.0, text: text.to_string() }]
}

pub(super) fn big_items(text: &str, w: usize) -> Vec<Item> {
    let units: f64 = text.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum::<f64>().max(1.0);
    let fs = 64.0f64.min(w as f64 * 0.85 / units);
    vec![
        Item::Rect { x: 0.0, y: 0.0, w: w as f64, h: BH as f64, rgb: [0, 0, 0], a: 0.55 },
        Item::Text { x: (w / 2) as f64, y: BH as f64 / 2.0 + fs * 0.35, size: fs, weight: 600, rgb: [255, 255, 255], a: 1.0, text: text.to_string() },
    ]
}

/// 題の文字の絵（白の太字・影付き。幅 w × 高さ h の真ん中）
pub(super) fn title_items(text: &str, w: usize, h: usize) -> Vec<Item> {
    let units: f64 = text.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum::<f64>().max(1.0);
    let fs = TITLE_FS.min(h as f64 * 0.6).min(w as f64 * 0.9 / units);
    let (x, y) = (w as f64 / 2.0, h as f64 / 2.0 + fs * 0.35);
    vec![
        Item::Text { x: x + 2.0, y: y + 2.0, size: fs, weight: 700, rgb: [0, 0, 0], a: 0.5, text: text.to_string() },
        Item::Text { x, y, size: fs, weight: 700, rgb: [255, 255, 255], a: 1.0, text: text.to_string() },
    ]
}

/// 題の置き場所（左・上・幅・高さ）と文言: 横長は絵の上下の余白（狭い行は出さない）、縦長は絵の上の帯に 1 行（GDR-ANIM-015）
pub(super) fn title_places(l: &Layout, landscape: bool, t: &(String, Option<String>)) -> Vec<(usize, usize, usize, usize, String)> {
    let (sw, sh) = l.dim;
    if landscape {
        // 上下の余白の小さいほうで 2 行まとめて決める（丸めで上下が 1 画素ずれても片方だけにならない。レビュー A-1）
        if l.oy.min(sh as f64 - l.oy - l.ph) < TITLE_MIN {
            return Vec::new();
        }
        let rows = [(0.0, l.oy, t.0.clone()), (l.oy + l.ph, sh as f64, t.1.clone().unwrap_or_default())];
        rows.into_iter().filter(|r| !r.2.is_empty()).map(|(y0, y1, s)| (l.ox as usize, y0 as usize, l.pw as usize, (y1 - y0) as usize, s)).collect()
    } else {
        let s = [t.0.as_str(), t.1.as_deref().unwrap_or("")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("　");
        let _ = sh;
        vec![(0, 28, sw, TITLE_BAND as usize, s)]
    }
}

/// 画面の配置（GDR-ANIM-010）: 画面の大きさ・絵の倍率と場所・ラベルの帯の上・箱・文字の絵を置く左と幅
#[derive(Clone, Copy, Debug)]
pub(super) struct Layout {
    pub(super) dim: (usize, usize),
    pub(super) sc: f64,
    pub(super) pw: f64,
    pub(super) ph: f64,
    pub(super) ox: f64,
    pub(super) oy: f64,
    pub(super) ly: f64,
    pub(super) bx0: f64,
    pub(super) by0: f64,
    pub(super) bx1: f64,
    pub(super) by1: f64,
    pub(super) tx: f64,
    pub(super) tw: usize,
    /// 完成度のメーターの帯（左・上・右・下）と、絵に重ねるか（GDR-ANIM-028）
    pub(super) meter: Option<(f64, f64, f64, f64)>,
    pub(super) meter_over: bool,
}

/// 横長の絵の枠の最大の幅
pub(super) const LAND_PIC_W: f64 = 800.0;

/// 縦長（720×1280）: 絵は上の枠（672×850）、その下にラベルの帯と箱。横長（1280×720）: 絵は左の枠（最大 800×672）、絵の右の残りにラベルの帯と箱
#[cfg(test)]
pub(super) fn layout(iw: usize, ih: usize, landscape: bool, title: bool) -> Layout {
    layout_m(iw, ih, landscape, title, None)
}

/// 部品箱の動画の画面の大きさと、その中の描く場所の四角（左・上・幅・高さ。画面の座標）。
/// 探索の前に、開始時の下地を画面に合わせて描く場所の部分を切るために使う（GDR-FIT-025）。
/// 箱 UI は `layout_m`、ストリーム UI・撃ち込む UI は画面に収まる大きさで真ん中（それぞれの `write` と同じ求め方）
pub fn pic_rect(ui: Ui, iw: usize, ih: usize, landscape: bool, title: bool, meter: Option<(MeterPos, f64)>) -> ((usize, usize), (f64, f64, f64, f64)) {
    match ui {
        Ui::Box => {
            let l = layout_m(iw, ih, landscape, title, meter);
            (l.dim, (l.ox, l.oy, l.pw, l.ph))
        }
        Ui::Stream | Ui::Shot => {
            let (sw, sh) = if landscape { (H, W) } else { (W, H) };
            let (w, h) = (iw as f64, ih as f64);
            let sc = (sw as f64 / w).min(sh as f64 / h);
            let (pwi, phi) = ((w * sc).round() as usize, (h * sc).round() as usize);
            ((sw, sh), (((sw - pwi) / 2) as f64, ((sh - phi) / 2) as f64, pwi as f64, phi as f64))
        }
    }
}

pub(super) fn layout_m(iw: usize, ih: usize, landscape: bool, title: bool, meter: Option<(MeterPos, f64)>) -> Layout {
    let mut l = layout_base(iw, ih, landscape, title);
    if let Some((pos, mh)) = meter {
        let (sw, _) = l.dim;
        match pos {
            MeterPos::Top if landscape => {
                l.meter = Some((l.bx0, 24.0, l.bx1, 24.0 + mh));
                l.ly = 24.0 + mh + 6.0;
                l.by0 = l.ly + LH as f64 + 6.0;
            }
            MeterPos::Top => {
                let y0 = l.oy + l.ph + 6.0;
                l.meter = Some((24.0, y0, sw as f64 - 24.0, y0 + mh));
                l.ly = y0 + mh + 6.0;
                l.by0 = l.ly + LH as f64 + 6.0;
            }
            MeterPos::Bottom => {
                l.by1 -= mh + 6.0;
                l.meter = Some((l.bx0, l.by1 + 6.0, l.bx1, l.by1 + 6.0 + mh));
            }
            MeterPos::Overlay => {
                l.meter = Some((l.ox, l.oy + l.ph - mh, l.ox + l.pw, l.oy + l.ph));
                l.meter_over = true;
            }
        }
    }
    l
}

pub(super) fn layout_base(iw: usize, ih: usize, landscape: bool, title: bool) -> Layout {
    let (w, h) = (iw as f64, ih as f64);
    if landscape {
        // 絵は左に寄せて最大 800×672、箱は絵の右の残り全部（レビュー A-1）
        let (sw, sh) = (H, W);
        let (aw, ah) = (LAND_PIC_W, sh as f64 - 48.0);
        let sc = (aw / w).min(ah / h);
        let (pw, ph) = ((w * sc).round(), (h * sc).round());
        let (ox, oy) = (24.0, (24.0 + (ah - ph) / 2.0).round());
        let (bx0, bx1) = (ox + pw + 24.0, sw as f64 - 24.0);
        let ly = 24.0;
        Layout { dim: (sw, sh), sc, pw, ph, ox, oy, ly, bx0, by0: ly + LH as f64 + 6.0, bx1, by1: sh as f64 - 24.0, tx: bx0, tw: (bx1 - bx0) as usize, meter: None, meter_over: false }
    } else {
        // 題があれば、絵の上に題の帯を空けて枠を下げる（GDR-ANIM-015）
        let tb = if title { TITLE_BAND } else { 0.0 };
        let sc = (672.0 / w).min((850.0 - tb) / h);
        let (pw, ph) = ((w * sc).round(), (h * sc).round());
        let (ox, oy) = (((W as f64 - pw) / 2.0).round(), 28.0 + tb);
        let ly = oy + ph + 10.0;
        Layout { dim: (W, H), sc, pw, ph, ox, oy, ly, bx0: 24.0, by0: ly + LH as f64 + 6.0, bx1: W as f64 - 24.0, by1: H as f64 - 24.0, tx: 0.0, tw: W, meter: None, meter_over: false }
    }
}

/// 完成形の写真の四角（左・上・幅・高さ）: 画面を覆う倍率と、収める倍率で切ってよい割合まで広げた倍率の小さいほう（GDR-ANIM-011。境目で飛ばない）
pub(super) fn full_rect(w: f64, h: f64, sw: f64, sh: f64) -> (f64, f64, f64, f64) {
    let s = (sw / w).max(sh / h).min((sw / w).min(sh / h) / (1.0 - CROP_MAX));
    let (fw, fh) = (w * s, h * s);
    ((sw - fw) / 2.0, (sh - fh) / 2.0, fw, fh)
}


/// 画面を覆う大きさの写真をぼかして 0.6 倍に暗くした絵（movie のぼかしと同じ作り）
pub(super) fn blurred_bg(photo: &[f64], w: usize, h: usize, sw: usize, sh: usize) -> Vec<f64> {
    let (mw, mh) = (sw.div_ceil(8), sh.div_ceil(8));
    let s = (sw as f64 / w as f64).max(sh as f64 / h as f64);
    let mut small = vec![0.0; mw * mh * 3];
    for y in 0..mh {
        for x in 0..mw {
            let (u, v) = (((x * 8 + 4) as f64 - sw as f64 / 2.0) / s + w as f64 / 2.0 - 0.5, ((y * 8 + 4) as f64 - sh as f64 / 2.0) / s + h as f64 / 2.0 - 0.5);
            small[(y * mw + x) * 3..(y * mw + x) * 3 + 3].copy_from_slice(&crate::raster::bilinear(photo, w, h, u, v));
        }
    }
    let rad = ((0.04 * sw.min(sh) as f64) / 8.0).round().max(1.0) as i64;
    for _ in 0..3 {
        small = crate::raster::box_blur(&small, mw, mh, rad);
    }
    let mut out = vec![0.0; sw * sh * 3];
    for y in 0..sh {
        for x in 0..sw {
            let c = crate::raster::bilinear(&small, mw, mh, (x as f64 + 0.5) / 8.0 - 0.5, (y as f64 + 0.5) / 8.0 - 0.5);
            for k in 0..3 {
                out[(y * sw + x) * 3 + k] = c[k] * 0.6;
            }
        }
    }
    out
}
