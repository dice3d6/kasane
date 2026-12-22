//! 図形を 1 枚置くごとに、元の絵との差がいちばん減る楕円（位置・大きさ・向き）と色を探す。
//! 色は形が決まれば最小二乗で一意に決まるので、探すのは形だけ（乱択 60 個から山登り）。
//! 色と誤差の変化は、図形に覆われた割合で重みを付けた和から式で求める（GDR-FIT-005）。
//! 1 枚ごとの探索の数は固定し、スレッドは速さだけに効かせる（GDR-PERF-002）。
//! 図形の種類（楕円・三角形・長方形）は geom.rs。線の区間・乱択・山登りだけが種類ごとに違う（GDR-FIT-006）。

pub use crate::geom::{Ellipse, Geom, Kind, Kinds};
use crate::geom::{centroid, min_height};
use crate::order::Fixed;
use crate::rng::{Rng, mix, seed_for};
use std::f64::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub e: Geom,
    pub color: [f64; 3],
    /// 置いたときの二乗誤差の変化（負なら良くなる）
    pub delta: f64,
}

/// 探索の設定
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub alpha: f64,
    /// 最初に試す乱択の数
    pub tries: usize,
    /// 山登りで、続けて良くならなかったら止める回数
    pub patience: usize,
    /// 図形の種類（GDR-FIT-006）
    pub kinds: Kinds,
    /// 細さの下限: 楕円・長方形の半径、三角形の最小の高さ（GDR-FIT-003・GDR-FIT-006。パレットのときは上げる。GDR-FIT-007）
    pub min_r: f64,
    pub min_h: f64,
    /// 楕円・長方形の細長さ（長い半径 ÷ 短い半径）の下限。1 なら縛らない（筆のストローク風。GDR-FIT-008）
    pub elong: f64,
    /// 楕円・長方形の半径の上限（評価の画素。無限なら縛らない）と、円に縛るか（作風の組。GDR-FIT-013）
    pub cap: f64,
    pub circle: bool,
    /// 長方形を升目にそろえる格子（升目の画素。0 ならそろえない。GDR-FIT-015）
    pub grid: f64,
    /// 数字の大きさ（字の高さの半分）の下限と、傾けてよい幅（ラジアン。π 以上なら自由。GDR-FIT-016）
    pub digit_min: f64,
    pub tilt: f64,
    /// 文の字だけの大きさの下限・上限と傾けてよい幅（GDR-FIT-026。付けなければ数字の値と同じ。上限は無限なら縛らない）
    pub text_min: f64,
    pub text_max: f64,
    pub text_tilt: f64,
}

impl Default for Params {
    fn default() -> Self {
        Params { alpha: 0.5, tries: 60, patience: 120, kinds: Kinds::default(), min_r: MIN_R, min_h: MIN_H, elong: 1.0, cap: f64::INFINITY, circle: false, grid: 0.0, digit_min: 4.0, tilt: PI, text_min: 4.0, text_max: f64::INFINITY, text_tilt: PI }
    }
}

/// 図形を置いていく計画
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// 図形の数
    pub shapes: usize,
    /// 1 枚あたりの独立した探索の数（K）
    pub searches: usize,
    /// スレッドの数（結果には効かない）
    pub threads: usize,
    pub seed: u64,
    /// 最初の図形の最大の半径（評価の画素）
    pub max_r0: f64,
    /// 最大の半径の移り方の指数（GDR-FIT-003）
    pub pow: f64,
    /// 1 ラウンドで同時に探す数（M）（GDR-PERF-002）
    pub batch: usize,
    /// この番号より後の探索だけ種を替える（境目の番号・種。`--breathe` の描き直し。GDR-ANIM-054）
    pub reseed: Option<(usize, u64)>,
}

impl Plan {
    /// 番号 n の探索の種
    pub fn seed_at(&self, n: usize) -> u64 {
        match self.reseed {
            Some((at, s)) if n > at => s,
            _ => self.seed,
        }
    }

    /// 探索 n（1 から）の最大の半径。初めは大きく、だんだん細かく
    pub fn max_r(&self, n: usize) -> f64 {
        (self.max_r0 * (1.0 - n as f64 / self.shapes as f64).powf(self.pow)).max(MAX_R_FLOOR)
    }

    /// 番号 n の s 回目の探索の乱択の数（GDR-FIT-012）: 最大の半径が下の限りに着いた後（後半）は、s ≥ 1 を乱択 LATE_TRIES にする
    pub fn tries(&self, n: usize, s: usize, tries: usize) -> usize {
        if s >= 1 && self.max_r(n) <= MAX_R_FLOOR { LATE_TRIES } else { tries }
    }
}

/// 最大の半径の下の限り（GDR-FIT-003）
pub const MAX_R_FLOOR: f64 = 3.0;

/// 後半の s ≥ 1 の探索の乱択の数（GDR-FIT-012。差の分布から置いた候補 1 つから山登り）
pub const LATE_TRIES: usize = 1;

