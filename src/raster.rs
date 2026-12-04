//! 画素の並びの計算（基盤のコードの層。絵の型 `bmp` のほかは知らない）: 大きさを変える（面積平均・双一次）・1 点の双一次・箱のぼかし。
//! `src/movie.rs` から移した（GDR-DEV-015）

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
