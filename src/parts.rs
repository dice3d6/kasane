//! 部品箱の動画（GDR-ANIM-005・006）。描き終えた図形を面積で 5 つの箱に分け、箱から 1 つずつ絵へ運んで完成させ、
//! はじけて元の写真へ。見た目はユーザーと詰めた試作（別のセッションの tmp/parts_proto/parts_proto.rs）の値に合わせる。
//! 図形は画面の座標の凸多角形（楕円は 24 角形）にして、縁をぼかして塗る（着いた図形も飛んでいる図形も同じ描き方）。

use crate::fit::{Geom, Shape};
use crate::hype::{Hype, MeterHide, MeterPos};
use crate::movie::{Open, Sink};
use crate::quiz::{self, Item, Overlay};
use std::f64::consts::PI;

pub mod shot;
pub mod stream;

/// 画面（縦長に固定）と 1 秒のコマの数
pub const W: usize = 720;
pub const H: usize = 1280;
const FPS: f64 = 30.0;
/// 図形の面積（絵の面積に対する %）でグループに分ける境目と、グループの数
const TH: [f64; 4] = [3.0, 0.6, 0.1, 0.03];
pub const G: usize = 6;
/// 6 つ目の大きさ「超極小」の境目（%）と、それを使う図形の数（これを超えるとき。GDR-ANIM-012）
const FINE_TH: f64 = 0.01;
const FINE_FROM: usize = 3000;
/// 文言の席の数（箱 1〜5・しめの間・完成形。GDR-ANIM-006）。超極小の箱は極小の席（GDR-ANIM-012）
pub const SEATS: usize = 7;
const SEAT_GAP: usize = 5;
fn seat(g: usize) -> usize {
    g.min(4)
}
/// 図形の数の上限（箱の中が読めない。GDR-ANIM-005・012）
pub const MAX_SHAPES: usize = 6000;
/// 場面ごとに止める長さの既定（秒）
pub const PAUSE: f64 = 0.5;
/// 文言の基本の組（ユーザーの表。完成形は --answer。GDR-ANIM-006）
pub const QUIZ_TEXTS: [&str; 6] = ["ここで分かったら「ガチ恋！」", "最推し級", "やや推しかな？", "ふつう！", "マ？", "正解は・・・"];

/// 箱の色の候補（名前・色）
const BOXES: [(&str, [f64; 3]); 6] = [
    ("チャコール", [40.0, 44.0, 52.0]),
    ("クリーム", [238.0, 230.0, 212.0]),
    ("ネイビー", [26.0, 38.0, 80.0]),
    ("ミント", [190.0, 214.0, 202.0]),
    ("テラコッタ", [150.0, 80.0, 60.0]),
    ("ラベンダー", [204.0, 196.0, 228.0]),
];
/// 画面の地の色
pub(crate) const PAGE: [f64; 3] = [24.0, 26.0, 31.0];
/// 箱ごとの、運ぶ長さ（秒）・飛ぶ時間（秒）
const SPAN: [f64; G] = [7.0, 8.0, 8.0, 8.0, 10.0, 10.0];
const FLY: [f64; G] = [1.6, 1.3, 1.0, 0.8, 0.7, 0.6];
/// 箱が滑る時間・入ってから運び始めるまでの間・最後が着いてから抜けるまで・最後の箱が抜けた後の間・はじける時間・写真で止める時間
const SLIDE: f64 = 1.0;
const WAIT: f64 = 1.2;
const LEAVE: f64 = 0.6;
const GAP: f64 = 1.2;
const SCATTER: f64 = 2.4;
const HOLD: f64 = 4.0;
/// 完成形で写真が画面いっぱいに広がる時間・切り抜いてよい割合（GDR-ANIM-011）
const ZOOM: f64 = 0.8;
/// 逆向きの型（GDR-ANIM-014）: 始めに写真を見せる長さ・終わる所（今の型の時刻。下地が残っている）・終わりに止める長さ
const R_PHOTO: f64 = 1.5;
const R_END: f64 = 1.0;
const R_HOLD: f64 = 1.8;
/// 題（GDR-ANIM-015）: 縦長で絵の上に空ける帯の高さ・文字の大きさの上限・出す余白の高さの下限
const TITLE_BAND: f64 = 72.0;
const TITLE_FS: f64 = 56.0;
const TITLE_MIN: f64 = 40.0;
const CROP_MAX: f64 = 0.25;
/// 雪崩（GDR-ANIM-008）: 1 つの雪崩の長さ・位置に比例する部分・揺らし・次の雪崩までの間（長さに対する比）
const AV_LEN: f64 = 8.0;
const AV_SPREAD: f64 = 0.85;
const AV_JITTER: f64 = 0.3;
const AV_NEXT: f64 = 0.4;
/// ラベルの帯の高さ・大きな文字の帯の高さ
const LH: usize = 56;
const BH: usize = 120;

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

fn ease_out(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn rnd(i: usize, k: u64) -> f64 {
    let mut z = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xD1B5_4A32_D192_ED03);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

fn lum(c: [f64; 3]) -> f64 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// 色相（0〜1）。灰色は −1（先頭にまとめる）
fn hue(c: [f64; 3]) -> f64 {
    let (r, g, b) = (c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    let mx = r.max(g).max(b);
    let d = mx - r.min(g).min(b);
    if d < 0.08 {
        return -1.0;
    }
    let h = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    h / 6.0
}

/// 色の差（redmean。見た目の差に近い）
fn cdist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let rm = (a[0] + b[0]) / 2.0;
    let (dr, dg, db) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    ((2.0 + rm / 256.0) * dr * dr + 4.0 * dg * dg + (2.0 + (255.0 - rm) / 256.0) * db * db).sqrt()
}

/// 図形を凸多角形の頂点にする（評価の座標。楕円は 24 角形）
pub fn polygon(g: &Geom) -> Vec<(f64, f64)> {
    match g {
        Geom::Ellipse(e) => {
            let (si, co) = e.a.sin_cos();
            (0..24)
                .map(|k| {
                    let t = 2.0 * PI * k as f64 / 24.0;
                    let (u, v) = (e.rx * t.cos(), e.ry * t.sin());
                    (e.x + u * co - v * si, e.y + u * si + v * co)
                })
                .collect()
        }
        // 数字は字の箱の 4 つの角で代わりにする（部品箱では使わない。GDR-FIT-016）
        Geom::Rect(e) | Geom::Glyph { e, .. } => e.corners().to_vec(),
        Geom::Tri(p) => p.to_vec(),
    }
}

pub fn area(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1).sum::<f64>().abs() / 2.0
}

/// 面積（絵の面積に対する %）からグループ
pub fn group(pct: f64) -> usize {
    TH.iter().position(|&t| pct >= t).unwrap_or(4)
}

/// 凸多角形を塗る（縁は辺までの距離でぼかす）。clip: 塗る範囲。out_a: 範囲の外に掛ける濃さ
fn fill(buf: &mut [f64], (sw, sh): (usize, usize), p: &[(f64, f64)], col: [f64; 3], alpha: f64, clip: Option<(f64, f64, f64, f64)>, out_a: f64) {
    let n = p.len();
    if n < 3 || alpha <= 0.0 {
        return;
    }
    let mut ar = 0.0;
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        ar += a.0 * b.1 - b.0 * a.1;
    }
    let sg = if ar >= 0.0 { 1.0 } else { -1.0 };
    let edges: Vec<(f64, f64, f64)> = (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = (dx * dx + dy * dy).sqrt().max(1e-9);
            let (nx, ny) = (-dy * sg / l, dx * sg / l);
            (nx, ny, -(nx * a.0 + ny * a.1))
        })
        .collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in p {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    if x1 < 0.0 || y1 < 0.0 || x0 > sw as f64 || y0 > sh as f64 {
        return;
    }
    let (xa, ya) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
    let xb = x1.ceil().min(sw as f64 - 1.0).max(0.0) as usize;
    let yb = y1.ceil().min(sh as f64 - 1.0).max(0.0) as usize;
    for y in ya..=yb {
        let py = y as f64 + 0.5;
        for x in xa..=xb {
            let px = x as f64 + 0.5;
            let mut d = f64::MAX;
            for e in &edges {
                d = d.min(e.0 * px + e.1 * py + e.2);
            }
            let cov = (d + 0.5).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let mut a = cov * alpha;
            if let Some((cx0, cy0, cx1, cy1)) = clip {
                let inside = (px - cx0).min(cx1 - px).min(py - cy0).min(cy1 - py);
                let k = (inside + 0.5).clamp(0.0, 1.0);
                a *= k + (1.0 - k) * out_a;
            }
            if a <= 0.0 {
                continue;
            }
            let o = (y * sw + x) * 3;
            for c in 0..3 {
                buf[o + c] = buf[o + c] * (1.0 - a) + col[c] * a;
            }
        }
    }
}

/// 部品の形（凸の多角形 1 つか、数字の字形のいくつもの輪郭。GDR-FIT-016）
#[derive(Clone)]
struct Outline {
    convex: bool,
    cs: Vec<Vec<(f64, f64)>>,
}

/// 部品を塗る（凸なら fill、数字は非零の巻き数で塗る）
fn fill_shape(buf: &mut [f64], dim: (usize, usize), o: &Outline, col: [f64; 3], alpha: f64, clip: Option<(f64, f64, f64, f64)>, out_a: f64) {
    if o.convex {
        fill(buf, dim, &o.cs[0], col, alpha, clip, out_a);
    } else {
        fill_nonzero(buf, dim, &o.cs, col, alpha, clip, out_a);
    }
}

/// いくつもの輪郭で囲まれた所（非零の巻き数）を塗る。縁は画素を縦に 4 本の線に分け、線ごとの区間の重なりでぼかす
fn fill_nonzero(buf: &mut [f64], (sw, sh): (usize, usize), cs: &[Vec<(f64, f64)>], col: [f64; 3], alpha: f64, clip: Option<(f64, f64, f64, f64)>, out_a: f64) {
    if alpha <= 0.0 {
        return;
    }
    let mut ed: Vec<(f64, f64, f64, f64)> = Vec::new();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for c in cs.iter().filter(|c| c.len() >= 3) {
        let mut prev = *c.last().unwrap();
        for &q in c {
            ed.push((prev.0, prev.1, q.0, q.1));
            prev = q;
            x0 = x0.min(q.0);
            y0 = y0.min(q.1);
            x1 = x1.max(q.0);
            y1 = y1.max(q.1);
        }
    }
    if ed.is_empty() || x1 < 0.0 || y1 < 0.0 || x0 > sw as f64 || y0 > sh as f64 {
        return;
    }
    const L: usize = 4;
    let (xa, ya) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
    let xb = (x1.ceil().max(0.0) as usize).min(sw);
    let yb = (y1.ceil().max(0.0) as usize).min(sh);
    let (mut xs, mut iv, mut row) = (Vec::new(), Vec::new(), vec![0.0f64; xb.saturating_sub(xa) + 1]);
    for y in ya..yb {
        iv.clear();
        for k in 0..L {
            crate::glyph::spans(&ed, y as f64 + (k as f64 + 0.5) / L as f64, &mut xs, &mut iv);
        }
        if iv.is_empty() {
            continue;
        }
        row.iter_mut().for_each(|v| *v = 0.0);
        for &(a, b) in &iv {
            let (a, b) = (a.max(xa as f64), b.min(xb as f64));
            if a >= b {
                continue;
            }
            for x in (a.floor() as usize)..(b.ceil() as usize).min(xb) {
                row[x - xa] += (b.min(x as f64 + 1.0) - a.max(x as f64)).max(0.0) / L as f64;
            }
        }
        let py = y as f64 + 0.5;
        for x in xa..xb {
            let cov = row[x - xa].min(1.0);
            if cov <= 0.0 {
                continue;
            }
            let mut a = cov * alpha;
            if let Some((cx0, cy0, cx1, cy1)) = clip {
                let px = x as f64 + 0.5;
                let inside = (px - cx0).min(cx1 - px).min(py - cy0).min(cy1 - py);
                let k = (inside + 0.5).clamp(0.0, 1.0);
                a *= k + (1.0 - k) * out_a;
            }
            if a <= 0.0 {
                continue;
            }
            let o = (y * sw + x) * 3;
            for c in 0..3 {
                buf[o + c] = buf[o + c] * (1.0 - a) + col[c] * a;
            }
        }
    }
}

fn rect(buf: &mut [f64], d: (usize, usize), x0: f64, y0: f64, x1: f64, y1: f64, col: [f64; 3], a: f64) {
    fill(buf, d, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], col, a, None, 1.0);
}

/// RGBA の絵を、左上 (x0, y0) で重ねる（濃さ k）。画面の外の画素は飛ばす
fn blit(buf: &mut [f64], (sw, sh): (usize, usize), o: &Overlay, ow: usize, x0: f64, y0: f64, k: f64) {
    let oh = o.px.len() / ow;
    for y in 0..oh {
        let yf = y as f64 + y0;
        if yf < 0.0 {
            continue;
        }
        let yy = yf as usize;
        if yy >= sh {
            break;
        }
        for x in 0..ow {
            let xx = x as f64 + x0;
            if xx < 0.0 || xx >= sw as f64 {
                continue;
            }
            let p = o.px[y * ow + x];
            let a = p[3] as f64 / 255.0 * k;
            if a <= 0.0 {
                continue;
            }
            let i = (yy * sw + xx as usize) * 3;
            for c in 0..3 {
                buf[i + c] = buf[i + c] * (1.0 - a) + p[c] as f64 * a;
            }
        }
    }
}

/// 四角 (x0, y0)〜(x1, y1) の中を (dx, dy) 画素ずらす。空いた所は色 bg（揺れ。GDR-ANIM-028）
fn shift(buf: &mut [f64], (sw, sh): (usize, usize), r: (f64, f64, f64, f64), dx: f64, dy: f64, bg: [f64; 3]) {
    let (dx, dy) = (dx.round() as i64, dy.round() as i64);
    if dx == 0 && dy == 0 {
        return;
    }
    let (x0, y0) = (r.0.max(0.0) as i64, r.1.max(0.0) as i64);
    let (x1, y1) = ((r.2 as i64).min(sw as i64), (r.3 as i64).min(sh as i64));
    let src = buf.to_vec();
    for y in y0..y1 {
        for x in x0..x1 {
            let (sx, sy) = (x - dx, y - dy);
            let o = (y as usize * sw + x as usize) * 3;
            if sx >= x0 && sx < x1 && sy >= y0 && sy < y1 {
                let q = (sy as usize * sw + sx as usize) * 3;
                buf[o..o + 3].copy_from_slice(&src[q..q + 3]);
            } else {
                buf[o..o + 3].copy_from_slice(&bg);
            }
        }
    }
}

/// 揺れのずれ（画素）: 揺らす大きさの図形のうち、今いちばん大きく揺れているもの（GDR-ANIM-028）
fn shake_offset(h: &Hype, grp: &[usize], land_r: &[f64], tr: f64, amp0: f64) -> (f64, f64) {
    if h.shake <= 0.0 || h.shake_time <= 0.0 {
        return (0.0, 0.0);
    }
    let mut best = (0.0, 0.0, 0usize);
    for (i, &g) in grp.iter().enumerate() {
        let e = tr - land_r[i];
        if Hype::upto(g, h.shake_to) && (0.0..h.shake_time).contains(&e) {
            let a = amp0 * (1.0 - e / h.shake_time).powf(h.shake_curve);
            if a > best.0 {
                best = (a, e, i);
            }
        }
    }
    let (a, e, i) = best;
    if a <= 0.0 {
        return (0.0, 0.0);
    }
    let w = 2.0 * PI * h.shake_freq * e;
    (a * (w + 2.0 * PI * rnd(i, 21)).sin(), a * (1.17 * w + 2.0 * PI * rnd(i, 22)).sin())
}

