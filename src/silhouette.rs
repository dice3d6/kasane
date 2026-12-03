//! 画像の部品の形（シルエット。GDR-FIT-024）: RGBA の画像から形の白黒を作り、境目を閉じた折れ線（輪郭）にする。
//! 読み込み（Swift の層）も字形の表も知らない。純粋な関数だけ（テストで小さな白黒の絵から確かめる）

/// 形の白黒の作り方（`--digit-image-*`）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cfg {
    /// 形を作る大きさ（長い辺の画素。もとが小さければ広げない）
    pub size: usize,
    /// 閾値（0〜1。透明があれば不透明度、なければ明るさ）
    pub threshold: f64,
    /// 形を閾値の反対側にする
    pub invert: bool,
    /// 間引き（画素。0 なら一直線の点だけ除く）
    pub simplify: f64,
}

/// RGBA（上の行から）を長い辺 size に縮め（面積の平均）、形の白黒にする。
/// 透明があれば（α が 255 未満の画素と 0 でない画素の両方があるとき。GDR-IO-008 と同じ見方）不透明度が閾値以上の所、
/// なければ明るさ（0.299・0.587・0.114）が閾値より暗い所が形。invert で反対側。返すのは白黒と幅と高さ
pub fn mask(px: &[[u8; 4]], w: usize, h: usize, cfg: &Cfg) -> (Vec<bool>, usize, usize) {
    let alpha = px.iter().any(|p| p[3] < 255) && px.iter().any(|p| p[3] > 0);
    let k = (cfg.size as f64 / w.max(h) as f64).min(1.0);
    let (mw, mh) = (((w as f64 * k).round() as usize).max(1), ((h as f64 * k).round() as usize).max(1));
    let mut out = vec![false; mw * mh];
    for my in 0..mh {
        let (y0, y1) = (my * h / mh, ((my + 1) * h / mh).max(my * h / mh + 1));
        for mx in 0..mw {
            let (x0, x1) = (mx * w / mw, ((mx + 1) * w / mw).max(mx * w / mw + 1));
            let (mut s, mut n) = (0.0, 0.0f64);
            for y in y0..y1.min(h) {
                for p in &px[y * w + x0..y * w + x1.min(w)] {
                    s += if alpha { p[3] as f64 / 255.0 } else { (0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64) / 255.0 };
                    n += 1.0;
                }
            }
            let v = s / n.max(1.0);
            let on = if alpha { v >= cfg.threshold } else { v < cfg.threshold };
            out[my * mw + mx] = on != cfg.invert;
        }
    }
    (out, mw, mh)
}

/// 形の白黒の境目を閉じた折れ線にする（座標は画素の角。y は下向き）。形を右に見て（画面で時計回りに）たどるので、
/// 外の輪郭と穴の輪郭は逆向きになり、非零の巻き数で塗れば穴が抜ける。斜めに接する画素は離れた形としてたどる。
/// simplify（画素）で間引き、3 点未満・面積がほぼ 0 の輪郭は捨てる
pub fn trace(m: &[bool], w: usize, h: usize, simplify: f64) -> Vec<Vec<(f64, f64)>> {
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && m[y as usize * w + x as usize];
    // 辺（始まりの角 → 終わりの角）。角の番号は y * (w + 1) + x
    let id = |x: i64, y: i64| (y * (w as i64 + 1) + x) as usize;
    let mut from: std::collections::HashMap<usize, Vec<(i64, i64, i64, i64)>> = std::collections::HashMap::new();
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if !on(x, y) {
                continue;
            }
            let mut e = |a: (i64, i64), b: (i64, i64)| {
                from.entry(id(a.0, a.1)).or_default().push((a.0, a.1, b.0, b.1));
            };
            if !on(x, y - 1) {
                e((x, y), (x + 1, y));
            }
            if !on(x + 1, y) {
                e((x + 1, y), (x + 1, y + 1));
            }
            if !on(x, y + 1) {
                e((x + 1, y + 1), (x, y + 1));
            }
            if !on(x - 1, y) {
                e((x, y + 1), (x, y));
            }
        }
    }
    let mut out = Vec::new();
    let mut keys: Vec<usize> = from.keys().copied().collect();
    keys.sort_unstable();
    for k in keys {
        while let Some(first) = from.get_mut(&k).and_then(|v| v.pop()) {
            let mut pts = vec![(first.0, first.1)];
            let (mut cx, mut cy, mut dx, mut dy) = (first.2, first.3, first.2 - first.0, first.3 - first.1);
            while (cx, cy) != (first.0, first.1) {
                pts.push((cx, cy));
                let v = from.get_mut(&id(cx, cy)).expect("閉じていない境目");
                // 斜めに接する所では右に曲がる（画面で y が下向きのとき、向き (dx, dy) の右は (-dy, dx)）
                let i = if v.len() > 1 { v.iter().position(|e| (e.2 - e.0, e.3 - e.1) == (-dy, dx)).unwrap_or(0) } else { 0 };
                let e = v.swap_remove(i);
                (dx, dy) = (e.2 - e.0, e.3 - e.1);
                (cx, cy) = (e.2, e.3);
            }
            let c = simplify_loop(&pts.iter().map(|&(x, y)| (x as f64, y as f64)).collect::<Vec<_>>(), simplify);
            if c.len() >= 3 && area(&c).abs() > 0.25 {
                out.push(c);
            }
        }
    }
    out
}

