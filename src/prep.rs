//! 下ごしらえ（GDR-FIT-013）: 描く前に、評価の大きさの目標の絵を加工する（作風の組の中だけで使う）。
//! 絵は RGB を並べたもの（長さ w*h*3、0〜255）。幅（σ など）は評価の大きさ（長い辺）に対する比で決める。

/// 下ごしらえの 1 段
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// 線を取り出す（XDoG）。黒い線を fg、白い地を bg の色に写す
    Lines { fg: [u8; 3], bg: [u8; 3] },
    /// 写真に線を焼き込む（写真 × 線の絵。漫画）
    Ink,
    /// 紙に寄せる（灰色 ÷ ぼかした灰色。白い紙に濃い所だけ残る。鉛筆）
    Paper,
    /// 明るさだけにする
    Gray,
    /// 明るさをセピアの色にする
    Sepia,
    /// ぼかす
    Blur,
    /// 彩度を強める（倍率）
    Vivid(f64),
    /// 色を残して紙に寄せる（色鉛筆。GDR-FIT-014）
    CPaper,
    /// 光る線（ネオン。暗い地に明るい色の線とにじみ。GDR-FIT-014）
    Neon,
    /// 升目ごとの平均の色で塗る（長い辺の升の数。ピクセルアート。GDR-FIT-015）
    Pixelate(usize),
}

/// 長い辺を cells 升に分けたときの升目の画素（整数。GDR-FIT-015）
pub fn cell(w: usize, h: usize, cells: usize) -> usize {
    ((w.max(h) as f64 / cells as f64).round() as usize).max(1)
}

/// ネオンの暗い地の色
pub const NEON_BG: [f64; 3] = [12.0, 12.0, 20.0];

fn luma(px: &[f64], i: usize) -> f64 {
    0.299 * px[i * 3] + 0.587 * px[i * 3 + 1] + 0.114 * px[i * 3 + 2]
}

/// 1 つの値の並び（w×h）をガウスでぼかす（縦横に分ける。端は端の値を延ばす）
pub fn blur1(v: &[f64], w: usize, h: usize, sigma: f64) -> Vec<f64> {
    let k = (3.0 * sigma).ceil().max(1.0) as i64;
    let ker: Vec<f64> = (-k..=k).map(|i| (-(i * i) as f64 / (2.0 * sigma * sigma)).exp()).collect();
    let t: f64 = ker.iter().sum();
    let ker: Vec<f64> = ker.iter().map(|v| v / t).collect();
    let mut a = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0.0;
            for (j, c) in ker.iter().enumerate() {
                let xx = (x as i64 + j as i64 - k).clamp(0, w as i64 - 1) as usize;
                s += c * v[y * w + xx];
            }
            a[y * w + x] = s;
        }
    }
    let mut b = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0.0;
            for (j, c) in ker.iter().enumerate() {
                let yy = (y as i64 + j as i64 - k).clamp(0, h as i64 - 1) as usize;
                s += c * a[yy * w + x];
            }
            b[y * w + x] = s;
        }
    }
    b
}

/// 線の絵（XDoG。0 = 線、255 = 地）。σ は長い辺 800 で 1.0（下の限り 0.6）
pub fn lines(px: &[f64], w: usize, h: usize) -> Vec<f64> {
    lines_k(px, w, h, 1.0)
}

/// σ を k 倍した線の絵（k が大きいほど太く少ない線）
pub fn lines_k(px: &[f64], w: usize, h: usize, k: f64) -> Vec<f64> {
    let sigma = (w.max(h) as f64 / 800.0).max(0.6) * k;
    // 明るさが 0〜255 のときの値（τ 0.98・ε −1・φ 0.5）
    let (tau, eps, phi) = (0.98, -1.0, 0.5);
    let xdog = |y: &[f64]| -> Vec<f64> {
        let (g1, g2) = (blur1(y, w, h, sigma), blur1(y, w, h, sigma * 1.6));
        (0..w * h)
            .map(|i| {
                let d = g1[i] - tau * g2[i];
                if d >= eps { 255.0 } else { (255.0 * (1.0 + (phi * (d - eps)).tanh())).clamp(0.0, 255.0) }
            })
            .collect()
    };
    // 明るさと、赤・緑・青のそれぞれで線を取り、いちばん濃い線を使う（明るさの近い色の境も線にする。GDR-FIT-013 の追記）
    let y: Vec<f64> = (0..w * h).map(|i| luma(px, i)).collect();
    let mut l = xdog(&y);
    for c in 0..3 {
        let ch: Vec<f64> = (0..w * h).map(|i| px[i * 3 + c]).collect();
        for (a, b) in l.iter_mut().zip(xdog(&ch)) {
            *a = a.min(b);
        }
    }
    l
}

