//! 黒い穴の黄金螺旋と区切りの格子（`--effect-hole-trail golden`・`spiral`）。`src/effect/hole.rs` から移した（GDR-DEV-013）

use super::*;

/// 黄金螺旋と黄金長方形の区切り（GDR-ANIM-042）
#[derive(Clone, Debug)]
pub struct Golden {
    /// 螺旋の折れ線（外の端から内へ）と、各点までの弧の長さ
    pub spiral: Vec<(f64, f64)>,
    pub len: Vec<f64>,
    /// 外の長方形の枠と区切りの線
    pub grid: Vec<((f64, f64), (f64, f64))>,
}

/// 黄金の比
pub const PHI: f64 = std::f64::consts::GOLDEN_RATIO;

impl Golden {
    /// 横 φ・縦 1 の長方形から、正方形を 左 → 上 → 右 → 下 の順に n 枚切り取り、各正方形に 4 分の 1 円の弧を描く。
    /// 40 回切って残る長方形の中心（目）を原点にする。mirror で上下を返す（左 → 下 → 右 → 上）
    pub fn new(n: usize, mirror: bool) -> Golden {
        let (mut x, mut y, mut w, mut h) = (0.0f64, 0.0f64, PHI, 1.0f64);
        let mut spiral: Vec<(f64, f64)> = Vec::new();
        let mut grid = vec![((0.0, 0.0), (PHI, 0.0)), ((PHI, 0.0), (PHI, 1.0)), ((PHI, 1.0), (0.0, 1.0)), ((0.0, 1.0), (0.0, 0.0))];
        let mut eye = (0.0, 0.0);
        for k in 0..40 {
            let (c, a, b, line, next) = match k % 4 {
                0 => {
                    let s = h;
                    ((x + s, y + s), (x, y + s), (x + s, y), ((x + s, y), (x + s, y + h)), (x + s, y, w - s, h))
                }
                1 => {
                    let s = w;
                    ((x, y + s), (x, y), (x + s, y + s), ((x, y + s), (x + w, y + s)), (x, y + s, w, h - s))
                }
                2 => {
                    let s = h;
                    ((x + w - s, y), (x + w, y), (x + w - s, y + s), ((x + w - s, y), (x + w - s, y + h)), (x, y, w - s, h))
                }
                _ => {
                    let s = w;
                    ((x + s, y + h - s), (x + s, y + h), (x, y + h - s), ((x, y + h - s), (x + w, y + h - s)), (x, y, w, h - s))
                }
            };
            if k < n {
                let r = (a.0 - c.0).hypot(a.1 - c.1);
                let a0 = (a.1 - c.1).atan2(a.0 - c.0);
                let mut d = (b.1 - c.1).atan2(b.0 - c.0) - a0;
                while d > std::f64::consts::PI {
                    d -= TAU;
                }
                while d < -std::f64::consts::PI {
                    d += TAU;
                }
                for j in (if spiral.is_empty() { 0 } else { 1 })..=24 {
                    let th = a0 + d * j as f64 / 24.0;
                    spiral.push((c.0 + r * th.cos(), c.1 + r * th.sin()));
                }
                if k + 1 < n {
                    grid.push(line);
                }
            }
            (x, y, w, h) = next;
            eye = (x + w / 2.0, y + h / 2.0);
        }
        let m = if mirror { -1.0 } else { 1.0 };
        let mv = |p: (f64, f64)| (p.0 - eye.0, m * (p.1 - eye.1));
        let spiral: Vec<(f64, f64)> = spiral.into_iter().map(mv).collect();
        let grid = grid.into_iter().map(|(a, b)| (mv(a), mv(b))).collect();
        let mut len = vec![0.0];
        for i in 1..spiral.len() {
            let (a, b) = (spiral[i - 1], spiral[i]);
            len.push(len[i - 1] + (b.0 - a.0).hypot(b.1 - a.1));
        }
        Golden { spiral, len, grid }
    }
}