/// RGBA の絵を、真ん中 (cx, cy)・倍率 k・濃さ a で重ねる（いちばん近い画素を取る。札。GDR-ANIM-028）
fn blit_scaled(buf: &mut [f64], (sw, sh): (usize, usize), o: &Overlay, ow: usize, cx: f64, cy: f64, k: f64, a: f64) {
    let oh = o.px.len() / ow;
    let (w, h) = (ow as f64 * k, oh as f64 * k);
    let (x0, y0) = (cx - w / 2.0, cy - h / 2.0);
    let (xa, ya) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
    let (xb, yb) = (((x0 + w).ceil().max(0.0) as usize).min(sw), ((y0 + h).ceil().max(0.0) as usize).min(sh));
    for y in ya..yb {
        let v = ((y as f64 + 0.5 - y0) / k) as usize;
        if v >= oh {
            continue;
        }
        for x in xa..xb {
            let u = ((x as f64 + 0.5 - x0) / k) as usize;
            if u >= ow {
                continue;
            }
            let p = o.px[v * ow + u];
            let al = p[3] as f64 / 255.0 * a;
            if al <= 0.0 {
                continue;
            }
            let i = (y * sw + x) * 3;
            for c in 0..3 {
                buf[i + c] = buf[i + c] * (1.0 - al) + p[c] as f64 * al;
            }
        }
    }
}

/// 四角 r の中を、真ん中から倍率 z で寄せる（双一次。正解前の寄り。GDR-ANIM-028）
fn zoom(buf: &mut [f64], (sw, _): (usize, usize), r: (f64, f64, f64, f64), z: f64) {
    if z <= 1.0 {
        return;
    }
    let (x0, y0, x1, y1) = (r.0 as usize, r.1 as usize, r.2 as usize, r.3 as usize);
    let (w, h) = (x1 - x0, y1 - y0);
    let mut src = vec![0.0; w * h * 3];
    for y in 0..h {
        let o = ((y0 + y) * sw + x0) * 3;
        src[y * w * 3..(y + 1) * w * 3].copy_from_slice(&buf[o..o + w * 3]);
    }
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f64 + 0.5 - cx) / z + cx - 0.5, (y as f64 + 0.5 - cy) / z + cy - 0.5);
            let c = crate::movie::bilinear(&src, w, h, u, v);
            let o = ((y0 + y) * sw + x0 + x) * 3;
            buf[o..o + 3].copy_from_slice(&c);
        }
    }
}

/// 色相（0〜1）の鮮やかな色（虹色の縁）
fn rainbow(hh: f64) -> [f64; 3] {
    let h = hh.rem_euclid(1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as usize {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [r * 255.0, g * 255.0, b * 255.0]
}

/// 1 字ずつの文字の絵（メーター。数字は同じ幅の枠に置き、桁が揺れない。GDR-ANIM-028）
struct MeterChars {
    map: std::collections::HashMap<char, (Overlay, usize)>,
    h: usize,
}

impl MeterChars {
    fn new(chars: impl Iterator<Item = char>, font: f64, rgb: [f64; 3]) -> Result<MeterChars, String> {
        let h = (font * 1.3).ceil() as usize;
        let mut map = std::collections::HashMap::new();
        for c in chars {
            if map.contains_key(&c) {
                continue;
            }
            let w = (font * if c.is_ascii() { 0.62 } else { 1.0 }).ceil().max(1.0) as usize;
            let it = [Item::Text { x: w as f64 / 2.0, y: font, size: font, weight: 700, rgb: rgb.map(|v| v as u8), a: 1.0, text: c.to_string() }];
            let o = if c == ' ' { Overlay { px: vec![[0; 4]; w * h] } } else { quiz::render(&it, w, h)? };
            map.insert(c, (o, w));
        }
        Ok(MeterChars { map, h })
    }

    fn width(&self, s: &str) -> f64 {
        s.chars().filter_map(|c| self.map.get(&c)).map(|g| g.1 as f64).sum()
    }

    fn draw(&self, buf: &mut [f64], dim: (usize, usize), s: &str, x: f64, y: f64, a: f64) {
        let mut x = x;
        for c in s.chars() {
            if let Some((o, w)) = self.map.get(&c) {
                blit(buf, dim, o, *w, x.round(), y.round(), a);
                x += *w as f64;
            }
        }
    }
}

/// メーターの文字: {p} 割合・{n} 着いた数・{N} 全部の数（GDR-ANIM-028）
fn meter_text(fmt: &str, p: usize, n: usize, nn: usize) -> String {
    fmt.replace("{p}", &p.to_string()).replace("{n}", &n.to_string()).replace("{N}", &nn.to_string())
}

/// 動画の材料（評価の大きさ w×h の絵と、置いた順の図形）
pub struct Input<'a> {
    pub shapes: &'a [Shape],
    /// 作風の不透明度
    pub alpha: f64,
    /// 下地の色・元の写真（評価の大きさ）・描いてよい画素
    pub base: [f64; 3],
    pub photo: &'a [f64],
    pub mask: &'a [bool],
    pub w: usize,
    pub h: usize,
    /// 文言（7 つの席。空なら出さない）と、場面ごとに止める長さ（秒）
    pub texts: Option<[String; SEATS]>,
    pub pause: f64,
    /// 雪崩の演出（GDR-ANIM-008）
    pub avalanche: bool,
    /// 横長（1280×720。GDR-ANIM-010）
    pub landscape: bool,
    /// 完成形を答えの文字なしで画面いっぱいの写真にする（クイズの演出。GDR-ANIM-011・016）
    pub full_finale: bool,
    /// 元の解像度の写真（RGB を並べたもの・幅・高さ）。あれば全画面の完成形に使う（GDR-ANIM-013）
    pub hi: Option<(&'a [f64], usize, usize)>,
    /// 逆向きの型（GDR-ANIM-014）
    pub reverse: bool,
    /// 題（上の行と下の行。GDR-ANIM-015）
    pub title: Option<(String, Option<String>)>,
    /// 終わりにはじける（false なら図形はその場で薄れる。時刻は同じ。GDR-ANIM-022）
    pub burst: bool,
    /// 刺激の演出（GDR-ANIM-028）。None なら今の動画のまま
    pub hype: Option<crate::hype::Hype>,
    /// 完成形で止める長さに足す秒（コマの数の倍数。ジングルを鳴り終わるまで見せる。GDR-IO-019）
    pub extra: f64,
    /// 完成形に重ねる文字（GDR-ANIM-030）
    pub finale_text: Option<crate::finale::FinaleText>,
    /// 数字の図形の字形と並び（数字の形で描く。メーターに数字を並べる。GDR-FIT-016）
    pub digit: Option<std::sync::Arc<crate::digit::Digits>>,
    /// 演出の台本の行（`--parts-script`。None は書かなかった = 既定の台本と近道に任せる。GDR-ANIM-040）
    pub script: Option<Vec<crate::scenario::Line>>,
    /// 開始時の下地（画像・動画。GDR-FIT-025）。None は今と同じ地
    pub ground: Option<Ground>,
}

/// はじけないときの区切りの表の名前（時刻は同じ。GDR-ANIM-022）
pub fn without_burst(scenes: Vec<Scene>) -> Vec<Scene> {
    scenes
        .into_iter()
        .map(|mut s| {
            if s.name == "はじける" {
                s.name = "写真へ移る".into();
            } else if s.name == "集まる（描いた絵になって止める）" {
                s.name = "描いた絵へ移る（止める）".into();
            }
            s
        })
        .collect()
}

/// 場面の区切り（名前・始まり・終わり。止めた分を含む実際の時刻）
pub struct Scene {
    pub name: String,
    pub start: f64,
    pub end: f64,
}

/// 時刻の計画: 図形ごとの飛び立ち・飛ぶ時間、箱の出入り、終わりの時刻、止める所
struct Plan {
    members: Vec<Vec<usize>>,
    launch: Vec<f64>,
    dur: Vec<f64>,
    box_in: [f64; G],
    box_out: [f64; G],
    t_gap: f64,
    t_sc: f64,
    end: f64,
    /// 止める所（試作の時刻。昇順）と、それぞれの場面の名前・席
    stops: Vec<(f64, usize)>,
    /// 雪崩で現れる図形か（GDR-ANIM-008）と、雪崩（始めた箱・始まり・終わり・文言を出す席）
    aval: Vec<bool>,
    av: Option<Avalanche>,
}

/// 雪崩: まとめた箱を代表するグループ（最初の段）・段（グループと雪崩の始まり）・最後が着く時刻
struct Avalanche {
    g: usize,
    tiers: Vec<(usize, f64)>,
    land: f64,
}

/// 時刻の計画。diag は雪崩のときの図形ごとの斜めの位置（0 = 左上・1 = 右下）。None なら雪崩なし
fn plan(groups: &[usize], diag: Option<&[f64]>) -> Plan {
    let n = groups.len();
    let members: Vec<Vec<usize>> = (0..G).map(|g| (0..n).filter(|&i| groups[i] == g).collect()).collect();
    let (mut launch, mut dur) = (vec![f64::INFINITY; n], vec![0.0; n]);
    let (mut box_in, mut box_out) = ([f64::NAN; G], [f64::NAN; G]);
    let aval = vec![false; n];
    let mut av = None;
    // 雪崩: 大の箱の後、中・小・極小をまとめた箱で 3 つの雪崩を重ねる（GDR-ANIM-008）。中・小・極小がすべて空なら雪崩なし
    let gs = diag.and_then(|_| [2, 3, 4, 5].into_iter().find(|&g| !members[g].is_empty()));
    let mut t0 = 1.5;
    let mut stops = Vec::new();
    for g in 0..G {
        let m = &members[g];
        if m.is_empty() {
            continue;
        }
        box_in[g] = t0;
        stops.push((t0 + SLIDE, g));
        let st = t0 + SLIDE + WAIT;
        let k = m.len();
        if gs == Some(g) {
            let d = diag.unwrap();
            let mut tiers = Vec::new();
            let mut land: f64 = st;
            for (j, gg) in (g..G).filter(|&gg| !members[gg].is_empty()).enumerate() {
                let ws = st + AV_LEN * AV_NEXT * j as f64;
                tiers.push((gg, ws));
                for &i in &members[gg] {
                    launch[i] = ws + AV_LEN * AV_SPREAD * (1.0 - d[i].clamp(0.0, 1.0)) + AV_JITTER * rnd(i, 9);
                    dur[i] = FLY[gg];
                    land = land.max(launch[i] + dur[i]);
                }
            }
            // 雪崩の終わりは位置によらない定数（コマの数・区切りの表と描く計画をそろえる）
            let &(gl, wl) = tiers.last().unwrap();
            let land = (wl + AV_LEN * AV_SPREAD + AV_JITTER + FLY[gl]).max(land);
            box_out[g] = land + LEAVE;
            t0 = box_out[g];
            av = Some(Avalanche { g, tiers, land });
            break;
        }
        for (q, &i) in m.iter().enumerate() {
            launch[i] = st + SPAN[g] * (q as f64 / k as f64).powf(0.6);
            dur[i] = FLY[g];
        }
        let last = m.iter().map(|&i| launch[i]).fold(st, f64::max);
        box_out[g] = last + FLY[g] + LEAVE;
        t0 = box_out[g];
    }
    let t_gap = t0 + SLIDE + 0.3;
    let t_sc = t_gap + GAP;
    let end = t_sc + SCATTER + HOLD;
    stops.push((t_gap, SEAT_GAP));
    stops.push((t_sc + SCATTER, SEAT_GAP + 1));
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    Plan { members, launch, dur, box_in, box_out, t_gap, t_sc, end, stops, aval, av }
}

/// 実際の時刻 → 試作の時刻（止めている間は止めた所）
fn warp(t: f64, stops: &[(f64, usize)], pause: f64) -> f64 {
    let mut acc = 0.0;
    for &(p, _) in stops {
        if t < p + acc {
            break;
        }
        if t < p + acc + pause {
            return p;
        }
        acc += pause;
    }
    t - acc
}

/// 試作の時刻 → 実際の時刻（その時刻より前の止めた分を足す）
fn real(t: f64, stops: &[(f64, usize)], pause: f64) -> f64 {
    t + stops.iter().filter(|&&(p, _)| p <= t).count() as f64 * pause
}

/// コマの数（雪崩のときも、時刻はグループだけで決まる）
pub fn frames(groups: &[usize], pause: f64, avalanche: bool) -> usize {
    let z = vec![0.0; groups.len()];
    let p = plan(groups, avalanche.then_some(&z[..]));
    ((p.end + pause * p.stops.len() as f64) * FPS).ceil() as usize
}

/// 逆向きの型（GDR-ANIM-014）: 今の型の時刻を後ろから辿る。A は始まり（今の型の時刻）、τ = A − t。止めるのは描いた絵になった所だけ
struct Rev {
    a: f64,
    end: f64,
    stops: Vec<(f64, usize)>,
}

fn rev(p: &Plan) -> Rev {
    let a = p.t_sc + SCATTER + R_PHOTO;
    Rev { a, end: a - R_END, stops: vec![(a - p.t_sc, 0)] }
}

/// 逆向きの型のコマの数
pub fn frames_rev(groups: &[usize], pause: f64, avalanche: bool) -> usize {
    let z = vec![0.0; groups.len()];
    let p = plan(groups, avalanche.then_some(&z[..]));
    let v = rev(&p);
    ((v.end + pause * v.stops.len() as f64 + R_HOLD) * FPS).ceil() as usize
}

/// 逆向きの型の区切りの時刻の表
pub fn scenes_rev(groups: &[usize], pause: f64, avalanche: bool) -> Vec<Scene> {
    let z = vec![0.0; groups.len()];
    let p = plan(groups, avalanche.then_some(&z[..]));
    let v = rev(&p);
    let a = v.a;
    let r = |t: f64| real(a - t, &v.stops, pause);
    let names = ["特大", "大", "中", "小", "極小", "超極小"];
    let mut out = vec![
        Scene { name: "完成形（写真）".into(), start: 0.0, end: r(p.t_sc + SCATTER) },
        Scene { name: "集まる（描いた絵になって止める）".into(), start: r(p.t_sc + SCATTER), end: r(p.t_sc) },
    ];
    for g in (0..G).rev() {
        if p.members[g].is_empty() || p.box_in[g].is_nan() {
            continue;
        }
        if let Some(av) = p.av.as_ref().filter(|av| av.g == g) {
            let n_all: usize = av.tiers.iter().map(|&(gg, _)| p.members[gg].len()).sum();
            out.push(Scene { name: format!("まとめた箱に戻る（{}・{} 個）: 入る〜抜ける", av.tiers.iter().rev().map(|&(gg, _)| names[gg]).collect::<Vec<_>>().join("・"), n_all), start: r(p.box_out[g] + SLIDE), end: r(p.box_in[g]) });
            for (k, &(gg, ws)) in av.tiers.iter().rev().enumerate() {
                let last = p.members[gg].iter().map(|&i| p.launch[i] + p.dur[i]).fold(ws, f64::max);
                out.push(Scene { name: format!("雪崩で戻る {}（{}・{} 個）: 最初が離れる〜最後が箱に着く", k + 1, names[gg], p.members[gg].len()), start: r(last), end: r(ws) });
            }
            continue;
        }
        out.push(Scene { name: format!("箱 {} に戻る（{}・{} 個）: 入る〜抜ける", g + 1, names[g], p.members[g].len()), start: r(p.box_out[g] + SLIDE), end: r(p.box_in[g]) });
    }
    let first = (0..G).find(|&g| !p.box_in[g].is_nan()).map_or(v.end, |g| p.box_in[g]);
    out.push(Scene { name: "キャンバス".into(), start: r(first), end: real(v.end, &v.stops, pause) + R_HOLD });
    out
}

/// 合図の種類（GDR-ANIM-029）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CueKind {
    Land,
    Big,
    Box,
    Charge,
    Reveal,
    Finale,
}

impl CueKind {
    pub fn name(self) -> &'static str {
        match self {
            CueKind::Land => "land",
            CueKind::Big => "big",
            CueKind::Box => "box",
            CueKind::Charge => "charge",
            CueKind::Reveal => "reveal",
            CueKind::Finale => "finale",
        }
    }
}

/// 合図 1 つ（実際の時刻・種類・強さ）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub t: f64,
    pub kind: CueKind,
    pub strength: f64,
    /// land・big の行でいちばん大きい図形の番号（置いた順。同じ面積なら先の物。表には書かない。GDR-IO-020）
    pub shape: Option<usize>,
}

/// 合図の決め方（`--parts-cues-*`）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CueCfg {
    /// 着地を 1 行にまとめる幅（雪崩の前の箱・雪崩の中。秒）
    pub merge: f64,
    pub merge_av: f64,
    /// land の強さが 1 になる個数
    pub full: f64,
    /// big にする大きさ（この番号まで。0 で big なし）
    pub big_to: usize,
}