/// 符号付きの面積（靴ひもの式）
pub fn area(c: &[(f64, f64)]) -> f64 {
    let n = c.len();
    (0..n).map(|i| c[i].0 * c[(i + 1) % n].1 - c[(i + 1) % n].0 * c[i].1).sum::<f64>() / 2.0
}

/// 閉じた折れ線を間引く: 一直線の点を除き、tol > 0 なら Douglas–Peucker（いちばん遠い 2 点で 2 つに割ってから）
fn simplify_loop(p: &[(f64, f64)], tol: f64) -> Vec<(f64, f64)> {
    let n = p.len();
    let straight: Vec<(f64, f64)> = (0..n)
        .filter(|&i| {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) != 0.0
        })
        .map(|i| p[i])
        .collect();
    if tol <= 0.0 || straight.len() < 4 {
        return straight;
    }
    let q = straight;
    let far = (1..q.len()).max_by(|&a, &b| d2(q[0], q[a]).total_cmp(&d2(q[0], q[b]))).unwrap();
    let mut keep = vec![false; q.len()];
    keep[0] = true;
    keep[far] = true;
    dp(&q, 0, far, tol, &mut keep);
    let mut tail: Vec<(f64, f64)> = q[far..].to_vec();
    tail.push(q[0]);
    let mut kt = vec![false; tail.len()];
    dp(&tail, 0, tail.len() - 1, tol, &mut kt);
    for (i, k) in kt.iter().enumerate().take(tail.len() - 1).skip(1) {
        if *k {
            keep[far + i] = true;
        }
    }
    q.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect()
}