/// 山登りで動かした半径の下限（GDR-FIT-003）
pub const MIN_R: f64 = 0.5;

/// 三角形の最小の高さの下限（評価の画素。GDR-FIT-006 で 1.0 → 0.5）
pub const MIN_H: f64 = 0.5;

/// 置いた数と、重なりで捨てた数
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// ラウンドごとの最後の番号（当てた順。描き終えた後に図形を当て直してコマを作る。GDR-IO-028）
    pub rounds: Vec<usize>,
    pub placed: usize,
    pub discarded: usize,
    /// 止めどころ（GDR-FIT-010）で止めたときの、最後の番号
    pub stopped: Option<usize>,
    /// 置けなかった文の字の数（置く時が tail・spread・block。GDR-FIT-026・027）
    pub text_lost: usize,
    /// 止めどころの後に続けて置いた文の字の数（GDR-FIT-026）
    pub text_after_stop: usize,
}

/// 止めどころ（GDR-FIT-010）: 評価の RMSE が STOP_RMSE 以下で、描いてよい画素の差（3 色のどれか）がどこでも STOP_DIFF 以下なら止める
pub const STOP_DIFF: f64 = 8.0;
pub const STOP_RMSE: f64 = 0.4;

/// 図形の外接の箱 [x0, y0, x1, y1]
pub fn bbox(g: &Geom) -> [f64; 4] {
    g.bbox()
}