/// 合図の表のオプション（GDR-ANIM-029。`--parts-cues ファイル`・`--no-parts-cues` は表の外）
pub const CUE_PREFIX: &str = "--parts-cues-";
pub const CUE_SPECS: &[crate::opts::Spec] = &[
    crate::opts::Spec { name: "merge", ty: crate::opts::Ty::Num(0.0, 1.0, 0.08), help: "雪崩の前の箱で、着地を 1 行にまとめる幅（秒）" },
    crate::opts::Spec { name: "merge-av", ty: crate::opts::Ty::Num(0.0, 1.0, 0.1), help: "雪崩の中で、着地を 1 行にまとめる幅（秒）" },
    crate::opts::Spec { name: "full", ty: crate::opts::Ty::Num(1.0, 1000.0, 20.0), help: "land の強さが 1 になる個数" },
    crate::opts::Spec { name: "big-to", ty: crate::opts::Ty::Num(0.0, 6.0, 2.0), help: "big にする大きさ（1 特大 … 6 超極小。この番号まで。0 で big なし）" },
    crate::opts::Spec { name: "digits", ty: crate::opts::Ty::Num(1.0, 6.0, 2.0), help: "時刻と強さの小数の桁" },
];

impl CueCfg {
    pub fn from(s: &crate::opts::Set) -> CueCfg {
        CueCfg { merge: s.num("merge"), merge_av: s.num("merge-av"), full: s.num("full"), big_to: s.num("big-to").round() as usize }
    }
}

/// 合図の表の文字（見出しの行と、1 行に 1 つ）
pub fn cue_table(q: &[Cue], digits: usize) -> String {
    cue_text(&q.iter().map(|c| (c.t, c.kind.name(), c.strength)).collect::<Vec<_>>(), digits)
}

/// 合図の表の書式（時刻・種類・強さ。部品箱と野火の燃える音で共有。GDR-IO-023）
pub fn cue_text(rows: &[(f64, &str, f64)], digits: usize) -> String {
    let mut out = String::from("時刻（秒）\t種類\t強さ\n");
    for (t, k, s) in rows {
        out += &format!("{t:.digits$}\t{k}\t{s:.digits$}\n");
    }
    out
}

/// 合図の表（GDR-ANIM-029）。時刻は、その出来事が初めて映るコマの時刻（コマの番号 ÷ 30）。
/// 図形の位置で雪崩の着地が決まるので、図形を受け取る。逆向きの型には使わない
pub fn cues(shapes: &[Shape], w: usize, h: usize, pause: f64, avalanche: bool, full_finale: bool, c: &CueCfg) -> Vec<Cue> {
    let grp = groups(shapes, w, h);
    let areas: Vec<f64> = shapes.iter().map(|s| area(&polygon(&s.e))).collect();
    let (wf, hf) = (w as f64, h as f64);
    let diag: Vec<f64> = shapes.iter().map(|s| { let (x, y) = s.e.center(); ((x / wf + y / hf) / 2.0).clamp(0.0, 1.0) }).collect();
    let p = plan(&grp, avalanche.then_some(&diag[..]));
    let total = frames(&grp, pause, avalanche);
    // コマごとの描く時刻（増える一方）。出来事の時刻 x が初めて映るコマ: 描く時刻が x 以上（strict なら x より大きい）
    let tw: Vec<f64> = (0..total).map(|f| warp(f as f64 / FPS, &p.stops, pause)).collect();
    let first = |x: f64, strict: bool| -> Option<f64> {
        let k = tw.partition_point(|&t| if strict { t <= x } else { t < x });
        (k < total).then(|| k as f64 / FPS)
    };
    let mut out = Vec::new();
    // 着地: land と big を別に、幅の中の着地を 1 行にまとめる
    let in_av = |g: usize| p.av.as_ref().is_some_and(|av| av.tiers.iter().any(|&(gg, _)| gg == g));
    for big in [false, true] {
        let mut ls: Vec<(f64, bool, usize)> = (0..grp.len())
            .filter(|&i| Hype::upto(grp[i], c.big_to) == big)
            .filter_map(|i| first(p.launch[i] + p.dur[i], false).map(|t| (t, in_av(grp[i]), i)))
            .collect();
        ls.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        let mut k = 0;
        while k < ls.len() {
            let (t0, av, _) = ls[k];
            let wd = if av { c.merge_av } else { c.merge };
            let mut j = k + 1;
            while j < ls.len() && (ls[j].0 - t0 < wd - 1e-9 || ls[j].0 == t0) {
                j += 1;
            }
            let n = (j - k) as f64;
            // その行でいちばん大きい図形（同じ面積なら置いた順で先の物）
            let rep = ls[k..j].iter().map(|x| x.2).max_by(|&a, &b| areas[a].total_cmp(&areas[b]).then(b.cmp(&a)));
            out.push(Cue { t: t0, kind: if big { CueKind::Big } else { CueKind::Land }, strength: if big { 1.0 } else { (n / c.full).min(1.0) }, shape: rep });
            k = j;
        }
    }
    for g in 0..G {
        if !p.box_in[g].is_nan() && let Some(t) = first(p.box_in[g], false) {
            out.push(Cue { t, kind: CueKind::Box, strength: 1.0, shape: None });
        }
    }
    let t_full = p.t_sc + SCATTER;
    for (x, strict, kind) in [(p.t_gap, false, CueKind::Charge), (p.t_sc, false, CueKind::Reveal), (t_full, full_finale, CueKind::Finale)] {
        if let Some(t) = first(x, strict) {
            out.push(Cue { t, kind, strength: 1.0, shape: None });
        }
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t).then((a.kind as u8).cmp(&(b.kind as u8))));
    out
}

/// 区切りの時刻の表（実際の時刻）
pub fn scenes(groups: &[usize], pause: f64, avalanche: bool) -> Vec<Scene> {
    let z = vec![0.0; groups.len()];
    let p = plan(groups, avalanche.then_some(&z[..]));
    let r = |t: f64| real(t, &p.stops, pause);
    // 止める所から始まる場面は、止める前の時刻から（止めている間はその場面）
    let rs = |t: f64| real(t, &p.stops, pause) - if p.stops.iter().any(|&(q, _)| q == t) { pause } else { 0.0 };
    let names = ["特大", "大", "中", "小", "極小", "超極小"];
    let mut out = Vec::new();
    for g in 0..G {
        if p.members[g].is_empty() || p.box_in[g].is_nan() {
            continue;
        }
        let first = p.members[g].iter().map(|&i| p.launch[i]).fold(f64::MAX, f64::min);
        if let Some(av) = p.av.as_ref().filter(|av| av.g == g) {
            let n_all: usize = av.tiers.iter().map(|&(gg, _)| p.members[gg].len()).sum();
            out.push(Scene { name: format!("まとめた箱（{}・{} 個）: 入る〜抜ける", av.tiers.iter().map(|&(gg, _)| names[gg]).collect::<Vec<_>>().join("・"), n_all), start: r(p.box_in[g]), end: r(p.box_out[g] + SLIDE) });
            for (j, &(gg, ws)) in av.tiers.iter().enumerate() {
                let last = p.members[gg].iter().map(|&i| p.launch[i] + p.dur[i]).fold(ws, f64::max);
                let next = av.tiers.get(j + 1).map_or(last, |t| t.1);
                out.push(Scene { name: format!("雪崩 {}（{}・{} 個。席 {}）: 始まり〜最後が着く {:.1}", j + 1, names[gg], p.members[gg].len(), seat(gg) + 1, r(last)), start: r(ws), end: r(next.max(ws)) });
            }
            let _ = av.land;
            continue;
        }
        let land = p.members[g].iter().map(|&i| p.launch[i] + p.dur[i]).fold(0.0, f64::max);
        out.push(Scene { name: format!("箱 {}（{}・{} 個）: 入る〜抜ける（運び始め {:.1}・最後が着く {:.1}）", g + 1, names[g], p.members[g].len(), r(first), r(land)), start: r(p.box_in[g]), end: r(p.box_out[g] + SLIDE) });
    }
    out.push(Scene { name: "しめの間".into(), start: rs(p.t_gap), end: r(p.t_sc) });
    out.push(Scene { name: "はじける".into(), start: r(p.t_sc), end: rs(p.t_sc + SCATTER) });
    out.push(Scene { name: "完成形（写真）".into(), start: rs(p.t_sc + SCATTER), end: r(p.end) });
    out
}

/// 文言の絵（ラベルの帯・大きな文字）。描く指示の列を Swift の層で絵にする（GDR-IO-014）
fn label_items(text: &str, dark: bool, w: usize) -> Vec<Item> {
    let units: f64 = text.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum::<f64>().max(1.0);
    let fs = 30.0f64.min(w as f64 * 0.85 / units);
    let rgb = if dark { [0x20, 0x20, 0x24] } else { [0xf4, 0xf4, 0xf4] };
    vec![Item::Text { x: (w / 2) as f64, y: LH as f64 / 2.0 + fs * 0.35, size: fs, weight: 600, rgb, a: 1.0, text: text.to_string() }]
}

fn big_items(text: &str, w: usize) -> Vec<Item> {
    let units: f64 = text.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum::<f64>().max(1.0);
    let fs = 64.0f64.min(w as f64 * 0.85 / units);
    vec![
        Item::Rect { x: 0.0, y: 0.0, w: w as f64, h: BH as f64, rgb: [0, 0, 0], a: 0.55 },
        Item::Text { x: (w / 2) as f64, y: BH as f64 / 2.0 + fs * 0.35, size: fs, weight: 600, rgb: [255, 255, 255], a: 1.0, text: text.to_string() },
    ]
}

/// 題の文字の絵（白の太字・影付き。幅 w × 高さ h の真ん中）
fn title_items(text: &str, w: usize, h: usize) -> Vec<Item> {
    let units: f64 = text.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum::<f64>().max(1.0);
    let fs = TITLE_FS.min(h as f64 * 0.6).min(w as f64 * 0.9 / units);
    let (x, y) = (w as f64 / 2.0, h as f64 / 2.0 + fs * 0.35);
    vec![
        Item::Text { x: x + 2.0, y: y + 2.0, size: fs, weight: 700, rgb: [0, 0, 0], a: 0.5, text: text.to_string() },
        Item::Text { x, y, size: fs, weight: 700, rgb: [255, 255, 255], a: 1.0, text: text.to_string() },
    ]
}

/// 題の置き場所（左・上・幅・高さ）と文言: 横長は絵の上下の余白（狭い行は出さない）、縦長は絵の上の帯に 1 行（GDR-ANIM-015）
fn title_places(l: &Layout, landscape: bool, t: &(String, Option<String>)) -> Vec<(usize, usize, usize, usize, String)> {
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

/// 図形をグループに分ける（面積は評価の絵の面積に対する %）
/// 置いた図形が FINE_FROM を超える数のときは、極小のうち面積 FINE_TH 未満を超極小（6 つ目）に分ける（GDR-ANIM-012）
fn fine_group(pct: f64, fine: bool) -> usize {
    let g = group(pct);
    if fine && g == 4 && pct < FINE_TH { 5 } else { g }
}

pub fn groups(shapes: &[Shape], w: usize, h: usize) -> Vec<usize> {
    let fine = shapes.len() > FINE_FROM;
    shapes
        .iter()
        .map(|s| {
            fine_group(area(&polygon(&s.e)) / (w * h) as f64 * 100.0, fine)
        })
        .collect()
}

/// 画面の配置（GDR-ANIM-010）: 画面の大きさ・絵の倍率と場所・ラベルの帯の上・箱・文字の絵を置く左と幅
#[derive(Clone, Copy, Debug)]
struct Layout {
    dim: (usize, usize),
    sc: f64,
    pw: f64,
    ph: f64,
    ox: f64,
    oy: f64,
    ly: f64,
    bx0: f64,
    by0: f64,
    bx1: f64,
    by1: f64,
    tx: f64,
    tw: usize,
    /// 完成度のメーターの帯（左・上・右・下）と、絵に重ねるか（GDR-ANIM-028）
    meter: Option<(f64, f64, f64, f64)>,
    meter_over: bool,
}

/// 横長の絵の枠の最大の幅
const LAND_PIC_W: f64 = 800.0;

/// 縦長（720×1280）: 絵は上の枠（672×850）、その下にラベルの帯と箱。横長（1280×720）: 絵は左の枠（最大 800×672）、絵の右の残りにラベルの帯と箱
#[cfg(test)]
fn layout(iw: usize, ih: usize, landscape: bool, title: bool) -> Layout {
    layout_m(iw, ih, landscape, title, None)
}

/// 配置。meter はメーターの場所と帯の高さ（top・bottom は帯を取って箱を縮める。overlay は絵の下の端に重ねる。GDR-ANIM-028）
/// 開始時の下地（GDR-FIT-025）: 画面の大きさの RGB（絵の無い所は、描く場所の中は下地の色・外は今の地の色）と、背景の消え方
#[derive(Clone, Debug)]
pub struct Ground {
    pub px: Vec<f64>,
    /// 下地を残す形（描く場所の中は下地のまま。消えるのは余白だけで、fade は --ground-margin-fade。0 なら余白も残す）
    pub keep: bool,
    /// 背景が消え始める時刻と長さ（秒。動画の時刻）・3 次のなめらかか
    pub start: f64,
    pub fade: f64,
    pub ease: bool,
    /// UI の重ねを現す長さ（秒。ストリーム UI・撃ち込む UI）
    pub ui_in: f64,
}

impl Ground {
    /// 背景が消える長さ（背景を消す形は写真へ移り始める時刻 end までに縮める。残す形は余白の長さのまま）
    pub fn len(&self, end: f64) -> f64 {
        if self.keep { self.fade } else { self.fade_until(end) }
    }

    /// 動画の時刻 v での背景の濃さ（1 = 下地のまま）。残す形で余白の長さが 0 なら、いつも 1
    pub fn k(&self, v: f64, len: f64) -> f64 {
        if self.keep && self.fade <= 0.0 { 1.0 } else { crate::ground::weight(v, self.start, len, self.ease) }
    }

    /// 残す形: 描く場所の中（四角 clip。画素の真ん中で見る）を下地の絵にする
    pub fn paste_inside(&self, buf: &mut [f64], sw: usize, clip: (f64, f64, f64, f64)) {
        for (i, q) in buf.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let (x, y) = ((i % sw) as f64 + 0.5, (i / sw) as f64 + 0.5);
            if x >= clip.0 && x < clip.2 && y >= clip.1 && y < clip.3 {
                q.copy_from_slice(&self.px[i * 3..i * 3 + 3]);
            }
        }
    }

    /// 写真へ移り始める時刻 end までに消えるように縮めた長さ（縮めたら知らせる）
    pub fn fade_until(&self, end: f64) -> f64 {
        let (l, note) = crate::ground::fit_fade(self.start, self.fade, end);
        if let Some(n) = note {
            eprintln!("{n}");
        }
        l
    }

    /// 2 枚の絵 a（下地の上）と b（今の地の上）を、背景の濃さ k で混ぜて out に書く
    pub fn mix(out: &mut [f64], a: &[f64], b: &[f64], k: f64) {
        for ((o, x), y) in out.iter_mut().zip(a).zip(b) {
            *o = x * k + y * (1.0 - k);
        }
    }

    /// UI の重ねの濃さ（始めの ui_in 秒で 0 から 1。3 次のなめらか）
    pub fn ui(&self, v: f64) -> f64 {
        1.0 - crate::ground::weight(v, 0.0, self.ui_in, true)
    }
}

/// 部品箱の動画の UI（GDR-FIT-025 の画面の求め方に使う）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ui {
    Box,
    Stream,
    Shot,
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

