//! 部品箱の画素の道具と小さい計算（3 つの UI が共有する。塗る・貼る・寄せる・揺らす・メーターの文字の絵・緩め・乱数）。`src/parts.rs` から移した（GDR-DEV-011）

use super::*;

pub(super) fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

pub(super) fn ease_out(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

pub(super) fn rnd(i: usize, k: u64) -> f64 {
    crate::rng::to01(crate::rng::mix((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xD1B5_4A32_D192_ED03)))
}

pub(super) fn lum(c: [f64; 3]) -> f64 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// 色相（0〜1）。灰色は −1（先頭にまとめる）
pub(super) fn hue(c: [f64; 3]) -> f64 {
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
pub(super) fn cdist(a: [f64; 3], b: [f64; 3]) -> f64 {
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

/// 凸多角形を塗る（縁は辺までの距離でぼかす）。clip: 塗る範囲。out_a: 範囲の外に掛ける濃さ
pub(super) fn fill(buf: &mut [f64], (sw, sh): (usize, usize), p: &[(f64, f64)], col: [f64; 3], alpha: f64, clip: Option<(f64, f64, f64, f64)>, out_a: f64) {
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
pub(super) struct Outline {
    pub(super) convex: bool,
    pub(super) cs: Vec<Vec<(f64, f64)>>,
}

/// 部品を塗る（凸なら fill、数字は非零の巻き数で塗る）
pub(super) fn fill_shape(buf: &mut [f64], dim: (usize, usize), o: &Outline, col: [f64; 3], alpha: f64, clip: Option<(f64, f64, f64, f64)>, out_a: f64) {
    if o.convex {
        fill(buf, dim, &o.cs[0], col, alpha, clip, out_a);
    } else {
        fill_nonzero(buf, dim, &o.cs, col, alpha, clip, out_a);
    }
}

/// いくつもの輪郭で囲まれた所（非零の巻き数）を塗る。縁は画素を縦に 4 本の線に分け、線ごとの区間の重なりでぼかす
pub(super) fn fill_nonzero(buf: &mut [f64], (sw, sh): (usize, usize), cs: &[Vec<(f64, f64)>], col: [f64; 3], alpha: f64, clip: Option<(f64, f64, f64, f64)>, out_a: f64) {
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

pub(super) fn rect(buf: &mut [f64], d: (usize, usize), x0: f64, y0: f64, x1: f64, y1: f64, col: [f64; 3], a: f64) {
    fill(buf, d, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], col, a, None, 1.0);
}

/// RGBA の絵を、左上 (x0, y0) で重ねる（濃さ k）。画面の外の画素は飛ばす
pub(super) fn blit(buf: &mut [f64], (sw, sh): (usize, usize), o: &Overlay, ow: usize, x0: f64, y0: f64, k: f64) {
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
pub(super) fn shift(buf: &mut [f64], (sw, sh): (usize, usize), r: (f64, f64, f64, f64), dx: f64, dy: f64, bg: [f64; 3]) {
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
pub(super) fn shake_offset(h: &Hype, grp: &[usize], land_r: &[f64], tr: f64, amp0: f64) -> (f64, f64) {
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
pub(super) fn blit_scaled(buf: &mut [f64], (sw, sh): (usize, usize), o: &Overlay, ow: usize, cx: f64, cy: f64, k: f64, a: f64) {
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
pub(super) fn zoom(buf: &mut [f64], (sw, _): (usize, usize), r: (f64, f64, f64, f64), z: f64) {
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
            let c = crate::raster::bilinear(&src, w, h, u, v);
            let o = ((y0 + y) * sw + x0 + x) * 3;
            buf[o..o + 3].copy_from_slice(&c);
        }
    }
}

/// 色相（0〜1）の鮮やかな色（虹色の縁）
pub(super) fn rainbow(hh: f64) -> [f64; 3] {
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
pub(super) struct MeterChars {
    pub(super) map: std::collections::HashMap<char, (Overlay, usize)>,
    pub(super) h: usize,
}

impl MeterChars {
    pub(super) fn new(chars: impl Iterator<Item = char>, font: f64, rgb: [f64; 3]) -> Result<MeterChars, String> {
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

    pub(super) fn width(&self, s: &str) -> f64 {
        s.chars().filter_map(|c| self.map.get(&c)).map(|g| g.1 as f64).sum()
    }

    pub(super) fn draw(&self, buf: &mut [f64], dim: (usize, usize), s: &str, x: f64, y: f64, a: f64) {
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
pub(super) fn meter_text(fmt: &str, p: usize, n: usize, nn: usize) -> String {
    fmt.replace("{p}", &p.to_string()).replace("{n}", &n.to_string()).replace("{N}", &nn.to_string())
}
