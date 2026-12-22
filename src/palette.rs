//! 色のパレット（GDR-FIT-007）。絵から N 色を選ぶ（k-means）か、指定した色を読む。

use crate::rng::{mix, seed_for};

/// 選ぶ色の数の範囲（`--colors` と層の設定の `colors=`）
pub const COUNT: (usize, usize) = (2, 64);

/// `rrggbb,rrggbb,…`（`#` は付けても付けなくてもよい）を読む。2〜64 色。重なった色は 1 つにまとめる
pub fn parse(s: &str) -> Result<Vec<[f64; 3]>, String> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    for w in s.split(',') {
        let h = w.trim().trim_start_matches('#');
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("--palette の色は rrggbb（16 進 6 桁）をカンマで並べます: {w}"));
        }
        let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64;
        let c = [v(0), v(2), v(4)];
        if !out.contains(&c) {
            out.push(c);
        }
    }
    if !(2..=64).contains(&out.len()) {
        return Err(format!("--palette は 2〜64 色です（今は {} 色）", out.len()));
    }
    Ok(out)
}

/// パレットを `--palette` にそのまま渡せる形で書く
pub fn label(p: &[[f64; 3]]) -> String {
    p.iter().map(|c| format!("{:02x}{:02x}{:02x}", c[0] as u8, c[1] as u8, c[2] as u8)).collect::<Vec<_>>().join(",")
}

fn dist2(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum()
}

/// パレットの中で c にいちばん近い色
pub fn nearest(p: &[[f64; 3]], c: &[f64; 3]) -> [f64; 3] {
    *p.iter().min_by(|a, b| dist2(a, c).total_cmp(&dist2(b, c))).unwrap()
}

/// 絵（RGB を並べたもの。w×h）の描いてよい画素から n 色を選ぶ（k-means。初めの色は k-means++、20 回）。
/// 画素は縦横の格子で 2 万画素まで間引く。色は整数に丸め、重なった色は 1 つにまとめる
pub fn kmeans(px: &[f64], mask: &[bool], w: usize, h: usize, n: usize, seed: u64) -> Vec<[f64; 3]> {
    let step = ((w * h) as f64 / 20000.0).sqrt().ceil().max(1.0) as usize;
    let mut pts: Vec<[f64; 3]> = Vec::new();
    for y in (0..h).step_by(step) {
        for x in (0..w).step_by(step) {
            let i = y * w + x;
            if mask[i] {
                pts.push([px[i * 3], px[i * 3 + 1], px[i * 3 + 2]]);
            }
        }
    }
    if pts.is_empty() {
        return vec![[128.0; 3]];
    }
    // 乱数は図形の探索（n ≥ 1）と重ならない系列
    let mut z = seed_for(seed, 0, 0);
    let mut rnd = || {
        z = mix(z.wrapping_add(0x9E37_79B9_7F4A_7C15));
        crate::rng::to01(z)
    };
    let mut cs: Vec<[f64; 3]> = vec![pts[((rnd() * pts.len() as f64) as usize).min(pts.len() - 1)]];
    let mut d: Vec<f64> = pts.iter().map(|p| dist2(p, &cs[0])).collect();
    while cs.len() < n {
        let total: f64 = d.iter().sum();
        if total <= 0.0 {
            break;
        }
        let mut r = rnd() * total;
        let mut pick = pts.len() - 1;
        for (i, v) in d.iter().enumerate() {
            r -= v;
            if r <= 0.0 {
                pick = i;
                break;
            }
        }
        let c = pts[pick];
        cs.push(c);
        for (i, p) in pts.iter().enumerate() {
            d[i] = d[i].min(dist2(p, &c));
        }
    }
    for _ in 0..20 {
        let mut sum = vec![[0.0f64; 4]; cs.len()];
        for p in &pts {
            let j = (0..cs.len()).min_by(|&a, &b| dist2(p, &cs[a]).total_cmp(&dist2(p, &cs[b]))).unwrap();
            for k in 0..3 {
                sum[j][k] += p[k];
            }
            sum[j][3] += 1.0;
        }
        for (j, s) in sum.iter().enumerate() {
            if s[3] > 0.0 {
                cs[j] = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
            }
        }
    }
    let mut out: Vec<[f64; 3]> = Vec::new();
    for c in cs {
        let c = c.map(|v| v.round().clamp(0.0, 255.0));
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_palettes() {
        let p = parse("#ff0000,00ff00,FF0000, 0000ff").unwrap();
        assert_eq!(p, vec![[255.0, 0.0, 0.0], [0.0, 255.0, 0.0], [0.0, 0.0, 255.0]]);
        assert_eq!(label(&p), "ff0000,00ff00,0000ff");
        assert!(parse("ff0000").is_err());
        assert!(parse("ff000,00ff00").is_err());
        assert!(parse("gg0000,00ff00").is_err());
    }

    #[test]
    fn kmeans_finds_the_colors() {
        // 3 色の絵からは 3 色が出る。色の数より多く求めても重なりはまとまる
        let (w, h) = (60, 30);
        let cols = [[200.0, 30.0, 30.0], [20.0, 180.0, 40.0], [10.0, 10.0, 220.0]];
        let px: Vec<f64> = (0..w * h).flat_map(|i| cols[(i % w) / 20]).collect();
        let mut p = kmeans(&px, &vec![true; w * h], w, h, 3, 1);
        p.sort_by(|a, b| a[2].total_cmp(&b[2]));
        assert_eq!(p, vec![cols[0], cols[1], cols[2]]);
        assert_eq!(kmeans(&px, &vec![true; w * h], w, h, 8, 1).len(), 3);
        assert_eq!(nearest(&p, &[190.0, 50.0, 40.0]), cols[0]);
    }
}
