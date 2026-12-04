//! 画素の並びの計算（基盤のコードの層。絵の型 `bmp` のほかは知らない）: 大きさを変える（面積平均・双一次）・1 点の双一次・箱のぼかし・評価の大きさに縮める・真ん中を切り抜いて合わせる。
//! `src/movie.rs` と `src/cli/` から移した（GDR-DEV-015）

use crate::bmp::Image;

/// 箱のぼかし（横と縦に半径 r の平均。端は範囲の中だけ）
pub fn box_blur(px: &[f64], w: usize, h: usize, r: i64) -> Vec<f64> {
    let pass = |src: &[f64], horiz: bool| {
        let mut out = vec![0.0; src.len()];
        for y in 0..h {
            for x in 0..w {
                let mut s = [0.0; 3];
                let mut n = 0.0;
                for d in -r..=r {
                    let (xx, yy) = if horiz { (x as i64 + d, y as i64) } else { (x as i64, y as i64 + d) };
                    if xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h {
                        let i = (yy as usize * w + xx as usize) * 3;
                        for k in 0..3 {
                            s[k] += src[i + k];
                        }
                        n += 1.0;
                    }
                }
                for k in 0..3 {
                    out[(y * w + x) * 3 + k] = s[k] / n;
                }
            }
        }
        out
    };
    pass(&pass(px, true), false)
}

/// 写真を tw×th にする: 縮めるときは画素の重なりの割合で重みを付けた面積平均、広げるときは双一次（GDR-ANIM-013）
pub fn resample(px: &[f64], w: usize, h: usize, tw: usize, th: usize) -> Vec<f64> {
    let mut out = vec![0.0; tw * th * 3];
    let (kx, ky) = (w as f64 / tw as f64, h as f64 / th as f64);
    // 出力の 1 画素が覆う元の区間 [a, b) と、元の画素ごとの重み
    let spans = |n: usize, k: f64, lim: usize| -> Vec<Vec<(usize, f64)>> {
        (0..n)
            .map(|i| {
                let (a, b) = (i as f64 * k, ((i + 1) as f64 * k).min(lim as f64));
                (a.floor() as usize..(b.ceil() as usize).min(lim)).map(|q| (q, (b.min((q + 1) as f64) - a.max(q as f64)).max(0.0))).filter(|&(_, wt)| wt > 0.0).collect()
            })
            .collect()
    };
    if kx >= 1.0 && ky >= 1.0 {
        let (sx, sy) = (spans(tw, kx, w), spans(th, ky, h));
        for y in 0..th {
            for x in 0..tw {
                let o = (y * tw + x) * 3;
                let mut n = 0.0;
                for &(yy, wy) in &sy[y] {
                    for &(xx, wx) in &sx[x] {
                        let wt = wx * wy;
                        for c in 0..3 {
                            out[o + c] += px[(yy * w + xx) * 3 + c] * wt;
                        }
                        n += wt;
                    }
                }
                for c in 0..3 {
                    out[o + c] /= n;
                }
            }
        }
    } else {
        for y in 0..th {
            for x in 0..tw {
                let o = (y * tw + x) * 3;
                out[o..o + 3].copy_from_slice(&bilinear(px, w, h, (x as f64 + 0.5) * kx - 0.5, (y as f64 + 0.5) * ky - 0.5));
            }
        }
    }
    out
}

