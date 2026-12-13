//! 動かす図形を色で選ぶ（`sway`・`motion` が分け合う。GDR-ANIM-027・047）。
//! 色の組ごとの許す差となだらかな縁で重みを出し、重みの大きい組に入れる。選ばれた図形の近くの図形にも重みを付ける

use super::seed_of;
use crate::fit::Shape;

/// 組の選び方
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub cols: Vec<[f64; 3]>,
    /// 許す差（RGB の距離）
    pub tol: f64,
    /// なだらかな縁（tol + soft まで、重みを 1 → 0 に）
    pub soft: f64,
    /// 一緒に動く近くの範囲（絵の長い辺の割合。0 で動かさない）
    pub near: f64,
}

/// 選び方の結果（図形ごと）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// 選ばない
    No,
    /// 色で選んだ（重み 1 は許す差の中・1 未満はなだらかな縁）
    Color,
    /// 近くの図形
    Near,
}

/// 図形 1 つの結果: 組（How::No なら意味なし）・重み・選び方
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub g: usize,
    pub wt: f64,
    pub how: How,
}

impl Pick {
    pub const NONE: Pick = Pick { g: usize::MAX, wt: 0.0, how: How::No };
    /// 動かすか
    pub fn moves(&self) -> bool {
        self.wt > 0.0
    }
}

/// 色の重み: 差 d が tol 以内なら 1、tol + soft までなら 1 → 0、それより遠ければ 0
pub fn color_weight(d: f64, tol: f64, soft: f64) -> f64 {
    if d <= tol {
        1.0
    } else if soft > 0.0 && d <= tol + soft {
        1.0 - (d - tol) / soft
    } else {
        0.0
    }
}

/// 図形を選ぶ。big は地を塗る図形とみなす大きさ（これ以上は選ばない。評価の座標の長さ）・wf は絵の長い辺。
/// inside(図形の中心 x, y) は全部の組の範囲、in_group(組, x, y) はその組の範囲
pub fn choose(shapes: &[Shape], rules: &[Rule], big: impl Fn(usize) -> f64, wf: f64, inside: impl Fn(f64, f64) -> bool, in_group: impl Fn(usize, f64, f64) -> bool) -> Vec<Pick> {
    let mut out: Vec<Pick> = shapes
        .iter()
        .map(|s| {
            let c = seed_of(s);
            if !inside(c.x, c.y) {
                return Pick::NONE;
            }
            // 重みの大きい組（同じなら近い組、それも同じなら先の組）
            let (mut best, mut bw, mut bd) = (usize::MAX, 0.0, f64::INFINITY);
            for (gi, r) in rules.iter().enumerate() {
                if c.size >= big(gi) || !in_group(gi, c.x, c.y) {
                    continue;
                }
                for col in &r.cols {
                    let d = (0..3).map(|k| (col[k] - s.color[k]).powi(2)).sum::<f64>().sqrt();
                    let w = color_weight(d, r.tol, r.soft);
                    if w > 0.0 && (w > bw || (w == bw && d < bd)) {
                        (best, bw, bd) = (gi, w, d);
                    }
                }
            }
            if best == usize::MAX { Pick::NONE } else { Pick { g: best, wt: bw, how: How::Color } }
        })
        .collect();
    // 指定の色の図形（重み 1）の近くの図形も、近いほど強く一緒に動かす（いちばん強く引く組に付く。色の重みより大きければ替える）
    let pts: Vec<Vec<(f64, f64, f64)>> = (0..rules.len())
        .map(|gi| {
            shapes
                .iter()
                .zip(&out)
                .filter(|(_, p)| p.g == gi && p.wt >= 1.0)
                .map(|(s, _)| {
                    let c = seed_of(s);
                    (c.x, c.y, c.size)
                })
                .collect()
        })
        .collect();
    for (s, p) in shapes.iter().zip(out.iter_mut()) {
        if p.wt >= 1.0 {
            continue;
        }
        let c = seed_of(s);
        for (gi, r) in rules.iter().enumerate() {
            let rr = r.near * wf;
            if rr <= 0.0 || c.size >= big(gi) {
                continue;
            }
            let d = pts[gi].iter().map(|&(x, y, r)| (c.x - x).hypot(c.y - y) - r).fold(f64::INFINITY, f64::min);
            let k = (1.0 - d.max(0.0) / rr).clamp(0.0, 1.0);
            let wt = k * k * (3.0 - 2.0 * k);
            if wt > p.wt {
                *p = Pick { g: gi, wt, how: How::Near };
            }
        }
    }
    out
}

/// 組ごとの数: [許す差の中（重み 1）・なだらかな縁・近くの図形]
pub fn counts(picks: &[Pick], groups: usize) -> Vec<[usize; 3]> {
    let mut v = vec![[0usize; 3]; groups];
    for p in picks.iter().filter(|p| p.moves()) {
        let k = match p.how {
            How::Color if p.wt >= 1.0 => 0,
            How::Color => 1,
            _ => 2,
        };
        v[p.g][k] += 1;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::super::tests::sh;
    use super::*;

    #[test]
    fn weights_and_groups() {
        assert_eq!(color_weight(10.0, 48.0, 0.0), 1.0);
        assert_eq!(color_weight(58.0, 48.0, 0.0), 0.0);
        assert!((color_weight(58.0, 48.0, 20.0) - 0.5).abs() < 1e-12);
        let red = [200.0, 40.0, 40.0];
        let shapes = vec![sh(10.0, 10.0, 2.0, red), sh(20.0, 10.0, 2.0, [230.0, 40.0, 40.0]), sh(30.0, 10.0, 2.0, [0.0, 0.0, 200.0])];
        // 組 A（赤・tol 10・soft 40）と組 B（明るい赤・tol 5）: 2 つ目は B の許す差の中なので B（重み 1 が A の縁に勝つ）
        let rules = vec![Rule { cols: vec![red], tol: 10.0, soft: 40.0, near: 0.0 }, Rule { cols: vec![[232.0, 40.0, 40.0]], tol: 5.0, soft: 0.0, near: 0.0 }];
        let p = choose(&shapes, &rules, |_| 100.0, 100.0, |_, _| true, |_, _, _| true);
        assert_eq!((p[0].g, p[0].wt), (0, 1.0));
        assert_eq!((p[1].g, p[1].wt), (1, 1.0));
        assert_eq!(p[2], Pick::NONE);
        // 組の範囲の外は選ばない
        let q = choose(&shapes, &rules, |_| 100.0, 100.0, |_, _| true, |g, x, _| g == 1 || x > 15.0);
        assert_eq!(q[0], Pick::NONE);
        assert_eq!(counts(&p, 2), vec![[1, 0, 0], [1, 0, 0]]);
    }
}
