/// 半透明で重ねる
#[inline]
pub fn blend(buf: &mut [u8], o: usize, col: [f64; 3], a: f64) {
    for k in 0..3 {
        let v = buf[o + k] as f64;
        buf[o + k] = (v + (col[k] - v) * a).round().clamp(0.0, 255.0) as u8;
    }
}

/// 光を足す（白を超えない）
#[inline]
pub fn add(buf: &mut [u8], o: usize, col: [f64; 3], a: f64) {
    for k in 0..3 {
        let v = buf[o + k] as f64;
        buf[o + k] = (v + col[k] * a).round().clamp(0.0, 255.0) as u8;
    }
}

fn bounds(w: usize, h: usize, cx: f64, cy: f64, r: f64) -> Option<(usize, usize, usize, usize)> {
    if cx + r < 0.0 || cx - r > w as f64 || cy + r < 0.0 || cy - r > h as f64 || w == 0 || h == 0 {
        return None;
    }
    Some(((cx - r).max(0.0) as usize, (cx + r).min(w as f64 - 1.0) as usize, (cy - r).max(0.0) as usize, (cy + r).min(h as f64 - 1.0) as usize))
}

/// 回した楕円（2×2 の標本で縁をならす。半透明）
pub fn ellipse(buf: &mut [u8], w: usize, h: usize, (sx, sy, rx, ry, rot, al): (f64, f64, f64, f64, f64, f64), col: [f64; 3]) {
    let rmax = rx.max(ry) + 1.0;
    if sx + rmax < 0.0 || sx - rmax > w as f64 || sy + rmax < 0.0 || sy - rmax > h as f64 || al <= 0.0 || rx < 0.3 || ry < 0.3 {
        return;
    }
    let (c, s) = (rot.to_radians().cos(), rot.to_radians().sin());
    let (x0, x1) = ((sx - rmax).max(0.0) as usize, (sx + rmax).min(w as f64 - 1.0) as usize);
    let (y0, y1) = ((sy - rmax).max(0.0) as usize, (sy + rmax).min(h as f64 - 1.0) as usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let mut cov = 0.0;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (dx, dy) = (x as f64 + ox - sx, y as f64 + oy - sy);
                let (a, b) = ((dx * c + dy * s) / rx, (-dx * s + dy * c) / ry);
                if a * a + b * b <= 1.0 {
                    cov += 0.25;
                }
            }
            if cov > 0.0 {
                blend(buf, (y * w + x) * 3, col, al * cov);
            }
        }
    }
}

/// 回した長方形（半分の幅 hw・高さ hh。2×2 の標本。半透明）
pub fn rect(buf: &mut [u8], w: usize, h: usize, (sx, sy, hw, hh, rot, al): (f64, f64, f64, f64, f64, f64), col: [f64; 3]) {
    if al <= 0.0 || hw < 0.2 || hh < 0.2 {
        return;
    }
    let Some((x0, x1, y0, y1)) = bounds(w, h, sx, sy, hw.hypot(hh) + 1.0) else { return };
    let (c, s) = (rot.to_radians().cos(), rot.to_radians().sin());
    for y in y0..=y1 {
        for x in x0..=x1 {
            let mut cov = 0.0;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (dx, dy) = (x as f64 + ox - sx, y as f64 + oy - sy);
                if (dx * c + dy * s).abs() <= hw && (-dx * s + dy * c).abs() <= hh {
                    cov += 0.25;
                }
            }
            if cov > 0.0 {
                blend(buf, (y * w + x) * 3, col, al * cov);
            }
        }
    }
}

/// 縁をぼかした丸（半径の外側 soft の割合で 0 へ）。add なら光を足す
pub fn disc(buf: &mut [u8], w: usize, h: usize, cx: f64, cy: f64, r: f64, soft: f64, col: [f64; 3], al: f64, add_: bool) {
    if al <= 0.0 || r <= 0.0 {
        return;
    }
    let Some((x0, x1, y0, y1)) = bounds(w, h, cx, cy, r + 1.0) else { return };
    let edge = (soft * r).max(0.8);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
            let c = ((r - d) / edge).clamp(0.0, 1.0);
            if c > 0.0 {
                let o = (y * w + x) * 3;
                if add_ {
                    add(buf, o, col, al * c);
                } else {
                    blend(buf, o, col, al * c);
                }
            }
        }
    }
}

/// 光のにじみ（ガウス。半径 r の 3 倍まで。光を足す）
pub fn glow(buf: &mut [u8], w: usize, h: usize, cx: f64, cy: f64, r: f64, col: [f64; 3], al: f64) {
    if al <= 0.003 || r <= 0.0 {
        return;
    }
    let Some((x0, x1, y0, y1)) = bounds(w, h, cx, cy, 3.0 * r) else { return };
    let k = 1.0 / (r * r);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d2 = (x as f64 + 0.5 - cx).powi(2) + (y as f64 + 0.5 - cy).powi(2);
            let v = al * (-d2 * k).exp();
            if v > 0.004 {
                add(buf, (y * w + x) * 3, col, v);
            }
        }
    }
}

/// 線（尾 (x0, y0) から頭 (x1, y1)。半分の太さ hw。濃さは尾 a0 から頭 a1 へ）。add なら光を足す
pub fn streak(buf: &mut [u8], w: usize, h: usize, (x0, y0): (f64, f64), (x1, y1): (f64, f64), hw: f64, col: [f64; 3], (a0, a1): (f64, f64), add_: bool) {
    if a0 <= 0.0 && a1 <= 0.0 {
        return;
    }
    let (dx, dy) = (x1 - x0, y1 - y0);
    let l2 = dx * dx + dy * dy;
    let pad = hw + 1.0;
    let (bx0, bx1) = (x0.min(x1) - pad, x0.max(x1) + pad);
    let (by0, by1) = (y0.min(y1) - pad, y0.max(y1) + pad);
    if bx1 < 0.0 || by1 < 0.0 || bx0 > w as f64 || by0 > h as f64 || w == 0 || h == 0 {
        return;
    }
    let (ix0, ix1) = (bx0.max(0.0) as usize, bx1.min(w as f64 - 1.0) as usize);
    let (iy0, iy1) = (by0.max(0.0) as usize, by1.min(h as f64 - 1.0) as usize);
    for y in iy0..=iy1 {
        for x in ix0..=ix1 {
            let (px, py) = (x as f64 + 0.5 - x0, y as f64 + 0.5 - y0);
            let t = if l2 > 0.0 { ((px * dx + py * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let d = (px - t * dx).hypot(py - t * dy);
            let c = (hw + 0.5 - d).clamp(0.0, 1.0);
            if c > 0.0 {
                let a = c * (a0 + (a1 - a0) * t);
                let o = (y * w + x) * 3;
                if add_ {
                    add(buf, o, col, a);
                } else {
                    blend(buf, o, col, a);
                }
            }
        }
    }
}