/// 双一次で読む（端は切り詰め）
pub fn bilinear(px: &[f64], w: usize, h: usize, u: f64, v: f64) -> [f64; 3] {
    let u = u.clamp(0.0, (w - 1) as f64);
    let v = v.clamp(0.0, (h - 1) as f64);
    let (x0, y0) = (u.floor() as usize, v.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (u - x0 as f64, v - y0 as f64);
    let at = |x: usize, y: usize, k: usize| px[(y * w + x) * 3 + k];
    [0, 1, 2].map(|k| {
        let a = at(x0, y0, k) * (1.0 - fx) + at(x1, y0, k) * fx;
        let b = at(x0, y1, k) * (1.0 - fx) + at(x1, y1, k) * fx;
        a * (1.0 - fy) + b * fy
    })
}

/// 絵を、縦横比 w:h に真ん中で切り抜き、w×h に縮める（面積平均。区切りは整数の画素に落とす。透明は見ない。`--morph` の B・`--effect-hole-to` の 2 枚目。GDR-ANIM-002）
pub fn fit_to(src: &Image, w: usize, h: usize) -> Vec<f64> {
    let (sw, sh) = (src.w as f64, src.h as f64);
    let (cw, ch) = if sw / sh > w as f64 / h as f64 { (sh * w as f64 / h as f64, sh) } else { (sw, sw * h as f64 / w as f64) };
    let (x0, y0) = ((sw - cw) / 2.0, (sh - ch) / 2.0);
    let span = |i: usize, n: usize, o: f64, c: f64, lim: usize| {
        let a = ((o + i as f64 * c / n as f64) as usize).min(lim - 1);
        (a, ((o + (i + 1) as f64 * c / n as f64) as usize).clamp(a + 1, lim))
    };
    let mut px = vec![0.0; w * h * 3];
    for y in 0..h {
        let (ya, yb) = span(y, h, y0, ch, src.h);
        for x in 0..w {
            let (xa, xb) = span(x, w, x0, cw, src.w);
            let (mut s, mut n) = ([0.0; 3], 0.0);
            for yy in ya..yb {
                for xx in xa..xb {
                    let p = src.px[yy * src.w + xx];
                    for c in 0..3 {
                        s[c] += p[c];
                    }
                    n += 1.0;
                }
            }
            for c in 0..3 {
                px[(y * w + x) * 3 + c] = s[c] / n;
            }
        }
    }
    px
}

/// 絵を評価の大きさに縮める（面積平均）
pub fn shrink(src: &Image, size: f64) -> (usize, usize, f64, Vec<f64>, Option<Vec<bool>>) {
    let k = size / (src.w.max(src.h) as f64);
    let (w, h) = (((src.w as f64 * k) as usize).max(1), ((src.h as f64 * k) as usize).max(1));
    let span = |i: usize, lim: usize| {
        let a = ((i as f64 / k) as usize).min(lim - 1);
        (a, (((i + 1) as f64 / k) as usize).clamp(a + 1, lim))
    };
    let mut px = vec![0.0; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            // 透明のある絵は、不透明な元の画素だけを平均する（なければ全部。GDR-IO-008）
            let ((ya, yb), (xa, xb)) = (span(y, src.h), span(x, src.w));
            let sum = |only: bool| {
                let (mut s, mut n) = ([0.0; 3], 0.0);
                for yy in ya..yb {
                    for xx in xa..xb {
                        if only && !src.opaque.as_ref().is_some_and(|o| o[yy * src.w + xx]) {
                            continue;
                        }
                        let p = src.px[yy * src.w + xx];
                        for c in 0..3 {
                            s[c] += p[c];
                        }
                        n += 1.0;
                    }
                }
                (s, n)
            };
            let (mut s, mut n) = if src.opaque.is_some() { sum(true) } else { ([0.0; 3], 0.0) };
            // 拡大するとき、範囲に不透明がなくても中心の元の画素が不透明なら、その色（輪郭を黒くしない）
            let c = ((((y as f64 + 0.5) / k) as usize).min(src.h - 1)) * src.w + (((x as f64 + 0.5) / k) as usize).min(src.w - 1);
            if n == 0.0 && src.opaque.as_ref().is_some_and(|o| o[c]) {
                (s, n) = (src.px[c], 1.0);
            }
            if n == 0.0 {
                (s, n) = sum(false);
            }
            for c in 0..3 {
                px[(y * w + x) * 3 + c] = s[c] / n;
            }
        }
    }
    let opaque = src.opaque.as_ref().map(|o| {
        (0..w * h)
            .map(|i| {
                let (cx, cy) = ((((i % w) as f64 + 0.5) / k) as usize, (((i / w) as f64 + 0.5) / k) as usize);
                o[cy.min(src.h - 1) * src.w + cx.min(src.w - 1)]
            })
            .collect()
    });
    (w, h, k, px, opaque)
}

/// 絵を、縦横比 w:h に真ん中で切り抜き、w×h へ伸び縮みさせる（`resample`。透明な所は白。`fit_to` と違い広げることもある。`--effect-under`。GDR-ANIM-031 の追記）
pub fn cover(src: &Image, w: usize, h: usize) -> Vec<f64> {
    let (sw, sh) = (src.w as f64, src.h as f64);
    let (cw, ch) = if sw / sh > w as f64 / h as f64 { ((sh * w as f64 / h as f64).round() as usize, src.h) } else { (src.w, (sw * h as f64 / w as f64).round() as usize) };
    let (cw, ch) = (cw.clamp(1, src.w), ch.clamp(1, src.h));
    let (x0, y0) = ((src.w - cw) / 2, (src.h - ch) / 2);
    let mut px = Vec::with_capacity(cw * ch * 3);
    for y in y0..y0 + ch {
        for x in x0..x0 + cw {
            let i = y * src.w + x;
            px.extend(if src.opaque.as_ref().is_some_and(|o| !o[i]) { [255.0; 3] } else { src.px[i] });
        }
    }
    if (cw, ch) == (w, h) { px } else { resample(&px, cw, ch, w, h) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples() {
        // 縮めるときは面積平均（2×2 → 1×1 は平均）、同じ大きさは変わらない（GDR-ANIM-013）
        let px = vec![0.0, 0.0, 0.0, 100.0, 100.0, 100.0, 50.0, 50.0, 50.0, 250.0, 250.0, 250.0];
        assert_eq!(resample(&px, 2, 2, 1, 1), vec![100.0; 3]);
        assert_eq!(resample(&px, 2, 2, 2, 2), px);
        // 比 1.5（3 → 2 画素）: 重なりの割合で重み（0,1 番目と 1,2 番目を半分ずつ）
        let row = vec![0.0, 0.0, 0.0, 30.0, 30.0, 30.0, 90.0, 90.0, 90.0];
        let r = resample(&row, 3, 1, 2, 1);
        assert!((r[0] - 10.0).abs() < 1e-9 && (r[3] - 70.0).abs() < 1e-9);
    }
}