/// 箱がかかる画素の範囲が交わるか（同じ画素を少しでも覆いうるなら交わるとみなす。GDR-FIT-005）
fn overlap(a: &[f64; 4], b: &[f64; 4]) -> bool {
    let px = |v: &[f64; 4]| [v[0].floor(), v[1].floor(), v[2].ceil(), v[3].ceil()];
    let (a, b) = (px(a), px(b));
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// 図形の外接の箱がかかる行に印を付ける（差の分布を直す行）
fn mark_rows(g: &Geom, rows: &mut [bool]) {
    let b = g.bbox();
    let y0 = (b[1].floor().max(0.0) as usize).min(rows.len());
    let y1 = (b[3].ceil().max(0.0) as usize).min(rows.len());
    for r in &mut rows[y0..y1] {
        *r = true;
    }
}

/// 画素を縦に分ける線の数と、線の高さ（画素の中の等間隔。GDR-FIT-005。S = 6 は GDR-FIT-011。
/// 水平に近い縁の割合が 1/S 刻みになり、文字・線画の縁の差が残るので、4 から 6 にした）
pub const SUB: usize = 6;
const SUB_Y: [f64; SUB] = [1.0 / 12.0, 3.0 / 12.0, 5.0 / 12.0, 7.0 / 12.0, 9.0 / 12.0, 11.0 / 12.0];

/// 画素 x の覆われた割合（線ごとの区間と [x, x+1] の重なりの平均）
#[inline]
fn weight(iv: &[(f64, f64)], x: usize) -> f64 {
    let (p0, p1) = (x as f64, x as f64 + 1.0);
    let mut w = 0.0;
    for v in iv {
        w += (v.1.min(p1) - v.0.max(p0)).max(0.0);
    }
    w / SUB as f64
}

/// 図形ごとに 1 回だけ求める、行の高さ yc で覆う x の区間の係数
enum Prep {
    Ell { x: f64, y: f64, a: f64, bk: f64, dk: f64 },
    Poly { v: [(f64, f64); 4], n: usize },
}

impl Prep {
    fn new(g: &Geom) -> Prep {
        match g {
            Geom::Ellipse(e) => {
                let (si, co) = e.a.sin_cos();
                let (irx2, iry2) = (1.0 / (e.rx * e.rx), 1.0 / (e.ry * e.ry));
                Prep::Ell { x: e.x, y: e.y, a: co * co * irx2 + si * si * iry2, bk: 2.0 * co * si * (irx2 - iry2), dk: si * si * irx2 + co * co * iry2 }
            }
            Geom::Rect(e) => Prep::Poly { v: e.corners(), n: 4 },
            Geom::Tri(p) => Prep::Poly { v: [p[0], p[1], p[2], (0.0, 0.0)], n: 3 },
            Geom::Glyph { .. } => unreachable!("数字は cover_rows_digit で数える"),
        }
    }

    #[inline]
    fn interval(&self, yc: f64) -> Option<(f64, f64)> {
        match self {
            Prep::Ell { x, y, a, bk, dk } => {
                let dy = yc - y;
                let b = bk * dy;
                let d = dk * dy * dy - 1.0;
                let disc = b * b - 4.0 * a * d;
                if disc < 0.0 {
                    return None;
                }
                let sq = disc.sqrt();
                let inv2a = 0.5 / a;
                Some((x + (-b - sq) * inv2a, x + (-b + sq) * inv2a))
            }
            Prep::Poly { v, n } => {
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for i in 0..*n {
                    let (a, b) = (v[i], v[(i + 1) % n]);
                    if (a.1 <= yc) != (b.1 <= yc) {
                        let x = a.0 + (yc - a.1) * (b.0 - a.0) / (b.1 - a.1);
                        lo = lo.min(x);
                        hi = hi.max(x);
                    }
                }
                (lo <= hi).then_some((lo, hi))
            }
        }
    }
}

/// 乱択の三角形。半径 max_r の円板に 3 点を置き、重心を (x, y) に合わせる。
/// 最小の高さが下限に満たなければ引き直し、20 回で満たなければ正三角形にする（GDR-FIT-006 §4.2）
fn random_tri(r: &mut Rng, x: f64, y: f64, max_r: f64, min_h: f64) -> [(f64, f64); 3] {
    let rad = max_r + 1.0;
    for _ in 0..20 {
        let mut p = [(0.0, 0.0); 3];
        for q in &mut p {
            let (d, t) = (rad * r.f().sqrt(), 2.0 * PI * r.f());
            *q = (d * t.cos(), d * t.sin());
        }
        let c = centroid(&p);
        let p = p.map(|q| (q.0 - c.0 + x, q.1 - c.1 + y));
        if min_height(&p) >= min_h {
            return p;
        }
    }
    let (rr, t0) = (rad.max(1.0), 2.0 * PI * r.f());
    [0.0, 1.0, 2.0].map(|i: f64| {
        let t = t0 + i * 2.0 * PI / 3.0;
        (x + rr * t.cos(), y + rr * t.sin())
    })
}

/// 今の差の二乗の分布（描いてよい画素だけ）。行の中の累積と、行の和の累積を持つ（GDR-FIT-003 §4.3）
pub struct ErrMap {
    w: usize,
    /// 行の中の左からの累積（長さ w*h）
    cum: Vec<f64>,
    /// 行の和の累積（長さ h）
    rows: Vec<f64>,
}

impl ErrMap {
    pub fn new(t: &Target, cur: &[f64]) -> Self {
        let mut em = ErrMap { w: t.w, cum: vec![0.0; t.w * t.h], rows: vec![0.0; t.h] };
        em.update(t, cur, &vec![true; t.h]);
        em
    }

    /// 印の付いた行だけ直し、行の和の累積を作り直す
    pub fn update(&mut self, t: &Target, cur: &[f64], dirty: &[bool]) {
        let w = self.w;
        for y in 0..t.h {
            if !dirty[y] {
                continue;
            }
            let mut acc = 0.0;
            for x in 0..w {
                let i = y * w + x;
                if t.mask[i] {
                    for k in 0..3 {
                        let d = t.px[i * 3 + k] - cur[i * 3 + k];
                        acc += d * d;
                    }
                }
                self.cum[i] = acc;
            }
        }
        let mut acc = 0.0;
        for y in 0..t.h {
            acc += self.cum[y * w + w - 1];
            self.rows[y] = acc;
        }
    }

    /// 差に比例する確率で画素 (x, y) を選ぶ。差の合計が 0 なら None
    pub fn sample(&self, r: &mut Rng) -> Option<(usize, usize)> {
        let total = *self.rows.last()?;
        if !(total > 0.0) {
            return None;
        }
        let v = r.f() * total;
        let y = self.rows.partition_point(|&q| q <= v).min(self.rows.len() - 1);
        let base = if y == 0 { 0.0 } else { self.rows[y - 1] };
        let row = &self.cum[y * self.w..(y + 1) * self.w];
        let x = row.partition_point(|&q| q <= v - base).min(self.w - 1);
        Some((x, y))
    }
}

/// 目標の絵と、描いてよい画素
pub struct Target {
    pub w: usize,
    pub h: usize,
    /// RGB を並べたもの（長さ w*h*3）
    pub px: Vec<f64>,
    /// 描いてよい画素（長さ w*h）
    pub mask: Vec<bool>,
    pub params: Params,
    /// 色のパレット（空ならパレットなし。GDR-FIT-007）
    pub palette: Vec<[f64; 3]>,
    /// 数字の図形の字形と並び（数字を使わないなら None。GDR-FIT-016）
    pub digit: Option<std::sync::Arc<crate::digit::Digits>>,
}

impl Target {
    /// 図形を重ねるだけの的（目標の絵は持たず、全部の画素に描ける）
    pub fn canvas(w: usize, h: usize, alpha: f64) -> Target {
        Target { w, h, px: Vec::new(), mask: vec![true; w * h], params: Params { alpha, ..Params::default() }, palette: Vec::new(), digit: None }
    }
}

/// (Δ, s) で比べて a が良いか。Δ が有限でないものは選ばない
fn better(a: &Shape, sa: usize, b: &Option<(Shape, usize)>) -> bool {
    if !a.delta.is_finite() {
        return false;
    }
    match b {
        None => true,
        Some((b, sb)) => a.delta < b.delta || (a.delta == b.delta && sa < *sb),
    }
}

mod cover;
mod eval;
mod search;
mod follow;
pub use follow::*;

#[cfg(test)]
mod tests;
