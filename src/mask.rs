//! 描く範囲と穴（多角形）、穴の埋め方。
//! 多角形のファイルは 1 行に 1 つ、元の画像の座標で `x y x y …`（空白区切り）。

pub type Poly = Vec<(f64, f64)>;

pub fn read_polys(path: &str) -> Result<Vec<Poly>, String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut out = Vec::new();
    for (i, l) in s.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let v: Result<Vec<f64>, _> = l.split([' ', '\t', ',']).filter(|t| !t.is_empty()).map(str::parse).collect();
        let v = v.map_err(|e| format!("{path}:{}: {e}", i + 1))?;
        if v.len() < 6 || v.len() % 2 != 0 {
            return Err(format!("{path}:{}: 点は 3 つ以上、x y の組で書きます", i + 1));
        }
        out.push(v.chunks(2).map(|c| (c[0], c[1])).collect());
    }
    Ok(out)
}

/// どれかの多角形の内側か（偶奇規則）
pub fn inside(ps: &[Poly], x: f64, y: f64) -> bool {
    ps.iter().any(|p| {
        let mut c = false;
        let n = p.len();
        for i in 0..n {
            let (xi, yi) = p[i];
            let (xj, yj) = p[(i + n - 1) % n];
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                c = !c;
            }
        }
        c
    })
}

/// 穴を半径 r 画素だけ広げる（輪郭の外に残る線の色を引き伸ばさないため）
pub fn dilate(m: &[bool], w: usize, h: usize, r: i64) -> Vec<bool> {
    if r <= 0 {
        return m.to_vec();
    }
    (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            (-r..=r).any(|dy| {
                (-r..=r).any(|dx| {
                    let (xx, yy) = (x + dx, y + dy);
                    dx * dx + dy * dy <= r * r && xx >= 0 && yy >= 0 && xx < w as i64 && yy < h as i64 && m[yy as usize * w + xx as usize]
                })
            })
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    /// 左右の穴でない画素を、距離で混ぜる（背景向き）
    Horizontal,
    /// 下の穴でない画素を写す（首など、下から伸びるもの向き）
    Vertical,
}

/// 穴の画素を、まわりの色で埋める（tgt は RGB を並べたもの）
pub fn fill_holes(tgt: &mut [f64], hole: &[bool], w: usize, h: usize, dir: Fill, avg: [f64; 3]) {
    let orig = tgt.to_vec();
    let px = |i: usize| [orig[i * 3], orig[i * 3 + 1], orig[i * 3 + 2]];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !hole[i] {
                continue;
            }
            let col = match dir {
                Fill::Vertical => {
                    let mut yy = y;
                    while yy < h && hole[yy * w + x] {
                        yy += 1;
                    }
                    if yy < h { px(yy * w + x) } else { avg }
                }
                Fill::Horizontal => {
                    let mut l = x as i64;
                    while l >= 0 && hole[y * w + l as usize] {
                        l -= 1;
                    }
                    let mut r = x;
                    while r < w && hole[y * w + r] {
                        r += 1;
                    }
                    match (l >= 0, r < w) {
                        (true, true) => {
                            let (a, b) = (l as usize, r);
                            let t = (x - a) as f64 / (b - a) as f64;
                            let (pa, pb) = (px(y * w + a), px(y * w + b));
                            [0, 1, 2].map(|q| pa[q] * (1.0 - t) + pb[q] * t)
                        }
                        (true, false) => px(y * w + l as usize),
                        (false, true) => px(y * w + r),
                        _ => avg,
                    }
                }
            };
            tgt[i * 3..i * 3 + 3].copy_from_slice(&col);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_square() {
        let sq = vec![vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]];
        assert!(inside(&sq, 5.0, 5.0));
        assert!(!inside(&sq, 15.0, 5.0));
    }

    #[test]
    fn horizontal_fill_blends() {
        // 1 行 3 画素。真ん中が穴、左が黒・右が白 → 灰色
        let mut t = vec![0.0, 0.0, 0.0, 9.0, 9.0, 9.0, 200.0, 200.0, 200.0];
        fill_holes(&mut t, &[false, true, false], 3, 1, Fill::Horizontal, [0.0; 3]);
        assert_eq!(&t[3..6], &[100.0, 100.0, 100.0]);
    }
}
