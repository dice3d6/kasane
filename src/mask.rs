//! 描く範囲と穴（多角形か白黒の絵）、穴の埋め方。
//! 多角形のファイルは 1 行に 1 つ、元の画像の座標で `x y x y …`（空白区切り）。
//! 絵は元の絵と同じ大きさで、明るさが半分以上の画素を内側とする（GDR-LAYER-002）。

pub type Poly = Vec<(f64, f64)>;

/// 範囲か穴。座標は元の絵のもの
pub enum Area {
    Polys(Vec<Poly>),
    Bits { w: usize, h: usize, bits: Vec<bool> },
}

impl Area {
    /// 多角形のファイルか絵かを中身で見分けて読む。絵は元の絵（ow × oh）と同じ大きさでなければ止める
    pub fn read(path: &str, ow: usize, oh: usize) -> Result<Area, String> {
        let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        if is_polygon_text(&b) {
            return Ok(Area::Polys(read_polys(path)?));
        }
        let im = crate::bmp::load(path)?;
        if (im.w, im.h) != (ow, oh) {
            return Err(format!("{path}: 範囲の絵は元の絵と同じ大きさ（{ow}×{oh}）にしてください（今は {}×{}）", im.w, im.h));
        }
        let bits = im.px.iter().map(|p| 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2] >= 127.5).collect();
        Ok(Area::Bits { w: im.w, h: im.h, bits })
    }

    /// 元の絵の座標 (x, y) が内側か
    pub fn contains(&self, x: f64, y: f64) -> bool {
        match self {
            Area::Polys(ps) => inside(ps, x, y),
            Area::Bits { w, h, bits } => {
                if x < 0.0 || y < 0.0 {
                    return false;
                }
                let (xi, yi) = (x as usize, y as usize);
                xi < *w && yi < *h && bits[yi * w + xi]
            }
        }
    }
}

/// 文字として読めて、最初の空でない行が数字・符号・小数点・`#` で始まれば多角形のファイル
fn is_polygon_text(b: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(b) else { return false };
    match s.lines().map(str::trim).find(|l| !l.is_empty()) {
        Some(l) => l.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.' || c == '#'),
        None => true,
    }
}

/// 評価の mask を、行ごとの連なりの `<path>` の d にする（絵の範囲の切り抜き。GDR-LAYER-002）
pub fn runs_path(m: &[bool], w: usize, h: usize) -> String {
    let mut d = String::new();
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if !m[y * w + x] {
                x += 1;
                continue;
            }
            let x0 = x;
            while x < w && m[y * w + x] {
                x += 1;
            }
            d.push_str(&format!("M{x0} {y}h{}v1h-{}z", x - x0, x - x0));
        }
    }
    d
}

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
    fn tells_polygons_from_images() {
        assert!(is_polygon_text(b"# head\n10 20 30 40 50 60\n"));
        assert!(is_polygon_text(b"\n  -1.5,2 3 4 5 6\n"));
        assert!(!is_polygon_text(b"BM\x00\x01"));
        assert!(!is_polygon_text(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn image_area_matches_polygon() {
        // 同じ長方形を多角形と白黒の絵で渡すと、画素の中心での判定が一致する
        let (w, h) = (20, 12);
        let poly = Area::Polys(vec![vec![(4.0, 3.0), (15.0, 3.0), (15.0, 9.0), (4.0, 9.0)]]);
        let px: Vec<[u8; 3]> = (0..w * h).map(|i| if (4..15).contains(&(i % w)) && (3..9).contains(&(i / w)) { [255; 3] } else { [0; 3] }).collect();
        let dir = std::env::temp_dir().join(format!("kasane-mask-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("m.bmp");
        std::fs::write(&f, crate::bmp::encode(w, h as i32, &px)).unwrap();
        let img = Area::read(f.to_str().unwrap(), w, h).unwrap();
        for y in 0..h {
            for x in 0..w {
                let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                assert_eq!(poly.contains(cx, cy), img.contains(cx, cy), "{x} {y}");
            }
        }
        assert!(Area::read(f.to_str().unwrap(), w + 1, h).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn runs_path_covers_mask() {
        let m = [false, true, true, false, true, true, true, false];
        assert_eq!(runs_path(&m, 4, 2), "M1 0h2v1h-2zM0 1h3v1h-3z");
    }

    #[test]
    fn horizontal_fill_blends() {
        // 1 行 3 画素。真ん中が穴、左が黒・右が白 → 灰色
        let mut t = vec![0.0, 0.0, 0.0, 9.0, 9.0, 9.0, 200.0, 200.0, 200.0];
        fill_holes(&mut t, &[false, true, false], 3, 1, Fill::Horizontal, [0.0; 3]);
        assert_eq!(&t[3..6], &[100.0, 100.0, 100.0]);
    }
}