/// 下ごしらえを順にかける
pub fn apply(px: &mut [f64], w: usize, h: usize, steps: &[Step]) {
    let scale = w.max(h) as f64 / 800.0;
    for st in steps {
        match *st {
            Step::Lines { fg, bg } => {
                let l = lines(px, w, h);
                for i in 0..w * h {
                    let t = l[i] / 255.0;
                    for c in 0..3 {
                        px[i * 3 + c] = fg[c] as f64 + (bg[c] as f64 - fg[c] as f64) * t;
                    }
                }
            }
            Step::Ink => {
                let l = lines(px, w, h);
                for i in 0..w * h {
                    for c in 0..3 {
                        px[i * 3 + c] *= l[i] / 255.0;
                    }
                }
            }
            Step::Paper => {
                let y: Vec<f64> = (0..w * h).map(|i| luma(px, i)).collect();
                let b = blur1(&y, w, h, (8.0 * scale).max(2.0));
                for i in 0..w * h {
                    let v = (255.0 * (y[i] + 1.0) / (b[i] + 1.0)).min(255.0);
                    px[i * 3..i * 3 + 3].copy_from_slice(&[v; 3]);
                }
            }
            Step::Gray => {
                for i in 0..w * h {
                    let v = luma(px, i);
                    px[i * 3..i * 3 + 3].copy_from_slice(&[v; 3]);
                }
            }
            Step::Sepia => {
                for i in 0..w * h {
                    let v = luma(px, i);
                    px[i * 3..i * 3 + 3].copy_from_slice(&[(v * 1.07 + 8.0).min(255.0), v * 0.87 + 4.0, v * 0.62]);
                }
            }
            Step::Blur => {
                let s = (3.0 * scale).max(1.0);
                for c in 0..3 {
                    let ch: Vec<f64> = (0..w * h).map(|i| px[i * 3 + c]).collect();
                    let b = blur1(&ch, w, h, s);
                    for i in 0..w * h {
                        px[i * 3 + c] = b[i];
                    }
                }
            }
            Step::CPaper => {
                // 濃さ d = 紙に寄せた濃さ + 0.35 ×（暗さ）。白い紙と、彩度を強めた元の色を d で混ぜる
                let y: Vec<f64> = (0..w * h).map(|i| luma(px, i)).collect();
                let b = blur1(&y, w, h, (8.0 * scale).max(2.0));
                for i in 0..w * h {
                    let paper = (255.0 * (y[i] + 1.0) / (b[i] + 1.0)).min(255.0);
                    let d = ((1.0 - paper / 255.0) + 0.35 * (1.0 - y[i] / 255.0)).min(1.0);
                    for c in 0..3 {
                        let v = (y[i] + (px[i * 3 + c] - y[i]) * 1.6).clamp(0.0, 255.0);
                        px[i * 3 + c] = 255.0 * (1.0 - d) + v * d;
                    }
                }
            }
            Step::Neon => {
                // 線は太く少なく（σ 2.6 倍）、弱い線（強さ 0.45 未満）は捨てる。にじみは広く強く（GDR-FIT-014 の追記）
                let l = lines_k(px, w, h, 2.6);
                let m: Vec<f64> = l.iter().map(|v| ((1.0 - v / 255.0 - 0.45) / 0.55).max(0.0)).collect();
                let g: Vec<f64> = blur1(&m, w, h, (8.0 * scale).max(1.5)).iter().map(|v| (3.0 * v).min(1.0)).collect();
                for i in 0..w * h {
                    let y = luma(px, i);
                    let v: Vec<f64> = (0..3).map(|c| (y + (px[i * 3 + c] - y) * 2.0).clamp(0.0, 255.0)).collect();
                    // 明るく鮮やかに。暗いときは白に寄せる（真っ黒でも 0 で割らない）
                    let mx = v.iter().cloned().fold(0.0, f64::max);
                    for c in 0..3 {
                        let col = (v[c] + 60.0) * 255.0 / (mx + 60.0);
                        let mid = (col + 255.0) / 2.0;
                        px[i * 3 + c] = (NEON_BG[c] + col * 0.7 * g[i] + mid * m[i]).min(255.0);
                    }
                }
            }
            Step::Pixelate(cells) => {
                let g = cell(w, h, cells);
                for by in (0..h).step_by(g) {
                    for bx in (0..w).step_by(g) {
                        let (x1, y1) = ((bx + g).min(w), (by + g).min(h));
                        let mut s = [0.0; 3];
                        for y in by..y1 {
                            for x in bx..x1 {
                                for c in 0..3 {
                                    s[c] += px[(y * w + x) * 3 + c];
                                }
                            }
                        }
                        let n = ((x1 - bx) * (y1 - by)) as f64;
                        for y in by..y1 {
                            for x in bx..x1 {
                                for c in 0..3 {
                                    px[(y * w + x) * 3 + c] = s[c] / n;
                                }
                            }
                        }
                    }
                }
            }
            Step::Vivid(k) => {
                for i in 0..w * h {
                    let v = luma(px, i);
                    for c in 0..3 {
                        px[i * 3 + c] = (v + (px[i * 3 + c] - v) * k).clamp(0.0, 255.0);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_on_edges_only() {
        // 左が黒・右が白の絵: 縁のそばに線（暗い値）が出て、平らな所は地（255）
        let (w, h) = (40, 10);
        let px: Vec<f64> = (0..w * h).flat_map(|i| [if i % w < 20 { 0.0 } else { 255.0 }; 3]).collect();
        let l = lines(&px, w, h);
        assert!((0..h).all(|y| l[y * w + 2] == 255.0 && l[y * w + 37] == 255.0));
        assert!((0..h).all(|y| (17..23).any(|x| l[y * w + x] < 128.0)));
        // 平らな絵には線が出ない
        let flat = vec![90.0; w * h * 3];
        assert!(lines(&flat, w, h).iter().all(|&v| v == 255.0));
    }

    #[test]
    fn lines_on_color_edges() {
        // 明るさが同じで色の違う境（赤と緑）にも線が出る
        let (w, h) = (40, 10);
        let (r, g) = ([200.0, 60.0, 60.0], [60.0, 128.0, 60.0]);
        let px: Vec<f64> = (0..w * h).flat_map(|i| if i % w < 20 { r } else { g }).collect();
        let l = lines(&px, w, h);
        assert!((0..h).all(|y| (17..23).any(|x| l[y * w + x] < 128.0)));
    }

    #[test]
    fn pencil_and_neon() {
        // 白い平らな絵: cpaper は白のまま。黒い平らな絵: neon は暗い地の色（0 で割らない）
        let mut wpx = vec![255.0; 20 * 20 * 3];
        apply(&mut wpx, 20, 20, &[Step::CPaper]);
        assert!(wpx.iter().all(|&v| (v - 255.0).abs() < 1e-6));
        let mut k = vec![0.0; 20 * 20 * 3];
        apply(&mut k, 20, 20, &[Step::Neon]);
        assert!(k.iter().all(|v| v.is_finite()));
        assert_eq!(&k[..3], &NEON_BG);
        // 暗い平らな色の面にも cpaper は色を乗せる（白のままにしない）
        let mut d = vec![40.0, 60.0, 160.0].repeat(20 * 20);
        apply(&mut d, 20, 20, &[Step::CPaper]);
        assert!(d[0] < 200.0 && d[2] > d[0]);
    }

    #[test]
    fn pixelate() {
        // 平らな絵は変わらない。升目の中は平均
        let mut f = vec![77.0; 10 * 6 * 3];
        apply(&mut f, 10, 6, &[Step::Pixelate(5)]);
        assert!(f.iter().all(|&v| v == 77.0));
        let mut p: Vec<f64> = (0..4 * 2).flat_map(|i| [(i % 4) as f64 * 10.0; 3]).collect();
        apply(&mut p, 4, 2, &[Step::Pixelate(2)]);
        assert_eq!(p[0], 5.0);
        assert_eq!(p[3 * 3], 25.0);
    }

    #[test]
    fn colors() {
        let mut p = vec![200.0, 100.0, 50.0];
        apply(&mut p, 1, 1, &[Step::Gray]);
        let y = 0.299 * 200.0 + 0.587 * 100.0 + 0.114 * 50.0;
        assert!(p.iter().all(|&v| (v - y).abs() < 1e-9));
        let mut s = vec![200.0, 100.0, 50.0];
        apply(&mut s, 1, 1, &[Step::Sepia]);
        assert!(s[0] > s[1] && s[1] > s[2]);
        let mut v = vec![150.0, 100.0, 100.0];
        apply(&mut v, 1, 1, &[Step::Vivid(2.0)]);
        assert!(v[0] > 150.0 && v[1] < 100.0);
        // 線の色と地の色: 平らな絵は地の色だけになる
        let mut f = vec![90.0; 30 * 30 * 3];
        apply(&mut f, 30, 30, &[Step::Lines { fg: [255, 255, 255], bg: [31, 78, 140] }]);
        assert_eq!(&f[..3], &[31.0, 78.0, 140.0]);
    }
}
