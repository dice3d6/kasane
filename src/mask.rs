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

/// 穴を半径 r 画素だけ広げる（輪郭の外に残る線の色を引き伸ばさないため）。時間は r に依らず画素の数に比例する:
/// 行の中でいちばん近い穴までの横の距離 g を求め、列ごとに上下 √(r² − g²) の区間を足し合わせる
pub fn dilate(m: &[bool], w: usize, h: usize, r: i64) -> Vec<bool> {
    if r <= 0 || !m.contains(&true) {
        return m.to_vec();
    }
    // これより遠い画素は絵の中に無い（桁違いの値で 2 乗があふれないようにも）
    let r = r.min((w + h) as i64);
    let far = (w + h) as i64 + 1;
    let mut g = vec![far; w * h];
    for (row, src) in g.chunks_mut(w).zip(m.chunks(w)) {
        let mut d = far;
        for (v, &hole) in row.iter_mut().zip(src) {
            d = if hole { 0 } else { (d + 1).min(far) };
            *v = d;
        }
        let mut d = far;
        for v in row.iter_mut().rev() {
            d = (*v).min(d + 1);
            *v = d;
        }
    }
    let mut out = vec![false; w * h];
    let mut diff = vec![0i32; h + 1];
    for x in 0..w {
        diff.fill(0);
        for y in 0..h {
            let d = g[y * w + x];
            if d <= r {
                let s = (r * r - d * d).isqrt() as usize;
                diff[y.saturating_sub(s)] += 1;
                diff[(y + s + 1).min(h)] -= 1;
            }
        }
        let mut c = 0;
        for y in 0..h {
            c += diff[y];
            out[y * w + x] = c > 0;
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    /// 左右から距離で混ぜる。端の色は端のまわりの小さな窓（縦 ±4・外へ 3 画素）の平均（背景向き。GDR-LAYER-004）
    Horizontal,
    /// 下の穴でない画素を写す（首など、下から伸びるもの向き）
    Vertical,
    /// 範囲の中で穴でない画素から、粗い段から細かい段へなめらかに埋める（押し上げと引き下ろし。GDR-LAYER-004）
    Smooth,
}

impl Fill {
    pub fn parse(v: &str) -> Option<Fill> {
        match v {
            "h" => Some(Fill::Horizontal),
            "v" => Some(Fill::Vertical),
            "s" => Some(Fill::Smooth),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Fill::Horizontal => "h",
            Fill::Vertical => "v",
            Fill::Smooth => "s",
        }
    }
}

/// 押し上げと引き下ろし: 範囲の中で穴でない画素を色の元にし、粗い段（重みは和を 1 で頭打ち）から埋める
fn push_pull(tgt: &mut [f64], hole: &[bool], region: &[bool], w: usize, h: usize, avg: [f64; 3]) {
    let mut levels: Vec<(usize, usize, Vec<f64>, Vec<f64>)> = Vec::new();
    let wt0: Vec<f64> = (0..w * h).map(|i| if region[i] && !hole[i] { 1.0 } else { 0.0 }).collect();
    levels.push((w, h, tgt.to_vec(), wt0));
    while levels.last().map(|l| l.0 > 1 || l.1 > 1).unwrap() {
        let (pw, ph, pc, pwt) = levels.last().unwrap();
        let (pw, ph) = (*pw, *ph);
        let (nw, nh) = (pw.div_ceil(2), ph.div_ceil(2));
        let mut col = vec![0.0; nw * nh * 3];
        let mut wt = vec![0.0; nw * nh];
        for y in 0..nh {
            for x in 0..nw {
                let (mut cs, mut ws) = ([0.0; 3], 0.0);
                for dy in 0..2 {
                    for dx in 0..2 {
                        let (xx, yy) = ((2 * x + dx).min(pw - 1), (2 * y + dy).min(ph - 1));
                        let j = yy * pw + xx;
                        let a = pwt[j];
                        for k in 0..3 {
                            cs[k] += pc[j * 3 + k] * a;
                        }
                        ws += a;
                    }
                }
                let i = y * nw + x;
                if ws > 0.0 {
                    for k in 0..3 {
                        col[i * 3 + k] = cs[k] / ws;
                    }
                }
                wt[i] = ws.min(1.0);
            }
        }
        levels.push((nw, nh, col, wt));
    }
    // いちばん粗い段: 色の元がなければ下地の平均
    if let Some(top) = levels.last_mut()
        && top.3[0] <= 0.0
    {
        top.2[..3].copy_from_slice(&avg);
        top.3[0] = 1.0;
    }
    for k in (0..levels.len() - 1).rev() {
        let (cw, ch, cc) = (levels[k + 1].0, levels[k + 1].1, levels[k + 1].2.clone());
        let (fw, fh, fc, fwt) = &mut levels[k];
        for y in 0..*fh {
            for x in 0..*fw {
                let i = y * *fw + x;
                let a = fwt[i];
                if a >= 1.0 {
                    continue;
                }
                let u = ((x as f64 + 0.5) / 2.0 - 0.5).clamp(0.0, (cw - 1) as f64);
                let v = ((y as f64 + 0.5) / 2.0 - 0.5).clamp(0.0, (ch - 1) as f64);
                let (x0, y0) = (u.floor() as usize, v.floor() as usize);
                let (x1, y1) = ((x0 + 1).min(cw - 1), (y0 + 1).min(ch - 1));
                let (tx, ty) = (u - x0 as f64, v - y0 as f64);
                for q in 0..3 {
                    let at = |xx: usize, yy: usize| cc[(yy * cw + xx) * 3 + q];
                    let c = (at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx) * (1.0 - ty) + (at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx) * ty;
                    fc[i * 3 + q] = fc[i * 3 + q] * a + c * (1.0 - a);
                }
                fwt[i] = 1.0;
            }
        }
    }
    let filled = &levels[0].2;
    for i in 0..w * h {
        if hole[i] {
            tgt[i * 3..i * 3 + 3].copy_from_slice(&filled[i * 3..i * 3 + 3]);
        }
    }
}

/// 穴の画素を、まわりの色で埋める（tgt は RGB を並べたもの）
/// region は描いてよい画素（`s` の色の元を範囲の中に限る）
pub fn fill_holes(tgt: &mut [f64], hole: &[bool], region: &[bool], w: usize, h: usize, dir: Fill, avg: [f64; 3]) {
    if dir == Fill::Smooth {
        push_pull(tgt, hole, region, w, h, avg);
        return;
    }
    let orig = tgt.to_vec();
    // 端の色: 端のまわりの窓（縦 ±4・外へ 3 画素）の穴でない画素の平均（行ごとの色のぶれを抑え、横の筋を弱める）
    let edge = |x: usize, y: usize, step: i64| -> [f64; 3] {
        let (mut s, mut n) = ([0.0f64; 3], 0.0f64);
        for dy in -4i64..=4 {
            for k in 0..3i64 {
                let (xx, yy) = (x as i64 + step * k, y as i64 + dy);
                if xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h && !hole[yy as usize * w + xx as usize] {
                    let j = (yy as usize * w + xx as usize) * 3;
                    for q in 0..3 {
                        s[q] += orig[j + q];
                    }
                    n += 1.0;
                }
            }
        }
        s.map(|v| v / n.max(1.0))
    };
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
                Fill::Smooth => unreachable!(),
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
                            let (pa, pb) = (edge(a, y, -1), edge(b, y, 1));
                            [0, 1, 2].map(|q| pa[q] * (1.0 - t) + pb[q] * t)
                        }
                        (true, false) => edge(l as usize, y, -1),
                        (false, true) => edge(r, y, 1),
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

    /// 穴を広げる計算が、円の中を総当たりで見るのと同じ（穴の無い行・絵より大きい半径・細い絵も）
    #[test]
    fn dilate_equals_brute_force() {
        let brute = |m: &[bool], w: usize, h: usize, r: i64| -> Vec<bool> {
            let hole = |x: i64, y: i64| (0..w * h).any(|j| m[j] && ((j % w) as i64 - x).pow(2) + ((j / w) as i64 - y).pow(2) <= r * r);
            (0..w * h).map(|i| if r <= 0 { m[i] } else { hole((i % w) as i64, (i / w) as i64) }).collect()
        };
        for (w, h) in [(1, 1), (1, 7), (7, 1), (2, 2), (5, 8), (13, 9), (19, 14)] {
            let mid = h / 2;
            let mut masks: Vec<Vec<bool>> = vec![vec![false; w * h], vec![true; w * h], (0..w * h).map(|i| i / w == mid).collect(), (0..w * h).map(|i| i / w != mid).collect()];
            masks.extend([0, w - 1, (h - 1) * w, w * h - 1, mid * w + w / 2].map(|c| (0..w * h).map(|i| i == c).collect::<Vec<bool>>()));
            masks.extend((0..8).map(|k| (0..w * h).map(|i| crate::rng::hash01(k, i as u64, 0) < 0.06 * (k + 1) as f64).collect::<Vec<bool>>()));
            for m in &masks {
                for r in (-1..=(w + h + 2) as i64).chain([1000, i64::MAX]) {
                    assert_eq!(dilate(m, w, h, r), brute(m, w, h, r.min(100_000)), "{w}x{h} r={r}");
                }
            }
        }
    }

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
    fn smooth_fill() {
        // 穴でない画素は変わらない・平らな絵の穴は同じ色・範囲の外の色は入らない・全部が穴なら平均・奇数の大きさ
        let (w, h) = (9, 7);
        let mut t: Vec<f64> = (0..w * h).flat_map(|i| if i % w < 6 { [50.0, 60.0, 70.0] } else { [250.0, 0.0, 0.0] }).collect();
        let orig = t.clone();
        let hole: Vec<bool> = (0..w * h).map(|i| (1..4).contains(&(i % w)) && (2..5).contains(&(i / w))).collect();
        let region: Vec<bool> = (0..w * h).map(|i| i % w < 6).collect();
        fill_holes(&mut t, &hole, &region, w, h, Fill::Smooth, [0.0; 3]);
        for i in 0..w * h {
            if hole[i] {
                for k in 0..3 {
                    assert!((t[i * 3 + k] - orig[k]).abs() < 1e-9, "{i}");
                }
            } else {
                assert_eq!(&t[i * 3..i * 3 + 3], &orig[i * 3..i * 3 + 3]);
            }
        }
        let mut t2 = vec![1.0; 5 * 3 * 3];
        fill_holes(&mut t2, &[true; 15], &[true; 15], 5, 3, Fill::Smooth, [7.0, 8.0, 9.0]);
        assert_eq!(&t2[..3], &[7.0, 8.0, 9.0]);
        assert_eq!(Fill::parse("s"), Some(Fill::Smooth));
        assert_eq!(Fill::parse(Fill::Horizontal.name()), Some(Fill::Horizontal));
    }

    #[test]
    fn horizontal_fill_blends() {
        // 1 行 3 画素。真ん中が穴、左が黒・右が白 → 灰色
        let mut t = vec![0.0, 0.0, 0.0, 9.0, 9.0, 9.0, 200.0, 200.0, 200.0];
        fill_holes(&mut t, &[false, true, false], &[true; 3], 3, 1, Fill::Horizontal, [0.0; 3]);
        assert_eq!(&t[3..6], &[100.0, 100.0, 100.0]);
    }

    #[test]
    fn horizontal_fill_smooths_rows() {
        // 端の画素が行ごとに 0 と 100 で入れ替わっても、窓の平均を取るので埋めた色の行どうしの差は小さい
        let (w, h) = (5, 12);
        let mut t: Vec<f64> = (0..w * h).flat_map(|i| { let v = if (i / w) % 2 == 0 { 0.0 } else { 100.0 }; [v; 3] }).collect();
        let hole: Vec<bool> = (0..w * h).map(|i| (1..4).contains(&(i % w))).collect();
        fill_holes(&mut t, &hole, &vec![true; w * h], w, h, Fill::Horizontal, [0.0; 3]);
        for y in 4..8 {
            let (a, b) = (t[(y * w + 2) * 3], t[((y + 1) * w + 2) * 3]);
            assert!((a - b).abs() < 20.0, "{y} {a} {b}");
        }
    }
}