fn layout_m(iw: usize, ih: usize, landscape: bool, title: bool, meter: Option<(MeterPos, f64)>) -> Layout {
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

fn layout_base(iw: usize, ih: usize, landscape: bool, title: bool) -> Layout {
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
fn full_rect(w: f64, h: f64, sw: f64, sh: f64) -> (f64, f64, f64, f64) {
    let s = (sw / w).max(sh / h).min((sw / w).min(sh / h) / (1.0 - CROP_MAX));
    let (fw, fh) = (w * s, h * s);
    ((sw - fw) / 2.0, (sh - fh) / 2.0, fw, fh)
}


/// 画面を覆う大きさの写真をぼかして 0.6 倍に暗くした絵（movie のぼかしと同じ作り）
fn blurred_bg(photo: &[f64], w: usize, h: usize, sw: usize, sh: usize) -> Vec<f64> {
    let (mw, mh) = (sw.div_ceil(8), sh.div_ceil(8));
    let s = (sw as f64 / w as f64).max(sh as f64 / h as f64);
    let mut small = vec![0.0; mw * mh * 3];
    for y in 0..mh {
        for x in 0..mw {
            let (u, v) = (((x * 8 + 4) as f64 - sw as f64 / 2.0) / s + w as f64 / 2.0 - 0.5, ((y * 8 + 4) as f64 - sh as f64 / 2.0) / s + h as f64 / 2.0 - 0.5);
            small[(y * mw + x) * 3..(y * mw + x) * 3 + 3].copy_from_slice(&crate::movie::bilinear(photo, w, h, u, v));
        }
    }
    let rad = ((0.04 * sw.min(sh) as f64) / 8.0).round().max(1.0) as i64;
    for _ in 0..3 {
        small = crate::movie::box_blur(&small, mw, mh, rad);
    }
    let mut out = vec![0.0; sw * sh * 3];
    for y in 0..sh {
        for x in 0..sw {
            let c = crate::movie::bilinear(&small, mw, mh, (x as f64 + 0.5) / 8.0 - 0.5, (y as f64 + 0.5) / 8.0 - 0.5);
            for k in 0..3 {
                out[(y * sw + x) * 3 + k] = c[k] * 0.6;
            }
        }
    }
    out
}

/// 印の範囲を列の添字（円周率は「3」が 0・小数の k 桁目が k。ほかは k 桁目が k − 1）の [始め, 終わり) にする
fn mark_index(mark: &[(usize, usize)], lead: bool) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = mark.iter().map(|&(a, b)| if lead { (a, b + 1) } else { (a.saturating_sub(1), b) }).collect();
    v.sort();
    v
}

/// 台本の効果を解いた 1 つ（GDR-ANIM-040）: 列の添字の [a, e) と効果（auto は UI が自分の近道のオプションの値に読み替える）
#[derive(Clone, Debug)]
pub struct Mark {
    pub a: usize,
    pub e: usize,
    pub fx: crate::scenario::Fx,
    /// 印のオプション（近道）の 2 つ目からの範囲（箱 UI の meter の型は、近道の範囲を全部遅らせる。今と同じ）
    pub short: bool,
}

/// UI の近道の印（None = auto・空 = off・小数の桁の番号の範囲）と台本から、効果の区間を行の順に並べる（GDR-ANIM-040）。
/// 近道の範囲は列の番号の行にし、1 つ目は色と時間の効果（auto）、2 つ目からは色だけ（今と同じ）。近道の行を先に置き、台本の行を後につなぐ。
/// 台本を書かず近道が auto なら、src の既定の台本（円周率ならファインマン・ポイント）を読む。台本は src が何かを知らず、列の要素のラベルだけを見る
pub fn marks(inp: &Input, short: Option<&[(usize, usize)]>) -> Result<(Vec<Mark>, Vec<String>), String> {
    use crate::scenario::{Fx, Line, V, Where};
    let dg = inp.digit.as_deref();
    let lead = dg.is_some_and(|d| d.meter().lead);
    let mut lines: Vec<Line> = Vec::new();
    let mut n_short = 0;
    if let Some(v) = short {
        for (k, (a, e)) in mark_index(v, lead).into_iter().enumerate() {
            let all = Fx { color: Some(V::Auto), slow: Some(V::Auto), hold: Some(V::Auto), ease: Some(V::Auto), scroll: Some(V::Auto) };
            let fx = if k == 0 { all } else { Fx { color: Some(V::Auto), ..Fx::default() } };
            lines.push(Line { origin: "印のオプション".into(), at: Where::N(a + 1, Some(e)), fx, user: false });
            n_short += 1;
        }
    }
    match &inp.script {
        Some(l) => lines.extend(l.iter().cloned()),
        None if short.is_none() => {
            if let Some(name) = dg.and_then(|d| d.default_script()) {
                lines.extend(crate::scenario::load(name)?);
            }
        }
        None => {}
    }
    if lines.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let n = inp.shapes.len();
    // 列の要素のラベル（置いた順の図形。字でない図形は区切り）。並びのない列（自由）にはない
    let labels: Option<Vec<Option<String>>> = dg.filter(|d| !d.order.is_free()).map(|d| {
        inp.shapes
            .iter()
            .map(|s| match s.e {
                Geom::Glyph { d: k, .. } => d.label(k),
                _ => None,
            })
            .collect()
    });
    let mut notes = Vec::new();
    let hits = crate::scenario::resolve(&lines, labels.as_deref(), n, &mut notes)?;
    let mut out = Vec::new();
    for h in hits {
        for (a, e) in h.ranges {
            out.push(Mark { a, e, fx: lines[h.line].fx.clone(), short: h.line > 0 && h.line < n_short });
        }
    }
    Ok((out, notes))
}

/// 台本の値（auto はこの UI の近道のオプションの値・省いたキーは None）
pub(crate) fn val(x: Option<crate::scenario::V<f64>>, d: f64) -> Option<f64> {
    x.map(|v| match v {
        crate::scenario::V::Auto => d,
        crate::scenario::V::Val(x) => x,
    })
}

/// 箱 UI の印の区間（GDR-ANIM-040）: 列の添字の [a, e)・1 桁の間・止める長さ・流し去る 1 桁の間
#[derive(Clone, Copy, Debug, PartialEq)]
struct BoxZone {
    a: usize,
    e: usize,
    step: f64,
    hold: f64,
    scroll: f64,
}

/// 時間の効果のある区間（auto はメーターの印のオプションの値・省いたキーは 0）。all なら近道の範囲（色だけ）も遅らせる（meter の型）
fn box_zones(marks: &[Mark], h: &Hype, all: bool) -> Vec<BoxZone> {
    marks
        .iter()
        .filter(|m| m.fx.slow.is_some() || all && m.short)
        .map(|m| {
            let step = if m.short { h.meter_mark_step } else { val(m.fx.slow, h.meter_mark_step).unwrap_or(0.0) };
            let (hold, scroll) = if m.short { (h.meter_mark_hold, h.meter_mark_scroll) } else { (val(m.fx.hold, h.meter_mark_hold).unwrap_or(0.0), val(m.fx.scroll, h.meter_mark_scroll).unwrap_or(0.0)) };
            BoxZone { a: m.a, e: m.e, step, hold, scroll }
        })
        .collect()
}

/// 印の桁のスロー（GDR-FIT-016 の追記）: 実際の時刻 u と動画の時刻 v の対応。区間 (u0, u1, v0, v1) の外は一定の差でずれる
#[derive(Clone, Debug, Default)]
pub struct Stretch {
    segs: Vec<(f64, f64, f64, f64)>,
}

impl Stretch {
    /// 延びた長さ（秒）
    pub fn extra(&self) -> f64 {
        self.segs.iter().map(|s| (s.3 - s.2) - (s.1 - s.0)).sum()
    }

    /// 実際の時刻 → 動画の時刻
    pub fn to_video(&self, u: f64) -> f64 {
        let mut add = 0.0;
        for &(u0, u1, v0, v1) in &self.segs {
            if u < u0 {
                break;
            }
            if u < u1 {
                return v0 + (u - u0) / (u1 - u0) * (v1 - v0);
            }
            add = v1 - u1;
        }
        u + add
    }

    /// 動画の時刻 → 実際の時刻（止める区間は同じ時刻のまま）
    pub fn to_real(&self, v: f64) -> f64 {
        let mut add = 0.0;
        for &(u0, u1, v0, v1) in &self.segs {
            if v < v0 {
                break;
            }
            if v < v1 {
                return if u1 > u0 { u0 + (v - v0) / (v1 - v0) * (u1 - u0) } else { u0 };
            }
            add = u1 - v1;
        }
        v + add
    }
}

/// 印の桁の間だけ動画全体をスローにする対応（メーターに数字を並べ、印があり、video のとき。ほかは None）。
/// 着いた数が印の始めに来てから、印の終わりが左の端で切れるまで（見える桁の数から数える）: 印の桁は 1 桁ごとに step 秒・出そろったら hold 秒止める・その後は 1 桁ごとに scroll 秒
pub fn stretch(inp: &Input) -> Result<Option<Stretch>, String> {
    let Some(h) = inp.hype.as_ref().filter(|h| h.meter && h.meter_mark_video && h.meter_digits != Some(false) && !inp.reverse) else { return Ok(None) };
    // 文字の格子はメーターに字を並べない（GDR-FIT-019）
    if inp.digit.as_ref().filter(|d| !d.glyphs.cell).is_none() {
        return Ok(None);
    }
    // 台本の時間の効果の区間（GDR-ANIM-040）。重なる区間は後の行が勝つ
    let mut zs: Vec<BoxZone> = Vec::new();
    for z in box_zones(&marks(inp, h.meter_mark.as_deref())?.0, h, false) {
        zs.retain(|q| q.e <= z.a || z.e <= q.a);
        zs.push(z);
    }
    if zs.is_empty() {
        return Ok(None);
    }
    zs.sort_by_key(|z| z.a);
    let grp = groups(inp.shapes, inp.w, inp.h);
    let (w, hh) = (inp.w as f64, inp.h as f64);
    let diag: Vec<f64> = inp.shapes.iter().map(|s| { let (x, y) = s.e.center(); ((x / w + y / hh) / 2.0).clamp(0.0, 1.0) }).collect();
    let p = plan(&grp, inp.avalanche.then_some(&diag[..]));
    let mut land: Vec<f64> = (0..inp.shapes.len()).map(|i| real(p.launch[i] + p.dur[i], &p.stops, inp.pause)).collect();
    land.sort_by(f64::total_cmp);
    // 見える桁の数: メーターの幅 ÷ 数字 1 つの幅（MeterChars::new と同じ幅）
    let lay = layout_m(inp.w, inp.h, inp.landscape, inp.title.is_some(), Some((h.meter_pos, h.meter_h)));
    let Some((mx0, _, mx1, _)) = lay.meter else { return Ok(None) };
    let pad = if lay.meter_over { 8.0 } else { 0.0 };
    let vis = ((mx1 - mx0 - 2.0 * pad) / (h.meter_font * 0.62).ceil().max(1.0)).floor() as usize;
    // 着いた数が c になる時刻は land[c − 1]。区間ごとに、前の区間の延びを引き継いで足す
    let mut segs = Vec::new();
    let (mut any, mut add, mut done) = (false, 0.0, 0usize);
    for z in zs {
        let (a, e) = (z.a, z.e);
        let last = (e + vis).min(land.len());
        if a == 0 || a >= last || a < done {
            continue;
        }
        any = true;
        let mut v = land[a - 1] + add;
        for c in (a + 1)..=last {
            let (u0, u1) = (land[c - 2], land[c - 1]);
            let d = if c <= e { z.step } else { z.scroll };
            if d > 0.0 || u1 > u0 {
                segs.push((u0, u1, v, v + d.max(u1 - u0)));
                v += d.max(u1 - u0);
            }
            if c == e && z.hold > 0.0 {
                segs.push((u1, u1, v, v + z.hold));
                v += z.hold;
            }
        }
        add = v - land[last - 1];
        done = last;
    }
    Ok(any.then_some(Stretch { segs }))
}

/// 部品箱の動画のコマを .mov に書く。区切りの時刻の表を返す
pub fn write<S: Sink>(inp: &Input, open: impl Open<S>) -> Result<(S::Out, Vec<Scene>), String> {
    let n = inp.shapes.len();
    let grp = groups(inp.shapes, inp.w, inp.h);
    let (w, h) = (inp.w as f64, inp.h as f64);
    // 雪崩の斜めの位置（図形の中心。0 = 左上・1 = 右下）
    let diag: Vec<f64> = inp.shapes.iter().map(|s| { let (x, y) = s.e.center(); ((x / w + y / h) / 2.0).clamp(0.0, 1.0) }).collect();
    let p = plan(&grp, inp.avalanche.then_some(&diag[..]));
    let pause = inp.pause;
    // 印の桁のスロー（GDR-FIT-016 の追記）: 延びた分だけコマを足す
    let slow_mo = stretch(inp)?;
    let total = if inp.reverse { frames_rev(&grp, pause, inp.avalanche) } else { frames(&grp, pause, inp.avalanche) } + (inp.extra * FPS).round() as usize + slow_mo.as_ref().map_or(0, |s| (s.extra() * FPS).round() as usize);
    let rv = rev(&p);
    let lay = layout_m(inp.w, inp.h, inp.landscape, inp.title.is_some(), inp.hype.as_ref().filter(|h| h.meter).map(|h| (h.meter_pos, h.meter_h)));
    let Layout { dim, sc, pw, ph, ox, oy, ly, bx0, by0, bx1, by1, tx, tw: txw, meter: meter_box, meter_over } = lay;
    let (sw, sh) = dim;
    let clip = (ox, oy, ox + pw, oy + ph);
    let (tw, th) = (bx1 - bx0 - 16.0, by1 - by0 - 16.0);

    // 図形ごとの色・中心・相対の頂点・半径（評価の座標）
    // 数字は字形の輪郭（いくつもの折れ線・凸でない）を中心からの相対で持つ（GDR-FIT-016）
    let geo: Vec<((f64, f64), Outline, f64)> = inp
        .shapes
        .iter()
        .map(|s| {
            let (c, cs, convex) = match (&s.e, &inp.digit) {
                (Geom::Glyph { e, d }, Some(dg)) => {
                    let (si, co) = e.a.sin_cos();
                    let cs: Vec<Vec<(f64, f64)>> = dg.glyphs.g[*d as usize].contours.iter().map(|c| c.iter().map(|q| (e.ry * (q.0 * co - q.1 * si), e.ry * (q.0 * si + q.1 * co))).collect()).collect();
                    ((e.x, e.y), cs, false)
                }
                _ => {
                    let pts = polygon(&s.e);
                    let k = pts.len() as f64;
                    let c = (pts.iter().map(|q| q.0).sum::<f64>() / k, pts.iter().map(|q| q.1).sum::<f64>() / k);
                    (c, vec![pts.iter().map(|q| (q.0 - c.0, q.1 - c.1)).collect()], true)
                }
            };
            let r = cs.iter().flatten().map(|q| (q.0 * q.0 + q.1 * q.1).sqrt()).fold(0.0, f64::max).max(1e-6);
            (c, Outline { convex, cs }, r)
        })
        .collect();
    let col = |i: usize| inp.shapes[i].color;
    // 箱の色: 中の部品の色との差の小さいほう 1 割と最小がいちばん大きい候補。隣の箱と同じ色は避ける
    let mut boxc = [0usize; G];
    let mut prev: Option<usize> = None;
    // 箱に入る部品（まとめた箱は 3 段ぶん。GDR-ANIM-008）
    let in_box = |g: usize| -> Vec<usize> {
        match &p.av {
            Some(av) if av.g == g => av.tiers.iter().flat_map(|&(gg, _)| p.members[gg].clone()).collect(),
            _ if p.box_in[g].is_nan() => Vec::new(),
            _ => p.members[g].clone(),
        }
    };
    for g in 0..G {
        if in_box(g).is_empty() {
            continue;
        }
        let mut best = (f64::MIN, 0);
        for (b, &(_, bc)) in BOXES.iter().enumerate() {
            if prev == Some(b) {
                continue;
            }
            let mut ds: Vec<f64> = in_box(g).iter().map(|&i| cdist(col(i), bc)).collect();
            ds.sort_by(|a, b| a.total_cmp(b));
            let score = ds[ds.len() / 10] + 0.3 * ds[0];
            if score > best.0 {
                best = (score, b);
            }
        }
        boxc[g] = best.1;
        prev = Some(best.1);
    }
    // 箱ごとの升目（色の順）と、箱での縮み（グループで大きさの比をなるべく保つ）
    let mut cell = vec![(0.0, 0.0); n];
    let mut fitk = vec![0.0; n];
    // まとめた箱は、箱の内側の高さを段の数で等分する（GDR-ANIM-008）
    let section = |g: usize| -> (f64, f64) {
        match &p.av {
            Some(av) if av.tiers.iter().any(|&(gg, _)| gg == g) => {
                let j = av.tiers.iter().position(|&(gg, _)| gg == g).unwrap();
                let hh = th / av.tiers.len() as f64;
                (hh * j as f64, hh)
            }
            _ => (0.0, th),
        }
    };
    for (g, m) in p.members.iter().enumerate() {
        if m.is_empty() {
            continue;
        }
        let (yo, th) = section(g);
        let k = m.len();
        let cols = ((k as f64 * tw / th).sqrt()).ceil().max(1.0) as usize;
        let rows = k.div_ceil(cols);
        let (cwid, chei) = (tw / cols as f64, th / rows as f64);
        let half = cwid.min(chei) * 0.47;
        let mut rs: Vec<f64> = m.iter().map(|&i| geo[i].2).collect();
        rs.sort_by(|a, b| a.total_cmp(b));
        let gscale = half / rs[rs.len() * 3 / 4];
        let mut ord = m.clone();
        ord.sort_by(|&a, &b| hue(col(a)).total_cmp(&hue(col(b))).then(lum(col(a)).total_cmp(&lum(col(b)))));
        for (q, &i) in ord.iter().enumerate() {
            let (r, c) = (q / cols, q % cols);
            cell[i] = (8.0 + (c as f64 + 0.5) * cwid, 8.0 + yo + (r as f64 + 0.5) * chei);
            fitk[i] = gscale.min(half / geo[i].2).min(sc * 2.0);
        }
    }
    // 文言の絵
    let (mut labels, mut bigs): (Vec<Option<Overlay>>, Vec<Option<Overlay>>) = (Vec::new(), Vec::new());
    let mut av_labels: Vec<Option<Overlay>> = Vec::new();
    if let Some(t) = &inp.texts {
        for g in 0..G {
            let dark = lum(BOXES[boxc[g]].1) > 128.0;
            labels.push(if t[seat(g)].is_empty() || p.members[g].is_empty() { None } else { Some(quiz::render(&label_items(&t[seat(g)], dark, txw), txw, LH)?) });
        }
        if let Some(av) = &p.av {
            let dark = lum(BOXES[boxc[av.g]].1) > 128.0;
            for &(sg, _) in &av.tiers {
                av_labels.push(if t[seat(sg)].is_empty() { None } else { Some(quiz::render(&label_items(&t[seat(sg)], dark, txw), txw, LH)?) });
            }
        }
        for k in 0..2 {
            let s = &t[SEAT_GAP + k];
            // 全画面の完成形では完成形の席の文字を出さない（GDR-ANIM-011・016）
            bigs.push(if s.is_empty() || (k == 1 && inp.full_finale) { None } else { Some(quiz::render(&big_items(s, txw), txw, BH)?) });
        }
    }
    // 題の文字の絵（GDR-ANIM-015）
    let mut titles: Vec<(Overlay, usize, usize, usize)> = Vec::new();
    if let Some(tt) = &inp.title {
        let places = title_places(&lay, inp.landscape, tt);
        if places.is_empty() {
            eprintln!("--title: 絵の上下の余白が狭いので、題は出しません（横長で、絵が縦に長いとき。GDR-ANIM-015）");
        }
        for (x, y, tw2, th2, s) in places {
            titles.push((quiz::render(&title_items(&s, tw2, th2), tw2, th2)?, x, y, tw2));
        }
    }
    // メーターの文字と、札の絵（GDR-ANIM-028）
    let hyp = inp.hype.as_ref();
    let glyphs = match hyp.filter(|h| h.meter) {
        Some(h) => {
            let chars: String = format!("{}{}0123456789.", h.meter_pct, h.meter_cnt).replace("{p}", "").replace("{n}", "").replace("{N}", "");
            Some(MeterChars::new(chars.chars(), h.meter_font, h.meter_text_color)?)
        }
        None => None,
    };
    // 数字の列の印と台本（GDR-ANIM-040）: 色を変える桁・遅らせる区間（列の添字）。auto はメーターの印のオプションの値
    let marks: Vec<Mark> = match (hyp, &inp.digit) {
        (Some(h), Some(_)) => {
            let (m, notes) = marks(inp, h.meter_mark.as_deref())?;
            for x in notes {
                eprintln!("{x}");
            }
            if m.iter().any(|m| matches!(m.fx.ease, Some(crate::scenario::V::Val(_)))) {
                eprintln!("台本の ease は箱 UI では効きません（ストリーム UI の効果です）");
            }
            m
        }
        _ => Vec::new(),
    };
    // 列の添字 → 色（色の効果のある区間のうち後のもの）と、色ごとの字形
    let mut mcol: std::collections::HashMap<usize, [f64; 3]> = std::collections::HashMap::new();
    let mut mark_gl: Vec<([f64; 3], MeterChars)> = Vec::new();
    if let Some(h) = hyp.filter(|h| h.meter) {
        for m in &marks {
            if let Some(c) = m.fx.color {
                let c = match c {
                    crate::scenario::V::Auto => h.meter_mark_color,
                    crate::scenario::V::Val(c) => c,
                };
                for k in m.a..m.e {
                    mcol.insert(k, c);
                }
                if !mark_gl.iter().any(|g| g.0 == c) {
                    mark_gl.push((c, MeterChars::new("0123456789.".chars(), h.meter_font, c)?));
                }
            }
        }
    }
    let areas: Vec<f64> = inp.shapes.iter().map(|s| area(&polygon(&s.e))).collect();
    let area_all: f64 = areas.iter().sum::<f64>().max(1e-9);
    let mut ranks: Vec<Option<(Overlay, usize)>> = Vec::new();
    if let Some(h) = hyp {
        for r in &h.rank {
            ranks.push(if r.is_empty() {
                None
            } else {
                let units: f64 = r.chars().map(|c| if c.is_ascii() { 0.62 } else { 1.0 }).sum();
                let (rw, rh) = ((units * h.rank_size + 8.0).ceil() as usize, (h.rank_size * 1.35).ceil() as usize);
                let rgb = h.rank_color.map(|v| v as u8);
                let it = [
                    Item::Text { x: rw as f64 / 2.0 + 3.0, y: h.rank_size * 1.05 + 3.0, size: h.rank_size, weight: 700, rgb: [0, 0, 0], a: 0.6, text: r.clone() },
                    Item::Text { x: rw as f64 / 2.0, y: h.rank_size * 1.05, size: h.rank_size, weight: 700, rgb, a: 1.0, text: r.clone() },
                ];
                Some((quiz::render(&it, rw, rh)?, rw))
            });
        }
    }
    // 札の出来事: 箱が入りきった時（止め始め）か、雪崩の段の始まり（箱・大きさ・実際の時刻）
    let stop_start = |x: f64| real(x, &p.stops, pause) - if p.stops.iter().any(|&(q, _)| q == x) { pause } else { 0.0 };
    let mut rank_ev: Vec<(usize, usize, f64)> = Vec::new();
    if hyp.is_some() {
        for g in 0..G {
            if p.members[g].is_empty() || p.box_in[g].is_nan() {
                continue;
            }
            match p.av.as_ref().filter(|av| av.g == g) {
                Some(av) => rank_ev.extend(av.tiers.iter().map(|&(gg, ws)| (g, gg, stop_start(ws)))),
                None => rank_ev.push((g, g, stop_start(p.box_in[g] + SLIDE))),
            }
        }
    }
    // メーターが消える実際の時刻
    let meter_end = hyp.map_or(f64::INFINITY, |h| match h.meter_hide {
        MeterHide::Gap => stop_start(p.t_gap),
        MeterHide::Reveal => real(p.t_sc, &p.stops, pause),
        MeterHide::Never => f64::INFINITY,
    });
    // 正解前の溜め（しめの間の止め始め〜答えの始まり）と、紙吹雪（GDR-ANIM-028）
    let (cs, ce) = (stop_start(p.t_gap), real(p.t_sc, &p.stops, pause));
    let v_end = total as f64 / FPS;
    let confetti: Option<Box<dyn crate::effect::Fx>> = hyp.filter(|h| h.confetti > 0.0 && h.confetti_time > 0.0).map(|h| {
        let pl = crate::effect::Place { ox: 0.0, oy: 0.0, scale: 1.0, fw: sw, fh: sh, iw: sw, ih: sh };
        let colors = if h.confetti_colors.is_empty() { crate::hype::Hype::from(&crate::hype::defaults()).confetti_colors } else { h.confetti_colors.clone() };
        let o = crate::effect::Opts { wind: h.confetti_wind, amount: h.confetti, len: 15.0, seed: 0, dim: 0.0 };
        let region = crate::effect::Region::new(&pl, |_, _| true);
        crate::effect::build(&crate::effect::Ctx { name: "confetti", seeds: &[], pl, o, region, colors, base: &[], at: None })
    });
    let mut cbytes = if confetti.is_some() { vec![0u8; sw * sh * 3] } else { Vec::new() };
    // 完成形に重ねる文字（GDR-ANIM-030）: 段ごとの文字の絵・場所・始まり（完成形の始まり = 合図 finale の時刻）
    let t_fin = p.t_sc + SCATTER;
    let fin0 = if inp.full_finale { real(t_fin, &p.stops, pause) } else { stop_start(t_fin) };
    let mut ftext: Vec<(Overlay, f64, f64, f64, &crate::finale::Row)> = Vec::new();
    if let Some(ft) = &inp.finale_text {
        let (fs, lay) = (ft.sizes(sw, sh), ft.layout(sw, sh));
        for (i, r) in ft.rows.iter().enumerate() {
            let (f, (y, hh)) = (fs[i], lay[i]);
            let oh = hh.ceil() as usize;
            let (x, by) = (sw as f64 / 2.0, hh / 2.0 + f * 0.35);
            let it = [
                Item::Text { x: x + f * 0.04, y: by + f * 0.04, size: f, weight: r.weight, rgb: [0, 0, 0], a: r.shadow, text: r.text.clone() },
                Item::Text { x, y: by, size: f, weight: r.weight, rgb: r.color.map(|v| v as u8), a: 1.0, text: r.text.clone() },
            ];
            ftext.push((quiz::render(&it, sw, oh)?, y, hh, fin0 + ft.start(i), r));
        }
        if let Some(last) = ftext.last()
            && last.3 + ft.fade > v_end
        {
            eprintln!("--parts-finale-text の {} 段目は、動画の終わりまでに出きりません（--parts-finale-text-step を短くするか、--parts-finale-text-read で完成形を延ばしてください）", ftext.len());
        }
    }
    // 写真（評価の大きさ）を絵の場所の大きさに（双一次）
    let (pwi, phi) = (pw as usize, ph as usize);
    let photo: Vec<f64> = (0..pwi * phi * 3)
        .map(|j| {
            let (q, c) = (j / 3, j % 3);
            let (x, y) = ((q % pwi) as f64, (q / pwi) as f64);
            let (u, v) = (((x + 0.5) / sc - 0.5).clamp(0.0, w - 1.0), ((y + 0.5) / sc - 0.5).clamp(0.0, h - 1.0));
            let (x0, y0) = (u.floor() as usize, v.floor() as usize);
            let (x1, y1) = ((x0 + 1).min(inp.w - 1), (y0 + 1).min(inp.h - 1));
            let (fx, fy) = (u - x0 as f64, v - y0 as f64);
            let at = |xx: usize, yy: usize| inp.photo[(yy * inp.w + xx) * 3 + c];
            (at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx) * (1.0 - fy) + (at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx) * fy
        })
        .collect();
    // 範囲・透明: 描いてはいけない画素（絵の場所の画素ごと）
    let hide: Option<Vec<bool>> = inp.mask.iter().any(|m| !m).then(|| {
        (0..pwi * phi)
            .map(|q| {
                let (x, y) = (((q % pwi) as f64 + 0.5) / sc, ((q / pwi) as f64 + 0.5) / sc);
                !inp.mask[(y as usize).min(inp.h - 1) * inp.w + (x as usize).min(inp.w - 1)]
            })
            .collect()
    });

    // 完成形の全画面（GDR-ANIM-011）: ぼかした背景と、写真の目標の四角
    // 写真の出どころ: 元の解像度があれば、目標の四角の大きさにした絵（GDR-ANIM-013）。なければ評価の大きさの写真
    // 元の解像度の道では、目標の四角を整数の画素にそろえ、広がり終えたら R をそのまま写す（レビュー A-2）
    let fin_src: Option<(Vec<f64>, usize, usize, (f64, f64, f64, f64))> = inp.full_finale.then_some(()).and(inp.hi).map(|(hp, hw, hh)| {
        let r = full_rect(w, h, sw as f64, sh as f64);
        let (tw, th) = ((r.2.round() as usize).max(1), (r.3.round() as usize).max(1));
        let (x0, y0) = (((sw as f64 - tw as f64) / 2.0).round(), ((sh as f64 - th as f64) / 2.0).round());
        (crate::movie::resample(hp, hw, hh, tw, th), tw, th, (x0, y0, tw as f64, th as f64))
    });
    let finale = inp.full_finale.then(|| (blurred_bg(inp.photo, inp.w, inp.h, sw, sh), fin_src.as_ref().map_or_else(|| full_rect(w, h, sw as f64, sh as f64), |f| f.3)));
    let t_full = p.t_sc + SCATTER;
    let mut mov = open(sw, sh, total).map_err(|e| format!("部品箱: {e}"))?;
    let mut bytes = vec![0u8; sw * sh * 3];
    let mut buf = vec![0.0; sw * sh * 3];
    let al = inp.alpha;
    // 刺激の演出（GDR-ANIM-028）: 図形が着く実際の時刻と、揺れの振れ幅
    let hy = inp.hype.as_ref();
    let land_r: Vec<f64> = if hy.is_some() { (0..n).map(|i| real(p.launch[i] + p.dur[i], &p.stops, pause)).collect() } else { Vec::new() };
    let amp0 = hy.map_or(0.0, |h| 0.01 * sw.min(sh) as f64 * h.shake);
    let to_screen = |i: usize, px: f64, py: f64, ang: f64, scale: f64| -> Outline {
        let (ca, sa) = (ang.cos(), ang.sin());
        let o = &geo[i].1;
        Outline { convex: o.convex, cs: o.cs.iter().map(|c| c.iter().map(|q| (px + (q.0 * ca - q.1 * sa) * scale, py + (q.0 * sa + q.1 * ca) * scale)).collect()).collect() }
    };
    // 数字の列の出た数（GDR-FIT-016）: ふだんは着いた数に合わせ、印の桁だけ 1 桁ずつ遅らせて、出そろったら止め、後で追いつく
    let mut shown = 0usize;
    let (mut budget, mut hold_until) = (0.0f64, f64::NEG_INFINITY);
    // 止めた後に流している印の終わり（列の添字）と、前のコマで左の端に見えていた最初の添字
    let (mut trail, mut first_vis): (Option<(usize, f64)>, usize) = (None, 0);
    let lead = inp.digit.as_ref().is_some_and(|d| d.meter().lead);
    // メーターの列だけ遅らせる区間（meter の型。印のオプションの範囲は全部・台本は時間の効果のある区間。始めの順）
    let mut mark_idx: Vec<BoxZone> = hyp.map_or(Vec::new(), |h| box_zones(&marks, h, true));
    mark_idx.sort_by_key(|z| (z.a, z.e));
    // 動画の時刻 → 実際の時刻（スローの間はゆっくり進む）と、場面の時刻（逆向きの型は今の型の時刻を後ろから辿る。終わりは止める。GDR-ANIM-014）
    let time_of = |f: usize| -> (f64, f64) {
        let fu = slow_mo.as_ref().map_or(f as f64 / FPS, |s| s.to_real(f as f64 / FPS));
        (fu, if inp.reverse { rv.a - warp(fu, &rv.stops, pause).min(rv.end) } else { warp(fu, &p.stops, pause) })
    };
    // 開始時の下地（GDR-FIT-025）: 背景は、はじける・写真へ移り始める時刻までに消える
    let g_len = inp.ground.as_ref().map(|g| g.len((0..total).find(|&f| time_of(f).1 >= p.t_sc).unwrap_or(total) as f64 / FPS));
    let mut bg = Vec::new();
    for f in 0..total {
        let (fu, t) = time_of(f);
        for q in buf.as_chunks_mut::<3>().0 {
            q.copy_from_slice(&PAGE);
        }
        // 演出の経過は実際の時刻で数える（止めている間も進む。GDR-ANIM-028）
        let tr = fu;
        let popk = |i: usize| -> f64 {
            match hy {
                Some(h) if h.pop > 0.0 && h.pop_time > 0.0 && Hype::upto(grp[i], h.pop_to) => {
                    let e = tr - land_r[i];
                    if (0.0..h.pop_time).contains(&e) { 1.0 + 0.15 * h.pop * (1.0 - e / h.pop_time).powi(2) } else { 1.0 }
                }
                _ => 1.0,
            }
        };
        // 絵: 下地と、着いた図形を描いた順に重ねる
        let ba = ((t - 0.2) / 0.7).clamp(0.0, 1.0);
        let su = ((t - p.t_sc) / SCATTER).clamp(0.0, 1.0);
        rect(&mut buf, dim, clip.0, clip.1, clip.2, clip.3, inp.base, ba);
        // 開始時の下地（GDR-FIT-025）: 今の地と下地の絵を背景の濃さで混ぜる（図形はその上に重ねる）。描いてはいけない所もこの地に戻す
        // 残す形は描く場所の中をいつも下地の絵にし、余白だけを消す
        let gk = match (&inp.ground, g_len) {
            (Some(g), Some(l)) => g.k(f as f64 / FPS, l),
            _ => 0.0,
        };
        if let Some(g) = inp.ground.as_ref().filter(|g| g.keep) {
            g.paste_inside(&mut buf, sw, clip);
        }
        if let Some(g) = inp.ground.as_ref().filter(|_| gk > 0.0) {
            for (o, x) in buf.iter_mut().zip(&g.px) {
                *o = x * gk + *o * (1.0 - gk);
            }
        }
        if inp.ground.is_some() {
            bg.clone_from(&buf);
        }
        if su > 0.0 && !inp.burst {
            // はじけない: 描き終えた絵と写真を 1 枚ずつとして混ぜる（図形は動かない。時刻は同じ。GDR-ANIM-022）
            for i in 0..n {
                let (c, _, _) = &geo[i];
                let pts = to_screen(i, ox + c.0 * sc, oy + c.1 * sc, 0.0, sc);
                fill_shape(&mut buf, dim, &pts, col(i), al, Some(clip), 0.0);
            }
            for y in 0..phi {
                for x in 0..pwi {
                    let o = ((oy as usize + y) * sw + ox as usize + x) * 3;
                    for c in 0..3 {
                        buf[o + c] = buf[o + c] * (1.0 - su) + photo[(y * pwi + x) * 3 + c] * su;
                    }
                }
            }
        } else if su > 0.0 {
            // はじける: 下は下地から写真へ混ぜ、図形を外へずらしながら薄くする
            for y in 0..phi {
                for x in 0..pwi {
                    let o = ((oy as usize + y) * sw + ox as usize + x) * 3;
                    for c in 0..3 {
                        let b = if inp.ground.is_some() { bg[o + c] } else { inp.base[c] };
                        buf[o + c] = b * (1.0 - su) + photo[(y * pwi + x) * 3 + c] * su;
                    }
                }
            }
            if su < 1.0 {
                let e = su * su;
                let (ccx, ccy) = (w / 2.0, h / 2.0);
                for i in 0..n {
                    let (c, _, _) = &geo[i];
                    let (mut ddx, mut ddy) = (c.0 - ccx, c.1 - ccy);
                    let l = (ddx * ddx + ddy * ddy).sqrt().max(1e-6);
                    ddx /= l;
                    ddy /= l;
                    let dist = 0.6 * h * (0.4 + 0.6 * rnd(i, 7)) * e;
                    let ang = 0.6 * (rnd(i, 8) - 0.5) * 2.0 * e;
                    let pts = to_screen(i, ox + (c.0 + ddx * dist) * sc, oy + (c.1 + ddy * dist) * sc, ang, sc);
                    fill_shape(&mut buf, dim, &pts, col(i), al * (1.0 - su), Some(clip), 0.0);
                }
            }
        } else {
            for i in 0..n {
                let (c, _, _) = &geo[i];
                if p.aval[i] {
                    // 雪崩: 少し大きく薄い状態から収まる（描いた順の位置で。GDR-ANIM-008）
                    if t >= p.launch[i] {
                        let u = ((t - p.launch[i]) / p.dur[i]).clamp(0.0, 1.0);
                        let e = ease_out(u);
                        let pts = to_screen(i, ox + c.0 * sc, oy + c.1 * sc, 0.0, sc * (1.25 - 0.25 * e) * popk(i));
                        fill_shape(&mut buf, dim, &pts, col(i), al * e, Some(clip), 0.0);
                    }
                } else if t >= p.launch[i] + p.dur[i] {
                    let pts = to_screen(i, ox + c.0 * sc, oy + c.1 * sc, 0.0, sc * popk(i));
                    fill_shape(&mut buf, dim, &pts, col(i), al, Some(clip), 0.0);
                }
            }
            // 着いた図形の縁の光: 全部の図形を描いた後にまとめて（後の図形に隠れない。GDR-ANIM-028）
            if let Some(h) = hy.filter(|h| h.glow > 0.0 && h.glow_time > 0.0) {
                for i in 0..n {
                    let e = tr - land_r[i];
                    if Hype::upto(grp[i], h.glow_to) && (0.0..h.glow_time).contains(&e) {
                        let (c, _, _) = &geo[i];
                        let pts = to_screen(i, ox + c.0 * sc, oy + c.1 * sc, 0.0, sc * popk(i));
                        fill_shape(&mut buf, dim, &pts, h.glow_color, (0.35 * h.glow * (1.0 - e / h.glow_time)).min(1.0), Some(clip), 0.0);
                    }
                }
            }
        }
        // 範囲・透明の外は描かない（画面の地の色）
        if let Some(hd) = &hide {
            for (q, &hh) in hd.iter().enumerate() {
                if hh && su < 1.0 {
                    let o = ((oy as usize + q / pwi) * sw + ox as usize + q % pwi) * 3;
                    if inp.ground.is_some() {
                        buf[o..o + 3].copy_from_slice(&bg[o..o + 3]);
                    } else {
                        buf[o..o + 3].copy_from_slice(&PAGE);
                    }
                }
            }
        }
        // 正解前の寄り（絵の場所の中。GDR-ANIM-028）
        if let Some(h) = hyp.filter(|h| h.charge_zoom > 0.0) {
            let z = if tr < cs {
                1.0
            } else if tr < ce {
                1.0 + h.charge_zoom * ease((tr - cs) / (ce - cs).max(1e-6))
            } else if h.charge_zoom_back > 0.0 {
                1.0 + h.charge_zoom * (1.0 - ease((tr - ce) / h.charge_zoom_back))
            } else {
                1.0
            };
            zoom(&mut buf, dim, clip, z);
        }
        // 揺れ（絵だけ。GDR-ANIM-028）
        let shk = hy.map_or((0.0, 0.0), |h| shake_offset(h, &grp, &land_r, tr, amp0));
        if hy.is_some_and(|h| h.shake_picture) {
            shift(&mut buf, dim, clip, shk.0, shk.1, PAGE);
        }
        // 箱（横に滑って入れ替わる）とラベル
        for g in 0..G {
            if p.members[g].is_empty() || p.box_in[g].is_nan() {
                continue;
            }
            // 縦長は右から入って左へ、横長は下から入って上へ抜ける（GDR-ANIM-010）
            let span = if inp.landscape { sh } else { sw } as f64;
            let d = if t < p.box_in[g] {
                continue;
            } else if t < p.box_in[g] + SLIDE {
                span * (1.0 - ease_out((t - p.box_in[g]) / SLIDE))
            } else if t < p.box_out[g] {
                0.0
            } else if t < p.box_out[g] + SLIDE {
                -span * ease((t - p.box_out[g]) / SLIDE)
            } else {
                continue;
            };
            let (dx, dy) = if inp.landscape { (0.0, d) } else { (d, 0.0) };
            let bcol = BOXES[boxc[g]].1;
            rect(&mut buf, dim, bx0 + dx, by0 + dy, bx1 + dx, by1 + dy, bcol, 1.0);
            // ラベル: 雪崩の間は、後ろの箱の席の文言を区間を等分して順に（GDR-ANIM-008）
            // ラベル: まとめた箱は、始まった雪崩のうち最後の段の席（入りのときは最初の段の席。GDR-ANIM-008）
            let lab = match &p.av {
                Some(av) if av.g == g => {
                    let j = av.tiers.iter().rposition(|&(_, ws)| t >= ws).unwrap_or(0);
                    av_labels.get(j).and_then(|o| o.as_ref())
                }
                _ => labels.get(g).and_then(|o| o.as_ref()),
            };
            if let Some(lab) = lab {
                rect(&mut buf, dim, bx0 + dx, ly + dy, bx1 + dx, ly + LH as f64 + dy, bcol, 1.0);
                blit(&mut buf, dim, lab, txw, tx + dx, (ly as usize) as f64 + dy, 1.0);
            }
            // 段の区切りの細い線（まとめた箱）
            if let Some(av) = p.av.as_ref().filter(|av| av.g == g) {
                for j in 1..av.tiers.len() {
                    let y = by0 + dy + 8.0 + th * j as f64 / av.tiers.len() as f64;
                    rect(&mut buf, dim, bx0 + dx + 8.0, y - 0.75, bx1 + dx - 8.0, y + 0.75, if lum(bcol) > 128.0 { [120.0; 3] } else { [150.0; 3] }, 0.6);
                }
            }
            for &i in &in_box(g) {
                if t >= p.launch[i] {
                    continue;
                }
                let pop = 1.0 + 0.3 * (1.0 - ((p.launch[i] - t) / 0.4).clamp(0.0, 1.0));
                let (cx, cy) = (bx0 + cell[i].0 + dx, by0 + cell[i].1 + dy);
                // 箱の色に近い部品には、明るさの逆のふちを付ける
                if cdist(col(i), bcol) < 120.0 {
                    let k = 1.0 + 2.0 / (geo[i].2 * fitk[i] * pop).max(1.0);
                    let edge = if lum(col(i)) < 128.0 { [245.0, 245.0, 245.0] } else { [20.0, 20.0, 24.0] };
                    fill_shape(&mut buf, dim, &to_screen(i, cx, cy, 0.0, fitk[i] * pop * k), edge, 1.0, None, 1.0);
                }
                fill_shape(&mut buf, dim, &to_screen(i, cx, cy, 0.0, fitk[i] * pop), col(i), 1.0, None, 1.0);
            }
            // ランクの札と箱の縁の光（GDR-ANIM-028）
            if let Some(h) = hyp {
                for &(_, gg, ev) in rank_ev.iter().filter(|e| e.0 == g) {
                    let e = tr - ev;
                    if e < 0.0 {
                        continue;
                    }
                    let k = seat(gg);
                    let ea = (0.8 * h.rank_edge * (1.0 - e / (h.rank_time + 0.6))).clamp(0.0, 1.0);
                    if ea > 0.0 {
                        let th = 5.0;
                        let (x0, y0, x1, y1) = (bx0 + dx - th, by0 + dy - th, bx1 + dx + th, by1 + dy + th);
                        let rb = Hype::upto(gg, h.rainbow_to);
                        let side = |j: usize| if rb { rainbow(tr * h.rainbow_speed + j as f64 * 0.25) } else { h.rank_edge_color };
                        rect(&mut buf, dim, x0, y0, x1, y0 + th, side(0), ea);
                        rect(&mut buf, dim, x1 - th, y0, x1, y1, side(1), ea);
                        rect(&mut buf, dim, x0, y1 - th, x1, y1, side(2), ea);
                        rect(&mut buf, dim, x0, y0, x0 + th, y1, side(3), ea);
                    }
                    if let Some(Some((o, ow))) = ranks.get(k) {
                        let u = if h.rank_time > 0.0 { (e / h.rank_time).min(1.0) } else { 1.0 };
                        let ra = (1.0 - (e - h.rank_time) / 0.4).clamp(0.0, 1.0);
                        if ra > 0.0 {
                            blit_scaled(&mut buf, dim, o, *ow, (bx0 + bx1) / 2.0 + dx, (by0 + by1) / 2.0 + dy, 1.0 - 0.5 * ease_out(u), ra);
                        }
                    }
                }
            }
        }
        // 飛んでいる図形（描いた順）。箱と飛び始めは不透明、着くにつれて作風の不透明度へ
        for i in 0..n {
            if p.aval[i] || t < p.launch[i] || t >= p.launch[i] + p.dur[i] {
                continue;
            }
            let (c, _, _) = &geo[i];
            // 逆向きは、ゆっくり離れて加速して箱に飛び込む（逆の時刻で見て。GDR-ANIM-014）
            let u = (t - p.launch[i]) / p.dur[i];
            let mut e = if inp.reverse { 1.0 - (1.0 - u) * (1.0 - u) } else { ease(u) };
            // 着く直前の溜め: 早めに直前の姿まで来て止まり、元の時刻にはまる（GDR-ANIM-028）
            let mut sc_end = sc;
            if let Some(h) = hy.filter(|h| h.hold > 0.0 && Hype::upto(grp[i], h.hold_to)) {
                let hd = h.hold.min(h.hold_max * p.dur[i]);
                if hd > 0.0 {
                    let uu = ((t - p.launch[i]) / (p.dur[i] - hd)).min(1.0);
                    e = ease(uu) * (1.0 - h.hold_near);
                    // 直前の姿（e = 1 − hold-near）で大きさがちょうど sc × hold-scale になるように
                    sc_end = fitk[i] + (sc * h.hold_scale - fitk[i]) / (1.0 - h.hold_near).max(1e-6);
                }
            }
            let (sx, sy) = (bx0 + cell[i].0, by0 + cell[i].1);
            let (ex, ey) = (ox + c.0 * sc, oy + c.1 * sc);
            let (mx, mut my) = ((sx + ex) / 2.0 + (rnd(i, 1) - 0.5) * 200.0, sy.min(ey) - 100.0 - rnd(i, 2) * 120.0);
            if inp.landscape {
                // 横長は画面の上の外を通らないように（レビュー A-3）
                my = my.max(10.0);
            }
            let u = 1.0 - e;
            let (px, py) = (u * u * sx + 2.0 * u * e * mx + e * e * ex, u * u * sy + 2.0 * u * e * my + e * e * ey);
            let scale = fitk[i] + (sc_end - fitk[i]) * e;
            let ang = (1.0 - e) * (rnd(i, 3) - 0.5) * 2.0 * PI;
            fill_shape(&mut buf, dim, &to_screen(i, px, py, ang, scale), col(i), 1.0 + (al - 1.0) * e, Some(clip), 1.0 - e);
        }
        // 完成度のメーター（GDR-ANIM-028）
        if let (Some(h), Some((mx0, my0, mx1, my1))) = (hyp.filter(|h| h.meter), meter_box) {
            let ma = ((tr - 0.3) / 0.5).clamp(0.0, 1.0).min(((meter_end + 0.3 - tr) / 0.3).clamp(0.0, 1.0));
            if ma > 0.0 {
                let landed: Vec<usize> = (0..n).filter(|&i| t >= p.launch[i] + p.dur[i]).collect();
                let frac = landed.iter().map(|&i| areas[i]).sum::<f64>() / area_all;
                if meter_over {
                    rect(&mut buf, dim, mx0, my0, mx1, my1, [0.0; 3], 0.45 * ma);
                }
                let pad = if meter_over { 8.0 } else { 0.0 };
                let (bx_0, bx_1, by_1) = (mx0 + pad, mx1 - pad, my1 - pad.min(4.0));
                rect(&mut buf, dim, bx_0, by_1 - h.meter_bar, bx_1, by_1, [70.0, 72.0, 80.0], ma);
                rect(&mut buf, dim, bx_0, by_1 - h.meter_bar, bx_0 + (bx_1 - bx_0) * frac.min(1.0), by_1, h.meter_color, ma);
                if let (Some(gl), Some(dg)) = (&glyphs, inp.digit.as_ref().filter(|d| h.meter_digits != Some(false) && !d.glyphs.cell)) {
                    // 数字を並べる（GDR-FIT-016）: 着いた数字を右から詰め、あふれたら左から消す（折り返さない）
                    let tgt = landed.len();
                    if tgt < shown || slow_mo.is_some() {
                        // 動画全体をスローにするときは、メーターは着いた数どおり
                        shown = tgt;
                    } else if tr < hold_until {
                    } else if let Some((e, scroll)) = trail {
                        // 印の桁が左の端で全部切れるまで、1 桁ずつゆっくり流す
                        if first_vis >= e || scroll <= 0.0 {
                            trail = None;
                        } else {
                            budget += 1.0 / FPS;
                            while budget >= scroll && shown < tgt {
                                shown += 1;
                                budget -= scroll;
                            }
                        }
                    } else {
                        let zone = mark_idx.iter().find(|z| z.e > shown).copied().filter(|z| z.step > 0.0);
                        match zone {
                            Some(z) if shown >= z.a => {
                                budget += 1.0 / FPS;
                                while budget >= z.step && shown < tgt.min(z.e) {
                                    shown += 1;
                                    budget -= z.step;
                                }
                                if shown == z.e {
                                    hold_until = tr + z.hold;
                                    budget = 0.0;
                                    trail = Some((z.e, z.scroll));
                                }
                            }
                            z => {
                                let cap = z.map_or(usize::MAX, |z| z.a);
                                shown = tgt.min(cap).min(shown + (h.meter_catch / FPS).ceil() as usize);
                            }
                        }
                    }
                    let mut s = String::new();
                    if dg.order.is_free() {
                        let mut by_t = landed.clone();
                        by_t.sort_by(|&a, &b| (p.launch[a] + p.dur[a]).total_cmp(&(p.launch[b] + p.dur[b])).then(a.cmp(&b)));
                        by_t.truncate(shown);
                        for i in by_t {
                            if let Geom::Glyph { d, .. } = inp.shapes[i].e {
                                s.push((b'0' + d) as char);
                            }
                        }
                    } else {
                        for k in 0..shown {
                            s.push((b'0' + dg.order.seq[k % dg.order.seq.len()]) as char);
                            if k == 0 && dg.meter().point {
                                s.push('.');
                            }
                        }
                    }
                    let room = bx_1 - bx_0;
                    let mut cut = s.len().saturating_sub(400);
                    while cut < s.len() && gl.width(&s[cut..]) > room {
                        cut += 1;
                    }
                    // 左の端に見える最初の文字の、列の添字（円周率は「3.」の小数点の分を引く）
                    first_vis = if dg.meter().point && !dg.order.seq.is_empty() && cut >= 2 { cut - 1 } else { cut };
                    let ty = (by_1 - h.meter_bar - 2.0 - gl.h as f64).max(my0);
                    // 1 文字ずつ: 列の中の位置から小数の桁の番号（円周率は「3.」の後が 1 桁目、ほかは頭が 1 桁目）を出し、印の桁は色を変える
                    let mut x = bx_1 - gl.width(&s[cut..]);
                    for (j, c) in s.char_indices().skip_while(|&(j, _)| j < cut) {
                        // 列の添字（頭の字が整数の部分なら「3.」の小数点の分を引き、頭の字は印にしない）
                        let li = if lead { j.checked_sub(1) } else { Some(j) };
                        let mc = if c == '.' { None } else { li.and_then(|k| mcol.get(&k)) };
                        let g = match mc {
                            Some(mc) => mark_gl.iter().find(|q| q.0 == *mc).map_or(gl, |q| &q.1),
                            None => gl,
                        };
                        let one = c.to_string();
                        g.draw(&mut buf, dim, &one, x, ty, ma);
                        x += gl.width(&one);
                    }
                } else if let Some(gl) = &glyphs {
                    let pct = (frac * 100.0).floor().min(100.0) as usize;
                    let ty = (by_1 - h.meter_bar - 2.0 - gl.h as f64).max(my0);
                    if !h.meter_pct.is_empty() {
                        gl.draw(&mut buf, dim, &meter_text(&h.meter_pct, pct, landed.len(), n), bx_0, ty, ma);
                    }
                    if !h.meter_cnt.is_empty() {
                        let s = meter_text(&h.meter_cnt, pct, landed.len(), n);
                        gl.draw(&mut buf, dim, &s, bx_1 - gl.width(&s), ty, ma);
                    }
                }
            }
        }
        // 題: 0.3〜0.8 秒で現れ、しめの間の 0.5 秒前から消える（GDR-ANIM-015）
        if !titles.is_empty() {
            let fa = ((t - 0.3) / 0.5).clamp(0.0, 1.0).min(((p.t_gap - t) / 0.5).clamp(0.0, 1.0));
            if fa > 0.0 {
                for (o, x, y, tw2) in &titles {
                    blit(&mut buf, dim, o, *tw2, *x as f64, *y as f64, fa);
                }
            }
        }
        // 正解前の集中線（画面の外から絵の真ん中へ。GDR-ANIM-028）
        if let Some(h) = hyp.filter(|h| h.charge > 0.0 && h.charge_lines > 0)
            && tr >= cs
            && tr < ce + 0.15
        {
            let la = (0.35 * h.charge).min(1.0) * ((tr - cs) / 0.3).clamp(0.0, 1.0) * ((ce + 0.15 - tr) / 0.15).clamp(0.0, 1.0);
            let (pcx, pcy) = (ox + pw / 2.0, oy + ph / 2.0);
            let (rout, rin0) = ((sw as f64).hypot(sh as f64), 0.5 * pw.hypot(ph) / 2.0);
            for j in 0..h.charge_lines {
                let a = 2.0 * PI * (j as f64 + 0.5 * rnd(j, 31)) / h.charge_lines as f64 + 2.0 * PI * h.charge_spin * (tr - cs);
                let rin = rin0 * (1.0 + 0.5 * rnd(j, 32));
                let (ca, sa) = (a.cos(), a.sin());
                let wd = h.charge_width * (0.6 + 0.8 * rnd(j, 33)) * 2.0;
                let tri = [(pcx + ca * rin, pcy + sa * rin), (pcx + ca * rout - sa * wd, pcy + sa * rout + ca * wd), (pcx + ca * rout + sa * wd, pcy + sa * rout - ca * wd)];
                fill(&mut buf, dim, &tri, h.charge_color, la, None, 1.0);
            }
        }
        // 大きな文字（しめの間・完成形）
        let spans = [(p.t_gap, p.t_sc + 0.5), (p.t_sc + SCATTER * 0.6, p.end + inp.extra + 1.0)];
        for (k, &(a0, a1)) in spans.iter().enumerate() {
            if let Some(Some(o)) = bigs.get(k)
                && t >= a0
                && t <= a1
            {
                let fa = ((t - a0) / 0.25).min((a1 - t) / 0.25).clamp(0.0, 1.0);
                let y0 = (((by0 + by1) / 2.0) as usize - BH / 2) as f64;
                match hyp.filter(|h| k == 0 && h.charge_pulses > 0 && h.charge_pulse_size > 0.0) {
                    // しめの間の文字が脈打つ（GDR-ANIM-028）
                    Some(h) => {
                        let u = ((tr - cs) / (ce - cs).max(1e-6)).clamp(0.0, 1.0);
                        let kk = 1.0 + h.charge_pulse_size * (PI * h.charge_pulses as f64 * u).sin().powi(2);
                        blit_scaled(&mut buf, dim, o, txw, tx + txw as f64 / 2.0, y0 + BH as f64 / 2.0, kk, fa);
                    }
                    None => blit(&mut buf, dim, o, txw, tx, y0, fa),
                }
            }
        }
        // 完成形: 写真が絵の場所から画面いっぱいへ広がり、背景はぼかした写真へ移る（GDR-ANIM-011）
        if let Some((bg, (fx, fy, fw, fh))) = &finale
            && t > t_full
        {
            let u = ease(((t - t_full) / ZOOM).clamp(0.0, 1.0));
            let (rx, ry) = (ox + (fx - ox) * u, oy + (fy - oy) * u);
            let (rw, rh) = (pw + (fw - pw) * u, ph + (fh - ph) * u);
            for y in 0..sh {
                for x in 0..sw {
                    let o = (y * sw + x) * 3;
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    if px >= rx && px < rx + rw && py >= ry && py < ry + rh {
                        let mut c = crate::movie::bilinear(inp.photo, inp.w, inp.h, (px - rx) / rw * w - 0.5, (py - ry) / rh * h - 0.5);
                        // 元の解像度の絵へ、広がる進み具合で移る（u = 0 は今と同じ。レビュー A-1）
                        if let Some((rp, tw, th, _)) = &fin_src {
                            let d = crate::movie::bilinear(rp, *tw, *th, (px - rx) / rw * *tw as f64 - 0.5, (py - ry) / rh * *th as f64 - 0.5);
                            for k in 0..3 {
                                c[k] = c[k] * (1.0 - u) + d[k] * u;
                            }
                        }
                        buf[o..o + 3].copy_from_slice(&c);
                    } else {
                        for k in 0..3 {
                            buf[o + k] = buf[o + k] * (1.0 - u) + bg[o + k] * u;
                        }
                    }
                }
            }
        }
        // 完成形に重ねる文字（GDR-ANIM-030）: 段ごとに帯と文字。現れてから脈打つ
        if let Some(ft) = &inp.finale_text {
            for (o, y, hh, t0, r) in &ftext {
                let e = tr - t0;
                if e < 0.0 {
                    continue;
                }
                let a = if ft.fade > 0.0 { (e / ft.fade).min(1.0) } else { 1.0 };
                if r.band > 0.0 {
                    rect(&mut buf, dim, 0.0, *y, sw as f64, y + hh, r.band_color, r.band * a);
                }
                let k = 1.0 + r.pulse * (PI * ft.pulse_speed * e).sin().powi(2);
                blit_scaled(&mut buf, dim, o, sw, sw as f64 / 2.0, y + hh / 2.0, k, a);
            }
        }
        // 答えの閃光（GDR-ANIM-028）
        if let Some(h) = hyp.filter(|h| h.flash > 0.0 && h.flash_time > 0.0)
            && (0.0..h.flash_time).contains(&(tr - ce))
        {
            rect(&mut buf, dim, 0.0, 0.0, sw as f64, sh as f64, h.flash_color, (0.45 * h.flash).min(1.0) * (1.0 - (tr - ce) / h.flash_time));
        }
        // 揺れ（画面全体。GDR-ANIM-028）
        if hy.is_some_and(|h| !h.shake_picture) {
            shift(&mut buf, dim, (0.0, 0.0, sw as f64, sh as f64), shk.0, shk.1, PAGE);
        }
        for (o, v) in bytes.iter_mut().zip(&buf) {
            *o = v.round().clamp(0.0, 255.0) as u8;
        }
        // 紙吹雪: 答えの始まりから。写しに描いて、出入りの濃さで混ぜる（エフェクトの confetti。GDR-ANIM-028）
        if let (Some(fx), Some(h)) = (&confetti, hyp) {
            let fe = tr - ce;
            if fe >= 0.0 && fe < h.confetti_time {
                let out = |rest: f64| if h.confetti_fade > 0.0 { (rest / h.confetti_fade).clamp(0.0, 1.0) } else { 1.0 };
                let ca = (fe / 0.1).clamp(0.0, 1.0) * out(h.confetti_time - fe).min(out(v_end - tr));
                if ca > 0.0 {
                    cbytes.copy_from_slice(&bytes);
                    fx.draw(&mut cbytes, fe);
                    for (b, c) in bytes.iter_mut().zip(&cbytes) {
                        *b = (*b as f64 * (1.0 - ca) + *c as f64 * ca).round() as u8;
                    }
                }
            }
        }
        mov.push(&bytes).map_err(|e| format!("部品箱: {e}"))?;
    }
    let out = mov.finish().map_err(|e| format!("部品箱: {e}"))?;
    let mut table = if inp.reverse { scenes_rev(&grp, pause, inp.avalanche) } else { scenes(&grp, pause, inp.avalanche) };
    // 完成形を延ばした分は、区切りの表の最後の行だけに足す（GDR-IO-019）
    if let Some(last) = table.last_mut() {
        last.end += inp.extra;
    }
    if let Some(st) = &slow_mo {
        for sc in &mut table {
            sc.start = st.to_video(sc.start);
            sc.end = st.to_video(sc.end);
        }
    }
    Ok((out, if inp.burst { table } else { without_burst(table) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 画面の中の描く場所（GDR-FIT-025）: ストリーム UI・撃ち込む UI は画面に収まる大きさで真ん中・箱 UI は配置のまま
    #[test]
    fn pic_rects() {
        assert_eq!(pic_rect(Ui::Stream, 400, 300, false, false, None), ((720, 1280), (0.0, 370.0, 720.0, 540.0)));
        assert_eq!(pic_rect(Ui::Shot, 300, 400, true, false, None), ((1280, 720), (370.0, 0.0, 540.0, 720.0)));
        let l = layout_m(400, 300, false, true, None);
        assert_eq!(pic_rect(Ui::Box, 400, 300, false, true, None), (l.dim, (l.ox, l.oy, l.pw, l.ph)));
    }

    #[test]
    fn groups_and_timing() {
        // 面積の境目でグループに分かれる
        assert_eq!([5.0, 3.0, 1.0, 0.2, 0.05, 0.01].map(group), [0, 0, 1, 2, 3, 4]);
        // 空のグループは箱を出さず、時刻は場面の順に増える
        let grp = vec![0, 0, 2, 2, 2, 4];
        let s = scenes(&grp, PAUSE, false);
        assert_eq!(s.len(), 3 + 3);
        assert!(s.windows(2).all(|w| w[0].start < w[1].start && w[0].start <= w[0].end));
        // 場面はすき間なく続く（しめの間 → はじける → 完成形）。終わりは全体の長さ
        let k = s.len();
        assert!((s[k - 2].start - s[k - 3].end).abs() < 1e-9 && (s[k - 1].start - s[k - 2].end).abs() < 1e-9);
        assert!((s[k - 1].end * FPS).ceil() as usize == frames(&grp, PAUSE, false));
        // 止める所ごとにコマが増える（箱 3 つ・しめの間・完成形 = 5 か所）
        assert_eq!(frames(&grp, 0.5, false) - frames(&grp, 0.0, false), 75);
        // 止めている間は時刻が進まない
        let p = plan(&grp, None);
        let (s0, _) = p.stops[0];
        assert_eq!(warp(s0 + 0.2, &p.stops, 0.5), s0);
        assert!((warp(s0 + 0.7, &p.stops, 0.5) - (s0 + 0.2)).abs() < 1e-9);
    }

    #[test]
    fn meter_layouts() {
        // メーターの帯: top・bottom は帯を取って箱が縮み、画面に収まる。overlay は配置を変えない（GDR-ANIM-028）
        for &(w, h) in &[(800, 448), (448, 800)] {
            for land in [false, true] {
                let base = layout(w, h, land, true);
                for pos in [MeterPos::Top, MeterPos::Bottom, MeterPos::Overlay] {
                    let l = layout_m(w, h, land, true, Some((pos, 36.0)));
                    let (x0, y0, x1, y1) = l.meter.unwrap();
                    let (sw, sh) = (l.dim.0 as f64, l.dim.1 as f64);
                    assert!(x0 >= 0.0 && y0 >= 0.0 && x1 <= sw && y1 <= sh && y1 - y0 == 36.0);
                    assert_eq!((l.ox, l.oy, l.pw, l.ph), (base.ox, base.oy, base.pw, base.ph));
                    if pos == MeterPos::Overlay {
                        assert_eq!((l.ly, l.by0, l.by1), (base.ly, base.by0, base.by1));
                    } else {
                        assert!(l.by1 - l.by0 < base.by1 - base.by0 && l.by0 < l.by1);
                        // 帯はラベル・箱と重ならない
                        assert!(y1 <= l.ly || y0 >= l.by1 || x1 <= l.bx0);
                    }
                }
            }
        }
        assert_eq!(meter_text("完成度 {p}% {n}/{N}", 37, 5, 9), "完成度 37% 5/9");
        assert_eq!(rainbow(0.0), [255.0, 0.0, 0.0]);
    }

    #[test]
    fn cue_table() {
        use crate::fit::{Ellipse, Shape};
        // 大きな図形 2 つ（特大）と小さな図形をたくさん。雪崩あり（GDR-ANIM-029）
        let mut sh = vec![Shape { e: Geom::Ellipse(Ellipse { x: 40.0, y: 40.0, rx: 30.0, ry: 20.0, a: 0.0 }), color: [1.0; 3], delta: 0.0 }; 2];
        for k in 0..60 {
            sh.push(Shape { e: Geom::Ellipse(Ellipse { x: 5.0 + k as f64, y: 50.0 + (k % 7) as f64, rx: 0.6, ry: 0.5, a: 0.0 }), color: [1.0; 3], delta: 0.0 });
        }
        let c = CueCfg { merge: 0.08, merge_av: 0.1, full: 20.0, big_to: 2 };
        let q = cues(&sh, 100, 100, PAUSE, true, true, &c);
        let count = |k: CueKind, q: &[Cue]| q.iter().filter(|x| x.kind == k).count();
        assert_eq!((count(CueKind::Charge, &q), count(CueKind::Reveal, &q), count(CueKind::Finale, &q)), (1, 1, 1));
        // 時刻はコマの時刻・増える順・強さは 0〜1
        assert!(q.iter().all(|x| ((x.t * FPS).round() - x.t * FPS).abs() < 1e-9 && x.strength > 0.0 && x.strength <= 1.0));
        assert!(q.windows(2).all(|w| w[0].t <= w[1].t));
        // 区切りの表と同じ時刻（charge はしめの間の始まり・reveal ははじけるの始まり）
        let grp = groups(&sh, 100, 100);
        let sc = scenes(&grp, PAUSE, true);
        let at = |n: &str| sc.iter().find(|x| x.name == n).unwrap().start;
        let tq = |k: CueKind| q.iter().find(|x| x.kind == k).unwrap().t;
        assert!((tq(CueKind::Charge) - at("しめの間")).abs() < 1.0 / FPS + 1e-9);
        assert!((tq(CueKind::Reveal) - at("はじける")).abs() < 1.0 / FPS + 1e-9);
        // 全画面の finale は止めた後（完成形の場面の始まり + 止める長さ）
        assert!(tq(CueKind::Finale) >= at("完成形（写真）") + PAUSE - 1e-9);
        assert!((cues(&sh, 100, 100, PAUSE, true, false, &c).iter().find(|x| x.kind == CueKind::Finale).unwrap().t - at("完成形（写真）")).abs() < 1.0 / FPS + 1e-9);
        // 着地: 全部で図形の数ぶん（まとめた数の和）。land と big は分かれ、big_to 0 で big なし
        let n_land = |q: &[Cue], full: f64| q.iter().filter(|x| x.kind == CueKind::Land).map(|x| (x.strength * full).round()).sum::<f64>();
        let c1 = CueCfg { full: 1000.0, ..c };
        let q1 = cues(&sh, 100, 100, PAUSE, true, true, &c1);
        assert_eq!(n_land(&q1, 1000.0) as usize, 60);
        assert!(count(CueKind::Big, &q1) >= 1);
        let q0 = cues(&sh, 100, 100, PAUSE, true, true, &CueCfg { big_to: 0, full: 1000.0, ..c });
        assert_eq!(count(CueKind::Big, &q0), 0);
        assert_eq!(n_land(&q0, 1000.0) as usize, 62);
        // 幅を広げると行が減る
        let wide = cues(&sh, 100, 100, PAUSE, true, true, &CueCfg { merge: 1.0, merge_av: 1.0, ..c });
        assert!(count(CueKind::Land, &wide) < count(CueKind::Land, &q));
        // 止める長さを変えると、実際の時刻で後ろへ動く
        let q2 = cues(&sh, 100, 100, 1.0, true, true, &c);
        assert!(q2.iter().find(|x| x.kind == CueKind::Reveal).unwrap().t > tq(CueKind::Reveal));
    }

    #[test]
    fn hype_shake() {
        // 揺れ: 揺らす大きさの図形が着いた直後だけ、経過で小さくなる。大の箱の外（中）は揺らさない（GDR-ANIM-028）
        let h = crate::hype::Hype::from(&crate::hype::defaults());
        let (grp, land) = (vec![0, 2], vec![1.0, 1.0]);
        let mag = |tr: f64| { let (x, y) = shake_offset(&h, &grp, &land, tr, 10.0); (x * x + y * y).sqrt() };
        assert_eq!(mag(0.99), 0.0);
        assert_eq!(mag(1.01 + h.shake_time), 0.0);
        let env = |e: f64| 10.0 * (1.0 - e / h.shake_time).powf(h.shake_curve) * 2f64.sqrt();
        assert!(mag(1.05) <= env(0.05) + 1e-9 && mag(1.2) <= env(0.2) + 1e-9 && env(0.2) < env(0.05));
        assert_eq!(shake_offset(&h, &[2], &[1.0], 1.05, 10.0), (0.0, 0.0));
        // ずらす: 空いた所は地の色
        let mut b = vec![0.0; 4 * 3];
        b[0] = 9.0;
        shift(&mut b, (4, 1), (0.0, 0.0, 4.0, 1.0), 1.0, 0.0, [5.0; 3]);
        assert_eq!((b[0], b[3]), (5.0, 9.0));
    }

    #[test]
    fn burst_names() {
        // はじけないときは名前だけ変わり、時刻は同じ（GDR-ANIM-022）
        let grp = vec![0, 0, 2, 2, 2, 4];
        let a = scenes(&grp, PAUSE, true);
        let b = without_burst(scenes(&grp, PAUSE, true));
        assert!(a.iter().zip(&b).all(|(x, y)| x.start == y.start && x.end == y.end));
        assert!(a.iter().any(|s| s.name == "はじける") && b.iter().any(|s| s.name == "写真へ移る") && b.iter().all(|s| s.name != "はじける"));
        let r = without_burst(scenes_rev(&grp, PAUSE, true));
        assert_eq!(r[1].name, "描いた絵へ移る（止める）");
    }

    #[test]
    fn avalanche_plan() {
        // 大の箱の後、中・小・極小をまとめた箱で 3 つの雪崩。右下ほど早く飛び立ち、次の雪崩は前が終わる前に始まる（GDR-ANIM-008）
        let grp = vec![0, 1, 2, 2, 3, 3, 4, 4];
        let d = vec![0.5, 0.5, 0.1, 0.9, 0.0, 1.0, 0.2, 0.8];
        let p = plan(&grp, Some(&d));
        let av = p.av.as_ref().unwrap();
        assert_eq!(av.g, 2);
        assert_eq!(av.tiers.iter().map(|t| t.0).collect::<Vec<_>>(), vec![2, 3, 4]);
        assert!(p.launch[3] < p.launch[2] && p.launch[5] < p.launch[4]);
        // 3 つ目の雪崩の始まりは、1 つ目の最後が着く前
        let last1 = [2, 3].iter().map(|&i| p.launch[i] + p.dur[i]).fold(0.0, f64::max);
        assert!(av.tiers[2].1 < last1);
        assert!(p.box_in[3].is_nan() && p.box_in[4].is_nan() && !p.box_in[2].is_nan());
        // 中が空なら小から。中・小・極小がすべて空なら雪崩なし。特大・大が空ならまとめた箱が最初
        assert_eq!(plan(&[0, 3, 4], Some(&[0.5; 3])).av.unwrap().g, 3);
        assert!(plan(&[0, 1], Some(&[0.5; 2])).av.is_none());
        assert_eq!(plan(&[2, 4], Some(&[0.5; 2])).av.unwrap().tiers.len(), 2);
        // 位置を変えてもコマの数は同じ（終わりは定数）
        let d2 = vec![1.0; 8];
        assert_eq!(plan(&grp, Some(&d)).end, plan(&grp, Some(&d2)).end);
        // 区切りの表は止める所とつながり、コマの数と合う
        let s = scenes(&grp, PAUSE, true);
        assert!(s.iter().any(|x| x.name.starts_with("雪崩 3")) && s.iter().all(|x| x.start.is_finite() && x.end >= x.start));
        assert_eq!((s.last().unwrap().end * FPS).ceil() as usize, frames(&grp, PAUSE, true));
    }

    #[test]
    fn reverse_plan() {
        // 逆向きの型: 区切りの表はつながり、終わりがコマの数と合う。雪崩は極小 → 小 → 中の順に戻る（GDR-ANIM-014）
        let grp = vec![0, 1, 2, 2, 3, 3, 4, 4];
        for av in [false, true] {
            let s = scenes_rev(&grp, PAUSE, av);
            assert!(s.iter().all(|x| x.start.is_finite() && x.end >= x.start - 1e-9));
            assert_eq!((s.last().unwrap().end * FPS).ceil() as usize, frames_rev(&grp, PAUSE, av));
            assert_eq!(s[0].start, 0.0);
        }
        let s = scenes_rev(&grp, PAUSE, true);
        let order: Vec<&str> = s.iter().filter(|x| x.name.starts_with("雪崩で戻る")).map(|x| x.name.as_str()).collect();
        assert!(order[0].contains("極小") && order[1].contains("（小") && order[2].contains("（中"));
        let st: Vec<f64> = s.iter().filter(|x| x.name.starts_with("雪崩で戻る")).map(|x| x.start).collect();
        assert!(st.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn resamples() {
        // 縮めるときは面積平均（2×2 → 1×1 は平均）、同じ大きさは変わらない（GDR-ANIM-013）
        let px = vec![0.0, 0.0, 0.0, 100.0, 100.0, 100.0, 50.0, 50.0, 50.0, 250.0, 250.0, 250.0];
        assert_eq!(crate::movie::resample(&px, 2, 2, 1, 1), vec![100.0; 3]);
        assert_eq!(crate::movie::resample(&px, 2, 2, 2, 2), px);
        // 比 1.5（3 → 2 画素）: 重なりの割合で重み（0,1 番目と 1,2 番目を半分ずつ）
        let row = vec![0.0, 0.0, 0.0, 30.0, 30.0, 30.0, 90.0, 90.0, 90.0];
        let r = crate::movie::resample(&row, 3, 1, 2, 1);
        assert!((r[0] - 10.0).abs() < 1e-9 && (r[3] - 70.0).abs() < 1e-9);
    }

    #[test]
    fn full_rects() {
        // 比が同じなら画面と一致、近ければ覆う（はみ出す）、遠ければ収まる（GDR-ANIM-011）
        let r = full_rect(800.0, 450.0, 1280.0, 720.0);
        assert!((r.0).abs() < 1e-9 && (r.2 - 1280.0).abs() < 1e-9 && (r.3 - 720.0).abs() < 1e-9);
        let r = full_rect(800.0, 500.0, 1280.0, 720.0);
        assert!(r.2 >= 1280.0 - 1e-9 && r.3 >= 720.0 - 1e-9);
        // 遠い比は、幅で収める倍率の 1 / 0.75 まで広げ（左右を 12.5% ずつ切る）、上下はぼかしで埋める
        let r = full_rect(800.0, 448.0, 720.0, 1280.0);
        assert!((r.2 - 960.0).abs() < 1e-9 && r.3 < 1280.0 && r.1 > 0.0);
        // 4:3 を 16:9 に: 境目で倍率が連続（1 画素違いで大きく変わらない）
        let (a, b) = (full_rect(800.0, 599.0, 1280.0, 720.0), full_rect(800.0, 601.0, 1280.0, 720.0));
        assert!((a.2 - b.2).abs() < 5.0);
    }

    #[test]
    fn finer_tier() {
        // 6 つ目（超極小）の箱は時刻が延び、雪崩では 4 段目。席は極小と同じ（GDR-ANIM-012）
        let grp = vec![0, 1, 2, 3, 4, 5, 5];
        let p = plan(&grp, Some(&[0.5; 7]));
        assert_eq!(p.av.as_ref().unwrap().tiers.iter().map(|t| t.0).collect::<Vec<_>>(), vec![2, 3, 4, 5]);
        assert_eq!((seat(4), seat(5)), (4, 4));
        let s = scenes(&grp, PAUSE, false);
        assert!(s.iter().any(|x| x.name.starts_with("箱 6（超極小")));
        assert_eq!((s.last().unwrap().end * FPS).ceil() as usize, frames(&grp, PAUSE, false));
        assert!(frames(&grp, PAUSE, false) > frames(&grp[..5], PAUSE, false));
        // 超極小は図形が 3000 を超えるときだけ。極小のうち 0.01% 未満だけが移る
        assert_eq!([0.02, 0.005].map(|p| fine_group(p, false)), [4, 4]);
        assert_eq!([0.02, 0.005, 0.05].map(|p| fine_group(p, true)), [4, 5, 3]);
        // 超極小だけが残る絵でも雪崩になる
        assert_eq!(plan(&[0, 5, 5], Some(&[0.5; 3])).av.unwrap().g, 5);
    }

    #[test]
    fn title_layouts() {
        // 題: 縦長は帯の分だけ絵が下がって画面に収まる・横長は配置が同じで上下の余白に置く（GDR-ANIM-015）
        let (a, b) = (layout(445, 800, false, false), layout(445, 800, false, true));
        assert!(b.oy >= a.oy + TITLE_BAND - 1e-9 && b.ly + LH as f64 <= b.by0 && b.ph < a.ph);
        let (c, d) = (layout(800, 448, true, false), layout(800, 448, true, true));
        assert_eq!((c.ox, c.oy, c.pw, c.ph), (d.ox, d.oy, d.pw, d.ph));
        let t = ("何の絵でしょう？".to_string(), Some("当ててみて".to_string()));
        let v = title_places(&d, true, &t);
        assert_eq!(v.len(), 2);
        assert!(v[0].1 + v[0].3 <= d.oy as usize && v[1].1 >= (d.oy + d.ph) as usize);
        let v = title_places(&b, false, &t);
        assert_eq!(v.len(), 1);
        assert!(v[0].4.contains("　") && v[0].1 + v[0].3 <= b.oy as usize);
        // 横長で縦に長い絵は余白が狭く、2 行とも出さない。片方が空の行は出さない
        assert!(title_places(&layout(600, 600, true, true), true, &t).is_empty());
        assert_eq!(title_places(&d, true, &(String::new(), Some("下".into()))).len(), 1);
        assert_eq!(title_places(&b, false, &(String::new(), Some("下".into())))[0].4, "下");
    }

    #[test]
    fn layouts() {
        // 横長・縦長とも、絵・ラベル・箱が画面に収まり、横長の絵は左の枠・箱は右の列（GDR-ANIM-010）
        for &(w, h) in &[(800, 448), (448, 800), (600, 600)] {
            for land in [false, true] {
                let l = layout(w, h, land, false);
                let (sw, sh) = (l.dim.0 as f64, l.dim.1 as f64);
                assert!(l.ox >= 0.0 && l.oy >= 0.0 && l.ox + l.pw <= sw && l.oy + l.ph <= sh);
                assert!(l.bx0 < l.bx1 && l.by0 < l.by1 && l.bx1 <= sw && l.by1 <= sh && l.ly >= 0.0);
                assert!(l.tx + l.tw as f64 <= sw);
                if land {
                    assert_eq!(l.dim, (1280, 720));
                    assert!(l.ox + l.pw <= l.bx0);
                } else {
                    assert_eq!(l.dim, (W, H));
                    assert!(l.oy + l.ph <= l.ly);
                }
            }
        }
    }

    #[test]
    fn polygons() {
        use crate::fit::Ellipse;
        let e = Geom::Ellipse(Ellipse { x: 10.0, y: 5.0, rx: 4.0, ry: 2.0, a: 0.0 });
        let p = polygon(&e);
        assert_eq!(p.len(), 24);
        assert!((area(&p) - PI * 8.0).abs() < 1.0);
        let t = Geom::Tri([(0.0, 0.0), (4.0, 0.0), (0.0, 3.0)]);
        assert_eq!(area(&polygon(&t)), 6.0);
    }

    #[test]
    fn fill_nonzero_leaves_holes() {
        // 外 2..18・穴 7..13（逆向き）。穴の真ん中は塗らず、輪の中は塗る
        let mut buf = vec![0.0; 20 * 20 * 3];
        let outer = vec![(2.0, 2.0), (18.0, 2.0), (18.0, 18.0), (2.0, 18.0)];
        let hole = vec![(7.0, 7.0), (7.0, 13.0), (13.0, 13.0), (13.0, 7.0)];
        fill_nonzero(&mut buf, (20, 20), &[outer, hole], [255.0; 3], 1.0, None, 1.0);
        let at = |x: usize, y: usize| buf[(y * 20 + x) * 3];
        assert_eq!(at(10, 10), 0.0);
        assert_eq!(at(4, 10), 255.0);
        assert_eq!(at(0, 0), 0.0);
    }

    #[test]
    fn stretch_maps_both_ways() {
        // 10〜11 秒を 3 秒に延ばし、11 秒で 1 秒止める
        let st = Stretch { segs: vec![(10.0, 11.0, 10.0, 13.0), (11.0, 11.0, 13.0, 14.0)] };
        assert_eq!(st.extra(), 3.0);
        assert_eq!(st.to_video(5.0), 5.0);
        assert!((st.to_video(10.5) - 11.5).abs() < 1e-12);
        assert_eq!(st.to_video(12.0), 15.0);
        assert!((st.to_real(11.5) - 10.5).abs() < 1e-12);
        assert_eq!(st.to_real(13.5), 11.0);
        assert_eq!(st.to_real(15.0), 12.0);
    }
}