fn d2(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

/// Douglas–Peucker（a と b の間で、線分 a–b からいちばん離れた点が tol を超えれば残して割る）
fn dp(p: &[(f64, f64)], a: usize, b: usize, tol: f64, keep: &mut [bool]) {
    if b <= a + 1 {
        return;
    }
    let (pa, pb) = (p[a], p[b]);
    let len = d2(pa, pb).sqrt();
    let dist = |q: (f64, f64)| if len == 0.0 { d2(q, pa).sqrt() } else { ((pb.0 - pa.0) * (pa.1 - q.1) - (pa.0 - q.0) * (pb.1 - pa.1)).abs() / len };
    let (i, d) = (a + 1..b).map(|i| (i, dist(p[i]))).fold((a, -1.0), |m, x| if x.1 > m.1 { x } else { m });
    if d > tol {
        keep[i] = true;
        dp(p, a, i, tol, keep);
        dp(p, i, b, tol, keep);
    }
}

/// 輪郭を外接の箱の真ん中を原点に、箱の高さを 2 に縮める（字形と同じ持ち方）。返すのは輪郭と箱の半分の幅。輪郭が無ければ None
pub fn normalize(cs: &[Vec<(f64, f64)>]) -> Option<(Vec<Vec<(f64, f64)>>, f64)> {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for &(x, y) in cs.iter().flatten() {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    let (bw, bh) = (b[2] - b[0], b[3] - b[1]);
    if cs.is_empty() || !(bw > 0.0 && bh > 0.0) {
        return None;
    }
    let (cx, cy, k) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, 2.0 / bh);
    let r3 = |v: f64| {
        let r = (v * 1000.0).round() / 1000.0;
        if r == 0.0 { 0.0 } else { r }
    };
    let out = cs.iter().map(|c| c.iter().map(|&(x, y)| (r3((x - cx) * k), r3((y - cy) * k))).collect()).collect();
    Some((out, r3(bw / bh)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(rows: &[&str]) -> (Vec<bool>, usize, usize) {
        let w = rows[0].len();
        (rows.iter().flat_map(|r| r.chars().map(|c| c == '#')).collect(), w, rows.len())
    }

    /// 四角は 4 点の 1 つの輪郭・穴は逆向き・斜めに接する画素は 2 つの形
    #[test]
    fn traces_square_hole_and_diagonal() {
        let (m, w, h) = grid(&["....", ".##.", ".##.", "...."]);
        let cs = trace(&m, w, h, 0.0);
        assert_eq!(cs.len(), 1);
        assert_eq!(cs[0].len(), 4);
        assert_eq!(area(&cs[0]).abs(), 4.0);
        let (m, w, h) = grid(&["###", "#.#", "###"]);
        let cs = trace(&m, w, h, 0.0);
        assert_eq!(cs.len(), 2);
        let a: Vec<f64> = cs.iter().map(|c| area(c)).collect();
        // 外（面積 9）と穴（面積 1）は向きが逆
        let mut abs: Vec<f64> = a.iter().map(|v| v.abs()).collect();
        abs.sort_by(f64::total_cmp);
        assert!(a[0] * a[1] < 0.0 && abs == vec![1.0, 9.0], "{a:?}");
        let (m, w, h) = grid(&["#.", ".#"]);
        assert_eq!(trace(&m, w, h, 0.0).len(), 2);
    }

    /// 間引き: 階段の斜めの辺が少ない点になる
    #[test]
    fn simplifies_staircase() {
        let rows: Vec<String> = (0..16).map(|y| (0..16).map(|x| if x <= y { '#' } else { '.' }).collect()).collect();
        let r: Vec<&str> = rows.iter().map(|s| s.as_str()).collect();
        let (m, w, h) = grid(&r);
        let raw = trace(&m, w, h, 0.0);
        let thin = trace(&m, w, h, 1.0);
        assert!(raw[0].len() > 20 && thin[0].len() <= 5, "{} {}", raw[0].len(), thin[0].len());
    }

    /// 白黒の作り方: 明るさ（暗い所が形）・透明（不透明度）・反転・縮め方
    #[test]
    fn masks_by_light_or_alpha() {
        let cfg = Cfg { size: 128, threshold: 0.5, invert: false, simplify: 1.0 };
        let px = [[0, 0, 0, 255], [255, 255, 255, 255]];
        assert_eq!(mask(&px, 2, 1, &cfg).0, vec![true, false]);
        assert_eq!(mask(&px, 2, 1, &Cfg { invert: true, ..cfg }).0, vec![false, true]);
        let px = [[255, 255, 255, 255], [0, 0, 0, 0]];
        assert_eq!(mask(&px, 2, 1, &cfg).0, vec![true, false]);
        let big = vec![[0u8, 0, 0, 255]; 400 * 200];
        let (m, w, h) = mask(&big, 400, 200, &cfg);
        assert_eq!((w, h, m.len()), (128, 64, 128 * 64));
        assert_eq!(mask(&big[..8], 4, 2, &cfg).1, 4);
    }

    #[test]
    fn normalizes_to_height_two() {
        let (c, hw) = normalize(&[vec![(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (0.0, 2.0)]]).unwrap();
        assert_eq!(hw, 2.0);
        assert_eq!(c[0], vec![(-2.0, -1.0), (2.0, -1.0), (2.0, 1.0), (-2.0, 1.0)]);
        assert!(normalize(&[]).is_none());
    }
}
