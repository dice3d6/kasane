//! 図形を 1 枚置くごとに、元の絵との差がいちばん減る楕円（位置・大きさ・向き）と色を探す。
//! 色は形が決まれば最小二乗で一意に決まるので、探すのは形だけ（乱択 60 個から山登り）。
//! 色と誤差の変化は、図形に覆われた割合で重みを付けた和から式で求める（GDR-FIT-005）。
//! 1 枚ごとの探索の数は固定し、スレッドは速さだけに効かせる（GDR-PERF-002）。
//! 図形の種類（楕円・三角形・長方形）は geom.rs。線の区間・乱択・山登りだけが種類ごとに違う（GDR-FIT-006）。

pub use crate::geom::{Ellipse, Geom, Kind, Kinds};
use crate::geom::{centroid, min_height};
use std::f64::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub e: Geom,
    pub color: [f64; 3],
    /// 置いたときの二乗誤差の変化（負なら良くなる）
    pub delta: f64,
}

/// SplitMix64 の仕上げ。種を混ぜるのに使う
pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 図形 n（1 から）・探索 s の乱数の種。`--seed`・n・s だけで決まる（GDR-PERF-001）
pub fn seed_for(seed: u64, n: u64, s: u64) -> u64 {
    let v = mix(mix(mix(seed) ^ n) ^ s);
    if v == 0 { 1 } else { v }
}

/// 1 ラウンドに探す図形の縛り（GDR-FIT-016・GDR-FIT-021）: なし・この字（並びの縛り）・この種類（文の順を置き終えて図形で埋める）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fixed {
    Free,
    Glyph(u8),
    Fill(Kinds),
}

/// xorshift64。外部の crate を使わないための小さな乱数
pub struct Rng(u64);
impl Rng {
    /// 状態をそのまま使う（0 は 1 にする）
    pub fn new(state: u64) -> Self {
        Rng(if state == 0 { 1 } else { state })
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn norm(&mut self) -> f64 {
        let u = self.f().max(1e-12);
        let v = self.f();
        (-2.0 * u.ln()).sqrt() * (2.0 * PI * v).cos()
    }
    /// 0..k の整数
    pub fn n(&mut self, k: u64) -> u64 {
        self.next() % k
    }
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
}

impl Default for Params {
    fn default() -> Self {
        Params { alpha: 0.5, tries: 60, patience: 120, kinds: Kinds::default(), min_r: MIN_R, min_h: MIN_H, elong: 1.0, cap: f64::INFINITY, circle: false, grid: 0.0, digit_min: 4.0, tilt: PI }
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
}

impl Plan {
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
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub placed: usize,
    pub discarded: usize,
    /// 止めどころ（GDR-FIT-010）で止めたときの、最後の番号
    pub stopped: Option<usize>,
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
            Geom::Digit { .. } => unreachable!("数字は cover_rows_digit で数える"),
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

impl Target {
    /// 図形が画素を覆う割合を、行ごとに返す（GDR-FIT-005）。画素を縦に SUB 本の線に分け、各線で覆う x の区間を正確に求める。
    /// f(y, 縁の左の始まり, 内側の始まり, 内側の終わり, 縁の右の終わり, 線ごとの区間)。
    /// 内側 [xi0, xi1) はすべての線が覆う（割合 1）。縁 [xa, xi0) と [xi1, xb) の割合は weight で求める
    #[inline]
    pub fn cover_rows<F: FnMut(usize, usize, usize, usize, usize, &[(f64, f64)])>(&self, g: &Geom, mut f: F) {
        if let Geom::Digit { e, d } = g {
            self.cover_rows_digit(e, *d, f);
            return;
        }
        let prep = Prep::new(g);
        let b = g.bbox();
        let y0 = (b[1].floor() as i64).max(0);
        let y1 = (b[3].ceil() as i64).min(self.h as i64);
        let w = self.w as i64;
        let mut iv = [(0.0f64, 0.0f64); SUB];
        for y in y0..y1 {
            let mut n = 0;
            let (mut lo_min, mut lo_max, mut hi_min, mut hi_max) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
            for (s, yc) in SUB_Y.iter().enumerate() {
                let _ = s;
                if let Some(v) = prep.interval(y as f64 + yc) {
                    iv[n] = v;
                    n += 1;
                    lo_min = lo_min.min(v.0);
                    lo_max = lo_max.max(v.0);
                    hi_min = hi_min.min(v.1);
                    hi_max = hi_max.max(v.1);
                }
            }
            if n == 0 {
                continue;
            }
            let xa = (lo_min.floor() as i64).clamp(0, w);
            let xb = (hi_max.ceil() as i64).clamp(0, w);
            if xa >= xb {
                continue;
            }
            let (mut xi0, mut xi1) = if n == SUB { ((lo_max.ceil() as i64).clamp(xa, xb), (hi_min.floor() as i64).clamp(xa, xb)) } else { (xa, xa) };
            if xi1 < xi0 {
                xi1 = xi0;
            }
            if xi0 == xi1 {
                xi0 = xb;
                xi1 = xb;
            }
            f(y as usize, xa as usize, xi0 as usize, xi1 as usize, xb as usize, &iv[..n]);
        }
    }

    /// 数字の覆う割合（GDR-FIT-016）: 1 本の線に区間がいくつもある形。内側の速い道は使わず、全部の画素を weight で数える
    fn cover_rows_digit<F: FnMut(usize, usize, usize, usize, usize, &[(f64, f64)])>(&self, e: &Ellipse, d: u8, mut f: F) {
        let dg = self.digit.as_ref().expect("数字の字形の表がありません");
        let ed = crate::glyph::edges(&dg.glyphs.g[d as usize], e.x, e.y, e.ry, e.a);
        // 行の範囲は字の辺から取る（文字の格子の字は墨が枠から出ることがある。数字は外接の箱の中なので同じ。GDR-FIT-019）
        let (lo, hi) = ed.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.1).min(q.3), b.max(q.1).max(q.3)));
        if ed.is_empty() {
            return;
        }
        let y0 = (lo.floor() as i64).max(0);
        let y1 = (hi.ceil() as i64).min(self.h as i64);
        let w = self.w as i64;
        let (mut row, mut xs, mut iv) = (Vec::new(), Vec::new(), Vec::new());
        for y in y0..y1 {
            let (ya, yb) = (y as f64, y as f64 + 1.0);
            row.clear();
            row.extend(ed.iter().filter(|q| q.1.min(q.3) <= yb && q.1.max(q.3) >= ya));
            iv.clear();
            for yc in SUB_Y {
                crate::glyph::spans(&row, ya + yc, &mut xs, &mut iv);
            }
            if iv.is_empty() {
                continue;
            }
            let lo = iv.iter().map(|v| v.0).fold(f64::INFINITY, f64::min);
            let hi = iv.iter().map(|v| v.1).fold(f64::NEG_INFINITY, f64::max);
            let xa = (lo.floor() as i64).clamp(0, w);
            let xb = (hi.ceil() as i64).clamp(0, w);
            if xa >= xb {
                continue;
            }
            f(y as usize, xa as usize, xb as usize, xb as usize, xb as usize, &iv);
        }
    }

    /// 数字の形: 大きさを下限と上限の間にし、字の箱の幅を表から引く（GDR-FIT-016）
    fn digit_geom(&self, x: f64, y: f64, s: f64, a: f64, d: u8) -> Geom {
        let dg = self.digit.as_ref().expect("数字の字形の表がありません");
        let s = s.min(self.params.cap).max(self.params.digit_min);
        Geom::Digit { e: Ellipse { x, y, rx: s * dg.glyphs.g[d as usize].hw, ry: s, a }, d }
    }

    /// 数字の向きの乱択（傾けてよい幅の中。GDR-FIT-016）
    fn digit_angle(&self, r: &mut Rng) -> f64 {
        if self.params.tilt >= PI { r.f() * 2.0 * PI } else { (2.0 * r.f() - 1.0) * self.params.tilt }
    }

    /// 図形が覆う画素と割合（w > 0・描いてよい画素だけ）。f(添字（RGB の先頭）, w)
    pub fn cover<F: FnMut(usize, f64)>(&self, g: &Geom, mut f: F) {
        self.cover_rows(g, |y, xa, xi0, xi1, xb, iv| {
            let row = y * self.w;
            for x in xa..xb {
                let wt = if x >= xi0 && x < xi1 { 1.0 } else { weight(iv, x) };
                if wt > 0.0 && self.mask[row + x] {
                    f((row + x) * 3, wt);
                }
            }
        });
    }

    /// 図形の色と Δ を、覆われた割合で重みを付けた 7 つの和から式で求める（GDR-FIT-005 §4.1）。
    /// 桁落ちを減らすため、t と c から 128 を引いてから和を取る（Δ は平行移動で変わらない）
    pub fn eval(&self, cur: &[f64], e: Geom) -> Shape {
        self.eval_with(cur, e, None)
    }

    /// 色を与えたときは、その色で Δ を求める（書き出す桁に丸めた色。GDR-FIT-005 の B-1）
    fn eval_with(&self, cur: &[f64], e: Geom, fixed: Option<[f64; 3]>) -> Shape {
        const O: f64 = 128.0;
        let al = self.params.alpha;
        // Σw·t・Σw·c・Σw·t·c・Σw·c²・Σw²·c・Σw²·c²（色ごと）と Σw²
        let (mut swt, mut swc, mut swtc, mut swcc, mut sw2c, mut sw2cc) = ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3]);
        let mut sw2 = 0.0;
        self.cover_rows(&e, |y, xa, xi0, xi1, xb, iv| {
            let row = y * self.w;
            // 内側（割合 1）は局所の変数で速く足す
            let (mut a, mut b, mut ab, mut bb) = ([0.0f64; 3], [0.0f64; 3], [0.0f64; 3], [0.0f64; 3]);
            let mut cnt = 0usize;
            {
                let (m, tp, cp) = (&self.mask[row + xi0..row + xi1], &self.px[(row + xi0) * 3..(row + xi1) * 3], &cur[(row + xi0) * 3..(row + xi1) * 3]);
                for (j, &ok) in m.iter().enumerate() {
                    if !ok {
                        continue;
                    }
                    for k in 0..3 {
                        let t = tp[j * 3 + k] - O;
                        let c = cp[j * 3 + k] - O;
                        a[k] += t;
                        b[k] += c;
                        ab[k] += t * c;
                        bb[k] += c * c;
                    }
                    cnt += 1;
                }
            }
            for k in 0..3 {
                swt[k] += a[k];
                swc[k] += b[k];
                swtc[k] += ab[k];
                swcc[k] += bb[k];
                sw2c[k] += b[k];
                sw2cc[k] += bb[k];
            }
            sw2 += cnt as f64;
            // 縁は割合で重みを付ける
            for x in (xa..xi0).chain(xi1..xb) {
                let i = row + x;
                if !self.mask[i] {
                    continue;
                }
                let w = weight(iv, x);
                if w <= 0.0 {
                    continue;
                }
                let w2 = w * w;
                for k in 0..3 {
                    let t = self.px[i * 3 + k] - O;
                    let c = cur[i * 3 + k] - O;
                    swt[k] += w * t;
                    swc[k] += w * c;
                    swtc[k] += w * t * c;
                    swcc[k] += w * c * c;
                    sw2c[k] += w2 * c;
                    sw2cc[k] += w2 * c * c;
                }
                sw2 += w2;
            }
        });
        if sw2 == 0.0 {
            return Shape { e, color: [0.0; 3], delta: 0.0 };
        }
        // 色: 与えた色 / パレットの中で切り詰めない最適な色にいちばん近い色（Δ が最小。GDR-FIT-007）/ 最適な色
        let free: [f64; 3] = [0, 1, 2].map(|k| (swt[k] - swc[k] + al * sw2c[k]) / (al * sw2) + O);
        let chosen = match fixed {
            Some(f) => f,
            None if !self.palette.is_empty() => crate::palette::nearest(&self.palette, &free),
            None => free.map(|v| v.clamp(0.0, 255.0)),
        };
        let mut color = [0.0; 3];
        let mut d = 0.0;
        for k in 0..3 {
            let swa = swt[k] - swc[k];
            let col = chosen[k];
            color[k] = col;
            let cc = col - O;
            let swac = swtc[k] - swcc[k];
            d += 2.0 * al * (swac - cc * swa) + al * al * (sw2cc[k] - 2.0 * cc * sw2c[k] + cc * cc * sw2);
        }
        Shape { e, color, delta: d }
    }

    /// 乱択の候補。中心は差の分布から選ぶ（差の合計が 0 なら一様）（GDR-FIT-003）
    /// 種類は、1 つだけなら乱数を引かずに決める（GDR-FIT-006）
    fn random(&self, r: &mut Rng, max_r: f64, em: &ErrMap, fixed: Fixed) -> Geom {
        // 図形で補う間は、補う種類から（GDR-FIT-021）
        let kinds = match fixed {
            Fixed::Fill(k) => k,
            _ => self.params.kinds,
        };
        let kind = match kinds.only() {
            Some(k) => k,
            None => {
                let ks = kinds.as_slice();
                ks[r.n(ks.len() as u64) as usize]
            }
        };
        let (x, y) = match em.sample(r) {
            Some((px, py)) => (px as f64 + r.f(), py as f64 + r.f()),
            None => (r.f() * self.w as f64, r.f() * self.h as f64),
        };
        // 半径の上限があれば、乱択の大きさもその内に（GDR-FIT-013。上限がなければ変わらない）
        let max_r = if self.params.cap.is_finite() { max_r.min((self.params.cap - 1.0).max(0.0)) } else { max_r };
        match kind {
            Kind::Ellipse => Geom::Ellipse(self.elongate(Ellipse { x, y, rx: (1.0 + r.f() * max_r).max(self.params.min_r), ry: (1.0 + r.f() * max_r).max(self.params.min_r), a: r.f() * PI })),
            Kind::Rect => {
                let e = self.elongate(Ellipse { x, y, rx: (1.0 + r.f() * max_r).max(self.params.min_r), ry: (1.0 + r.f() * max_r).max(self.params.min_r), a: r.f() * PI });
                Geom::Rect(if self.params.grid > 0.0 { self.snap(e) } else { e })
            }
            Kind::Triangle => Geom::Tri(random_tri(r, x, y, max_r, self.params.min_h)),
            // 数字: 大きさは下限から（下限で切り上げて後半が全部下限ちょうどにならないように。GDR-FIT-016）
            Kind::Digit => {
                let u = r.f();
                let a = self.digit_angle(r);
                let dg = self.digit.as_ref().expect("数字の字形の表がありません");
                let d = match fixed {
                    Fixed::Glyph(d) => d,
                    _ => dg.pick(r.n(dg.set.len() as u64) as usize),
                };
                // 丸ごとの顔文字（横長の字形。GDR-FIT-022）は、大きさの幅を横の比で割る（横幅が 1 字の大きさの幅に入る）
                let div = if crate::glyph::is_whole(dg.glyphs.chars[d as usize]) { dg.glyphs.g[d as usize].hw.max(1.0) } else { 1.0 };
                let s = self.params.digit_min + u * max_r / div;
                self.digit_geom(x, y, s, a, d)
            }
        }
    }

    /// 細長さの下限を守る: rx を長い軸にそろえ（向きを 90 度回す）、短いほうの elong 倍まで伸ばす（GDR-FIT-008）。
    /// あわせて半径の上限と円の縛りを守る（GDR-FIT-013。上限が勝つ）
    fn elongate(&self, e: Ellipse) -> Ellipse {
        let mut e = self.elongate0(e);
        if self.params.circle {
            e.ry = e.rx;
        }
        // 上限で長い半径を切るときは、細長さを保つ（短い半径も同じ割合で縮める。丸くしない）
        if e.rx > self.params.cap && self.params.elong > 1.0 {
            e.ry = (e.ry * self.params.cap / e.rx).max(self.params.min_r);
        }
        e.rx = e.rx.min(self.params.cap);
        e.ry = e.ry.min(self.params.cap);
        e
    }

    fn elongate0(&self, mut e: Ellipse) -> Ellipse {
        if self.params.elong <= 1.0 {
            return e;
        }
        if e.rx < e.ry {
            (e.rx, e.ry) = (e.ry, e.rx);
            e.a += PI / 2.0;
        }
        e.rx = e.rx.max(e.ry * self.params.elong);
        e
    }

    /// 長方形を升目にそろえる（向き 0・左上と大きさを升目の倍数に・最小は 1 升。GDR-FIT-015）
    fn snap(&self, mut e: Ellipse) -> Ellipse {
        let g = self.params.grid;
        e.a = 0.0;
        e.rx = (2.0 * e.rx / g).round().max(1.0) * g / 2.0;
        e.ry = (2.0 * e.ry / g).round().max(1.0) * g / 2.0;
        e.x = ((e.x - e.rx) / g).round() * g + e.rx;
        e.y = ((e.y - e.ry) / g).round() * g + e.ry;
        e
    }

    /// 山登りの 1 手。下限を満たさない手は None（GDR-FIT-003・GDR-FIT-006）
    fn mutate(&self, g: Geom, r: &mut Rng) -> Option<Geom> {
        let step = |mut e: Ellipse, r: &mut Rng| {
            // 歩幅は図形の大きさに合わせる（GDR-FIT-003）
            match r.n(3) {
                0 => {
                    let st = 0.5 + 0.25 * e.rx.max(e.ry);
                    e.x += r.norm() * st;
                    e.y += r.norm() * st;
                }
                1 => {
                    e.rx = (e.rx * (1.0 + 0.2 * r.norm()) + 0.3 * r.norm()).max(self.params.min_r);
                    e.ry = (e.ry * (1.0 + 0.2 * r.norm()) + 0.3 * r.norm()).max(self.params.min_r);
                }
                _ => e.a += r.norm() * 0.3,
            }
            self.elongate(e)
        };
        match g {
            Geom::Ellipse(e) => Some(Geom::Ellipse(step(e, r))),
            Geom::Rect(e) if self.params.grid > 0.0 => {
                // 格子: 升目の単位の手（位置 ±1〜2 升・大きさ ±1〜2 升。向きの手は引かない。GDR-FIT-015）
                let (g, k) = (self.params.grid, 1.0 + r.n(2) as f64);
                let sg = if r.n(2) == 0 { -1.0 } else { 1.0 };
                let mut e = e;
                match r.n(4) {
                    0 => e.x += sg * k * g,
                    1 => e.y += sg * k * g,
                    2 => {
                        e.rx += sg * k * g / 2.0;
                        e.x += sg * k * g / 2.0 * if r.n(2) == 0 { -1.0 } else { 1.0 };
                    }
                    _ => {
                        e.ry += sg * k * g / 2.0;
                        e.y += sg * k * g / 2.0 * if r.n(2) == 0 { -1.0 } else { 1.0 };
                    }
                }
                (e.rx >= g / 2.0 && e.ry >= g / 2.0).then(|| Geom::Rect(self.snap(e)))
            }
            Geom::Rect(e) => Some(Geom::Rect(step(e, r))),
            Geom::Digit { e, d } => {
                // 位置・大きさ・向き（楕円と同じ）と、並びの縛りがないときだけ数字を替える（GDR-FIT-016）
                let free = self.digit.as_ref().is_some_and(|g| g.seq.is_empty());
                let (mut x, mut y, mut s, mut a, mut d) = (e.x, e.y, e.ry, e.a, d);
                match r.n(if free { 4 } else { 3 }) {
                    0 => {
                        let st = 0.5 + 0.25 * s;
                        x += r.norm() * st;
                        y += r.norm() * st;
                    }
                    1 => s = s * (1.0 + 0.2 * r.norm()) + 0.3 * r.norm(),
                    2 => {
                        a += r.norm() * 0.3;
                        if self.params.tilt < PI {
                            a = a.clamp(-self.params.tilt, self.params.tilt);
                        }
                    }
                    _ => {
                        let dg = self.digit.as_ref().expect("数字の字形の表がありません");
                        d = dg.pick(r.n(dg.set.len() as u64) as usize);
                    }
                }
                Some(self.digit_geom(x, y, s, a, d))
            }
            Geom::Tri(mut p) => {
                let c = centroid(&p);
                let size = p.iter().map(|q| ((q.0 - c.0).powi(2) + (q.1 - c.1).powi(2)).sqrt()).fold(0.0, f64::max);
                let st = 0.5 + 0.25 * size;
                if r.n(4) == 0 {
                    let (dx, dy) = (r.norm() * st, r.norm() * st);
                    for q in &mut p {
                        q.0 += dx;
                        q.1 += dy;
                    }
                } else {
                    let i = r.n(3) as usize;
                    p[i].0 += r.norm() * st;
                    p[i].1 += r.norm() * st;
                }
                (min_height(&p) >= self.params.min_h).then_some(Geom::Tri(p))
            }
        }
    }

    /// 1 回の探索（乱択から山登り）。state は乱数の状態
    pub fn search(&self, cur: &[f64], em: &ErrMap, state: u64, max_r: f64, tries: usize, fixed: Fixed) -> Shape {
        let mut r = Rng::new(state);
        let mut best = Shape { e: Geom::Ellipse(Ellipse { x: 0., y: 0., rx: 1., ry: 1., a: 0. }), color: [0.; 3], delta: f64::INFINITY };
        for _ in 0..tries {
            let t = self.eval(cur, self.random(&mut r, max_r, em, fixed));
            if t.delta < best.delta {
                best = t;
            }
        }
        let mut miss = 0;
        while miss < self.params.patience {
            let Some(e) = self.mutate(best.e, &mut r) else {
                miss += 1;
                continue;
            };
            let t = self.eval(cur, e);
            if t.delta < best.delta {
                best = t;
                miss = 0;
            } else {
                miss += 1;
            }
        }
        best
    }

    /// 探索の番号の列 ns の候補を、それぞれ K 回の探索から (Δ, s) で選ぶ（GDR-PERF-002）。
    /// M×K 個の探索をスレッドに分ける。結果はスレッドの数によらない
    fn search_round(&self, cur: &[f64], em: &ErrMap, plan: &Plan, seed: u64, ns: &[usize], fixed: Fixed) -> Vec<Option<Shape>> {
        let m = ns.len();
        // 三角形を含むときは後半も今のまま（GDR-FIT-012 の追記: 画質が上がらず、時間が延びる）
        let late_ok = !self.params.kinds.as_slice().contains(&Kind::Triangle) && !matches!(fixed, Fixed::Fill(k) if k.as_slice().contains(&Kind::Triangle));
        let k = plan.searches.max(1);
        let jobs = m * k;
        let next = AtomicUsize::new(0);
        let work = || {
            let mut out: Vec<(usize, usize, Shape)> = Vec::new();
            loop {
                let j = next.fetch_add(1, Ordering::Relaxed);
                if j >= jobs {
                    break;
                }
                let (i, s) = (j / k, j % k);
                let n = ns[i];
                out.push((i, s, self.search(cur, em, seed_for(seed, n as u64, s as u64), plan.max_r(n), if late_ok { plan.tries(n, s, self.params.tries) } else { self.params.tries }, fixed)));
            }
            out
        };
        let threads = plan.threads.clamp(1, jobs);
        let results: Vec<(usize, usize, Shape)> = if threads == 1 {
            work()
        } else {
            std::thread::scope(|sc| {
                let hs: Vec<_> = (0..threads).map(|_| sc.spawn(work)).collect();
                hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
            })
        };
        let mut best: Vec<Option<(Shape, usize)>> = vec![None; m];
        for (i, s, t) in results {
            if better(&t, s, &best[i]) {
                best[i] = Some((t, s));
            }
        }
        best.into_iter().map(|b| b.map(|(t, _)| t)).collect()
    }

    /// 図形 n の探索を K 回行い、(Δ, s) でいちばん良いものを返す（今の絵の差の分布を使う）
    #[cfg(test)]
    pub fn search_best(&self, cur: &[f64], plan: &Plan, n: usize) -> Option<Shape> {
        let em = ErrMap::new(self, cur);
        self.search_round(cur, &em, plan, plan.seed, &[n], Fixed::Free).pop().flatten()
    }

    /// 図形を計画どおり置いていく。M 個ずつのラウンドで同時に探し、外接の箱が重ならないものを置く（GDR-PERF-002）。
    /// step(n, 置いた図形, 今の絵) を探索の番号ごとに（ラウンドの終わりに、番号の順に）呼ぶ
    pub fn run<F>(&self, cur: &mut [f64], plan: &Plan, mut step: F) -> Result<Stats, String>
    where
        F: FnMut(usize, Option<&Shape>, &[f64]) -> Result<(), String>,
    {
        let mut em = ErrMap::new(self, cur);
        let mut st = Stats::default();
        let npx = self.mask.iter().filter(|m| **m).count() as f64;
        // 並びの縛り（GDR-FIT-016）: 1 ラウンドに 1 枚だけ探し、置いた数で次の数字を決める。
        // 文の順を置き終えたら、埋める種類で今までどおりの数を探す（GDR-FIT-021）
        let mut n0 = 1;
        while n0 <= plan.shapes {
            let fixed = self.digit.as_ref().map_or(Fixed::Free, |g| g.fixed(st.placed));
            let m = if matches!(fixed, Fixed::Glyph(_)) { 1 } else { plan.batch.max(1) };
            let len = m.min(plan.shapes - n0 + 1);
            let ns: Vec<usize> = (n0..n0 + len).collect();
            let cands = self.search_round(cur, &em, plan, plan.seed, &ns, fixed);
            let mut order: Vec<usize> = (0..len).filter(|&i| cands[i].is_some_and(|c| c.delta < 0.0)).collect();
            order.sort_by(|&a, &b| cands[a].unwrap().delta.total_cmp(&cands[b].unwrap().delta).then(a.cmp(&b)));
            let mut placed: Vec<Option<Shape>> = vec![None; len];
            let mut boxes: Vec<[f64; 4]> = Vec::new();
            let mut rows: Vec<bool> = vec![false; self.h];
            for i in order {
                // 書き出す桁に丸めた形と色で数え直す（SVG と評価を一致させる）
                let c = self.rounded(cur, &cands[i].unwrap());
                if !(c.delta < 0.0) {
                    continue;
                }
                let bx = bbox(&c.e);
                if boxes.iter().any(|o| overlap(o, &bx)) {
                    st.discarded += 1;
                    continue;
                }
                boxes.push(bx);
                self.apply(cur, &c);
                mark_rows(&c.e, &mut rows);
                placed[i] = Some(c);
                st.placed += 1;
            }
            em.update(self, cur, &rows);
            for (i, p) in placed.iter().enumerate() {
                step(n0 + i, p.as_ref(), cur)?;
            }
            n0 += len;
            // 止めどころ: 評価の RMSE（二乗誤差の合計）で先にふるい、どこでも差が STOP_DIFF 以下なら残りを探さない
            if n0 <= plan.shapes && em.rows.last().is_some_and(|&e| e <= STOP_RMSE * STOP_RMSE * npx * 3.0) && self.max_diff(cur) <= STOP_DIFF {
                st.stopped = Some(n0 - 1);
                break;
            }
        }
        Ok(st)
    }

    /// 図形を SVG に書き出す桁（座標・半径は小数 1 桁、向きは 0.1 度、色は整数）に丸め、Δ を数え直す
    pub fn rounded(&self, cur: &[f64], s: &Shape) -> Shape {
        let r1 = |v: f64| (v * 10.0).round() / 10.0;
        let e = match s.e {
            Geom::Ellipse(e) | Geom::Rect(e) => {
                let mut q = Ellipse { x: r1(e.x), y: r1(e.y), rx: r1(e.rx).max(self.params.min_r), ry: r1(e.ry).max(self.params.min_r), a: r1(e.a.to_degrees()).to_radians() };
                if self.params.elong > 1.0 && q.rx < q.ry * self.params.elong {
                    // 丸めで細長さが割れたら、長いほうを 0.1 単位で切り上げる（向きはそろえてある）
                    q.rx = (q.ry * self.params.elong * 10.0).ceil() / 10.0;
                }
                if self.params.circle {
                    q.ry = q.rx;
                }
                // 上限は 0.1 単位で切り下げる（GDR-FIT-013）
                let cap = (self.params.cap * 10.0).floor() / 10.0;
                q.rx = q.rx.min(cap);
                q.ry = q.ry.min(cap);
                if matches!(s.e, Geom::Ellipse(_)) {
                    Geom::Ellipse(q)
                } else if self.params.grid > 0.0 {
                    // 格子: 最後に升目にそろえる（丸めや太さの下限で崩さない）
                    let Geom::Rect(e0) = s.e else { unreachable!() };
                    Geom::Rect(self.snap(e0))
                } else {
                    Geom::Rect(q)
                }
            }
            Geom::Tri(p) => Geom::Tri(p.map(|(x, y)| (r1(x), r1(y)))),
            // 数字: 中心・大きさは 0.1、向きは 0〜360 度の 0.1 度（GDR-FIT-016）
            Geom::Digit { e, d } => {
                let cap = (self.params.cap * 10.0).floor() / 10.0;
                let deg = r1(e.a.to_degrees().rem_euclid(360.0)) % 360.0;
                self.digit_geom(r1(e.x), r1(e.y), r1(e.ry).min(cap), deg.to_radians(), d)
            }
        };
        let free = self.eval(cur, e);
        self.eval_with(cur, e, Some(free.color.map(|c| c.round().clamp(0.0, 255.0))))
    }

    /// 数字の格子の字（GDR-FIT-018）: 中心 (x, y)・大きさ s・まっすぐの字 d の色と Δ（書き出す桁に丸めた色）。
    /// 形は 0.1 単位にそろえてあること。`digit_geom` の下限・上限は通さない（字がマスからはみ出さない）
    pub fn digit_fixed(&self, cur: &[f64], x: f64, y: f64, s: f64, d: u8) -> Shape {
        let dg = self.digit.as_ref().expect("数字の字形の表がありません");
        let e = Geom::Digit { e: Ellipse { x, y, rx: s * dg.glyphs.g[d as usize].hw, ry: s, a: 0.0 }, d };
        let free = self.eval(cur, e);
        self.eval_with(cur, e, Some(free.color.map(|c| c.round().clamp(0.0, 255.0))))
    }

    pub fn apply(&self, cur: &mut [f64], s: &Shape) {
        self.apply_alpha(cur, s, self.params.alpha);
    }

    /// 不透明度を与えて重ねる（クイズの飛び散る演出。探索では使わない）
    pub fn apply_alpha(&self, cur: &mut [f64], s: &Shape, al: f64) {
        let mut v = Vec::new();
        self.cover(&s.e, |i, w| v.push((i, w)));
        for (i, w) in v {
            for q in 0..3 {
                cur[i + q] += al * w * (s.color[q] - cur[i + q]);
            }
        }
    }

    /// 描いてよい画素の差（3 色）の最大
    pub fn max_diff(&self, cur: &[f64]) -> f64 {
        (0..self.w * self.h).filter(|&i| self.mask[i]).flat_map(|i| (0..3).map(move |k| i * 3 + k)).map(|j| (cur[j] - self.px[j]).abs()).fold(0.0, f64::max)
    }

    /// 描いてよい画素での RMSE
    pub fn rmse(&self, cur: &[f64]) -> f64 {
        let (mut e2, mut n) = (0.0, 0.0);
        for i in 0..self.w * self.h {
            if self.mask[i] {
                for q in 0..3 {
                    let d = cur[i * 3 + q] - self.px[i * 3 + q];
                    e2 += d * d;
                }
                n += 3.0;
            }
        }
        if n == 0.0 { 0.0 } else { (e2 / n).sqrt() }
    }
}

/// 動画のコマをまたいで引き継ぐ図形（GDR-FIT-017）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    /// 探索の番号（大きさの上限を決めた番号。1 から）
    pub n: usize,
    /// 図形（色は今のコマに合わせ直したもの）
    pub s: Shape,
    /// 置いたときの、覆う面積あたりの Δ（負）
    pub rate: f64,
}

/// コマをまたぐ図形の列と、探したことのある番号の上の端（GDR-FIT-017）
#[derive(Clone, Debug, Default)]
pub struct Follow {
    /// 重ねた順の図形
    pub list: Vec<Kept>,
    /// ここまでの番号は一度は探した（粒度を下げたら下げる）
    frontier: usize,
}

/// 1 コマの数（試作の測る項目。GDR-FIT-017）
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FollowStats {
    /// 粒度で捨てた数
    pub cut: usize,
    /// 合わせ直しで捨てた数（Δ ≥ 0・しきい）
    pub dropped: usize,
    /// 探した番号の数
    pub searched: usize,
    /// 置いた数
    pub placed: usize,
    /// 合わせ直しの秒
    pub t_fit: f64,
    /// 探索の秒
    pub t_search: f64,
}

/// コマ f の種（コマ 0 は `--seed` そのまま。GDR-FIT-017）
pub fn frame_seed(seed: u64, f: usize) -> u64 {
    if f == 0 { seed } else { mix(mix(seed ^ 0x5EED_F00D) ^ f as u64) }
}

impl Target {
    /// 図形が覆う面積（描いてよい画素の、覆う割合の和）
    pub fn area(&self, g: &Geom) -> f64 {
        let mut a = 0.0;
        self.cover(g, |_, w| a += w);
        a
    }

    /// 形はそのまま、今の絵に合う色を書き出す桁に丸めて求め、Δ を数え直す（GDR-FIT-017・GDR-FIT-005 の B-1）
    pub fn recolor(&self, cur: &[f64], e: Geom) -> Shape {
        let free = self.eval(cur, e);
        self.eval_with(cur, e, Some(free.color.map(|c| c.round().clamp(0.0, 255.0))))
    }

    /// 1 コマぶん図形を引き継ぐ（GDR-FIT-017）。cur は地の色で埋めて渡す。
    /// upto = n(g)。帯は番号が band_lo より大きく upto 以下。renew はしきい（置いたときの面積あたりの Δ の何倍より悪くなったら捨てる）
    #[allow(clippy::too_many_arguments)]
    pub fn follow(&self, fw: &mut Follow, cur: &mut [f64], plan: &Plan, seed: u64, upto: usize, band_lo: usize, renew: f64) -> FollowStats {
        let mut st = FollowStats::default();
        // 1. 粒度に合わせて捨てる
        let before = fw.list.len();
        fw.list.retain(|k| k.n <= upto);
        st.cut = before - fw.list.len();
        fw.frontier = fw.frontier.min(upto);
        // 2・3. 合わせ直す・帯の中でしきいより悪くなったものを捨てる
        let t0 = std::time::Instant::now();
        let mut kept = Vec::with_capacity(fw.list.len());
        for k in &fw.list {
            let c = self.recolor(cur, k.s.e);
            if !(c.delta < 0.0) {
                st.dropped += 1;
                continue;
            }
            if k.n > band_lo {
                let a = self.area(&c.e);
                if a > 0.0 && c.delta / a > renew * k.rate {
                    st.dropped += 1;
                    continue;
                }
            }
            self.apply(cur, &c);
            kept.push(Kept { s: c, ..*k });
        }
        fw.list = kept;
        st.t_fit = t0.elapsed().as_secs_f64();
        // 4. 足す: 帯の中の空いた番号と、まだ探していない番号を若い順に
        let t1 = std::time::Instant::now();
        let mut used = vec![false; upto + 1];
        for k in &fw.list {
            used[k.n] = true;
        }
        let todo: Vec<usize> = (1..=upto).filter(|&n| !used[n] && (n > band_lo || n > fw.frontier)).collect();
        st.searched = todo.len();
        let mut em = ErrMap::new(self, cur);
        for ns in todo.chunks(plan.batch.max(1)) {
            let cands = self.search_round(cur, &em, plan, seed, ns, Fixed::Free);
            let mut order: Vec<usize> = (0..ns.len()).filter(|&i| cands[i].is_some_and(|c| c.delta < 0.0)).collect();
            order.sort_by(|&a, &b| cands[a].unwrap().delta.total_cmp(&cands[b].unwrap().delta).then(a.cmp(&b)));
            let mut boxes: Vec<[f64; 4]> = Vec::new();
            let mut rows: Vec<bool> = vec![false; self.h];
            let mut placed: Vec<Option<Shape>> = vec![None; ns.len()];
            for i in order {
                let c = self.rounded(cur, &cands[i].unwrap());
                if !(c.delta < 0.0) {
                    continue;
                }
                let bx = bbox(&c.e);
                if boxes.iter().any(|o| overlap(o, &bx)) {
                    continue;
                }
                boxes.push(bx);
                self.apply(cur, &c);
                mark_rows(&c.e, &mut rows);
                placed[i] = Some(c);
            }
            em.update(self, cur, &rows);
            // 列には番号の順に足す（同じラウンドの図形は重ならないので、重ねる順は絵に効かない）
            for (i, p) in placed.into_iter().enumerate() {
                if let Some(c) = p {
                    let a = self.area(&c.e);
                    fw.list.push(Kept { n: ns[i], s: c, rate: if a > 0.0 { c.delta / a } else { 0.0 } });
                    st.placed += 1;
                }
            }
        }
        fw.frontier = fw.frontier.max(upto);
        st.t_search = t1.elapsed().as_secs_f64();
        st
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 点 (px, py) が図形の内側か（楕円は式、多角形は辺ごとの外積の符号）
    fn inside(g: &Geom, px: f64, py: f64) -> bool {
        let poly = |v: &[(f64, f64)]| {
            let cr: Vec<f64> = (0..v.len())
                .map(|i| {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    (b.0 - a.0) * (py - a.1) - (b.1 - a.1) * (px - a.0)
                })
                .collect();
            cr.iter().all(|&v| v >= 0.0) || cr.iter().all(|&v| v <= 0.0)
        };
        match g {
            Geom::Ellipse(e) => {
                let (c, s) = (e.a.cos(), e.a.sin());
                let (dx, dy) = (px - e.x, py - e.y);
                let u = (dx * c + dy * s) / e.rx;
                let v = (-dx * s + dy * c) / e.ry;
                u * u + v * v <= 1.0
            }
            Geom::Rect(e) => poly(&e.corners()),
            Geom::Tri(p) => poly(p),
            Geom::Digit { .. } => unreachable!("数字は digit_cover_matches_fine_sampling で確かめる"),
        }
    }

    /// 基準 1: 画素を 64×64 の点に分けて、内側の点の割合を数える
    fn cover_points(t: &Target, g: &Geom) -> std::collections::HashMap<usize, f64> {
        let b = g.bbox();
        let mut out = std::collections::HashMap::new();
        for y in (b[1].floor().max(0.0) as usize)..(b[3].ceil().max(0.0) as usize).min(t.h) {
            for x in (b[0].floor().max(0.0) as usize)..(b[2].ceil().max(0.0) as usize).min(t.w) {
                let mut n = 0;
                for j in 0..64 {
                    for i in 0..64 {
                        if inside(g, x as f64 + (i as f64 + 0.5) / 64.0, y as f64 + (j as f64 + 0.5) / 64.0) {
                            n += 1;
                        }
                    }
                }
                if n > 0 && t.mask[y * t.w + x] {
                    out.insert((y * t.w + x) * 3, n as f64 / 4096.0);
                }
            }
        }
        out
    }

    /// 基準 2: 線を 64 本にして、線ごとの区間の重なりの長さで数える（区間の計算そのものの確かめ）
    fn cover_lines(t: &Target, g: &Geom) -> std::collections::HashMap<usize, f64> {
        let prep = Prep::new(g);
        let b = g.bbox();
        let mut out = std::collections::HashMap::new();
        for y in (b[1].floor().max(0.0) as usize)..(b[3].ceil().max(0.0) as usize).min(t.h) {
            for x in 0..t.w {
                let mut w = 0.0;
                for j in 0..64 {
                    if let Some((lo, hi)) = prep.interval(y as f64 + (j as f64 + 0.5) / 64.0) {
                        w += (hi.min(x as f64 + 1.0) - lo.max(x as f64)).max(0.0);
                    }
                }
                if w > 0.0 && t.mask[y * t.w + x] {
                    out.insert((y * t.w + x) * 3, w / 64.0);
                }
            }
        }
        out
    }

    fn target(w: usize, h: usize, f: impl Fn(usize, usize, usize) -> f64, alpha: f64) -> Target {
        let px = (0..w * h * 3).map(|i| f((i / 3) % w, (i / 3) / w, i % 3)).collect();
        Target { w, h, px, mask: vec![true; w * h], params: Params { alpha, ..Params::default() }, palette: Vec::new(), digit: None }
    }

    fn rand_ellipse(r: &mut Rng, w: usize, h: usize) -> Geom {
        let e = Ellipse {
            x: r.f() * (w as f64 + 40.0) - 20.0,
            y: r.f() * (h as f64 + 40.0) - 20.0,
            rx: 0.5 + r.f() * 60.0 * r.f() * r.f(),
            ry: 0.5 + r.f() * 60.0 * r.f() * r.f(),
            a: r.f() * 2.0 * PI,
        };
        // 3 回に 1 回ずつ、楕円・長方形・三角形（はみ出し・細い形・水平な辺を含む）
        match r.n(3) {
            0 => Geom::Ellipse(e),
            1 => Geom::Rect(e),
            _ => {
                let mut p = [(0.0, 0.0); 3];
                for q in &mut p {
                    *q = (e.x + (r.f() - 0.5) * 80.0 * r.f(), e.y + (r.f() - 0.5) * 80.0 * r.f());
                }
                if r.n(4) == 0 {
                    p[1].1 = p[0].1;
                }
                Geom::Tri(p)
            }
        }
    }

    #[test]
    fn coverage_matches_reference() {
        let mut t = target(120, 90, |_, _, _| 0.0, 0.5);
        let mut r = Rng::new(7);
        for i in 0..t.mask.len() {
            t.mask[i] = r.n(5) != 0;
        }
        let (mut sum, mut cnt) = (0.0, 0usize);
        for _ in 0..300 {
            let g = rand_ellipse(&mut r, t.w, t.h);
            let (pts, lines) = (cover_points(&t, &g), cover_lines(&t, &g));
            // 線 64 本は副標本 64×64 と 0.04 以内（区間の計算が正しい）
            for (i, &w) in &lines {
                assert!((w - pts.get(i).copied().unwrap_or(0.0)).abs() <= 0.04, "{g:?} {i} {w}");
            }
            // S 本の線は 64 本と 1/S 以内
            let mut got = std::collections::HashMap::new();
            t.cover(&g, |i, w| {
                got.insert(i, w);
            });
            for (i, &w) in &got {
                let l = lines.get(i).copied().unwrap_or(0.0);
                assert!((w - l).abs() <= 1.0 / SUB as f64 + 1e-9, "{g:?} {i} {w} {l}");
                sum += w - l;
                cnt += 1;
            }
            for (i, &l) in &lines {
                if !got.contains_key(i) {
                    assert!(l <= 1.0 / SUB as f64 + 1e-9);
                }
            }
        }
        // 片寄りがない
        assert!((sum / cnt as f64).abs() < 0.01, "{}", sum / cnt as f64);
    }

    #[test]
    fn eval_matches_direct() {
        let mut r = Rng::new(11);
        let noise: Vec<f64> = (0..120 * 90 * 3).map(|_| r.f() * 255.0).collect();
        for alpha in [0.5, 0.1, 0.333, 1.0] {
            // 雑音 / 平らな面 / 今の絵が元に近い / 色が切り詰められる
            let cases: Vec<(Target, Vec<f64>)> = vec![
                (target(120, 90, |x, y, c| noise[(y * 120 + x) * 3 + c], alpha), vec![128.0; 120 * 90 * 3]),
                (target(120, 90, |_, _, c| 90.0 + c as f64, alpha), vec![87.0; 120 * 90 * 3]),
                (target(120, 90, |x, y, c| noise[(y * 120 + x) * 3 + c], alpha), noise.iter().map(|v| v + 0.5).collect()),
                (target(120, 90, |x, _, _| if x % 2 == 0 { 255.0 } else { 0.0 }, alpha), vec![250.0; 120 * 90 * 3]),
            ];
            for (t, cur) in &cases {
                for _ in 0..200 {
                    let g = rand_ellipse(&mut r, t.w, t.h);
                    let s = t.eval(cur, g);
                    let mut px = Vec::new();
                    t.cover(&g, |i, w| px.push((i, w)));
                    // 2 回目の走査: 色 col で置いたときの Δ を直接数える
                    let direct = |col: [f64; 3]| {
                        let mut d = 0.0;
                        for &(i, w) in &px {
                            for k in 0..3 {
                                let a = t.px[i + k] - cur[i + k];
                                let b = t.px[i + k] - (cur[i + k] + alpha * w * (col[k] - cur[i + k]));
                                d += b * b - a * a;
                            }
                        }
                        d
                    };
                    let d0 = direct(s.color);
                    let n = px.len() as f64;
                    assert!((s.delta - d0).abs() <= 1e-9 * d0.abs() + 1e-11 * n * 255.0 * 255.0 + 1e-9, "{s:?} {d0}");
                    // 色は最適（0〜255 の中で少しずらすと悪くなる）
                    for k in 0..3 {
                        for dv in [-0.5, 0.5] {
                            let mut c = s.color;
                            c[k] = (c[k] + dv).clamp(0.0, 255.0);
                            assert!(direct(c) >= d0 - 1e-6 * d0.abs().max(1.0), "{s:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn palette_color_minimizes_delta() {
        // パレットのとき、選んだ色は全色の中で Δ が最小で、Δ は apply の前後の差と一致する
        let mut r = Rng::new(21);
        let mut t = target(80, 60, |x, y, c| ((x * 7 + y * 3 + c * 50) % 256) as f64, 0.7);
        t.palette = vec![[10.0, 20.0, 30.0], [200.0, 40.0, 90.0], [128.0, 128.0, 128.0], [250.0, 250.0, 10.0]];
        let mut cur = vec![100.0; 80 * 60 * 3];
        for _ in 0..100 {
            let g = rand_ellipse(&mut r, t.w, t.h);
            let s = t.eval(&cur, g);
            if s.delta == 0.0 {
                continue;
            }
            assert!(t.palette.contains(&s.color));
            for p in &t.palette {
                assert!(t.eval_with(&cur, g, Some(*p)).delta >= s.delta - 1e-6 * s.delta.abs().max(1.0));
            }
            let sse = |c: &[f64]| c.iter().zip(&t.px).map(|(a, b)| (a - b) * (a - b)).sum::<f64>();
            let before = sse(&cur);
            t.apply(&mut cur, &s);
            assert!((sse(&cur) - before - s.delta).abs() <= 1e-9 * before);
        }
    }

    #[test]
    fn delta_matches_apply() {
        let mut r = Rng::new(3);
        let t = target(80, 60, |x, y, c| ((x * 7 + y * 3 + c * 50) % 256) as f64, 0.4);
        let mut cur = vec![100.0; 80 * 60 * 3];
        for _ in 0..200 {
            let e = rand_ellipse(&mut r, t.w, t.h);
            let s = t.eval(&cur, e);
            let sse = |c: &[f64]| c.iter().zip(&t.px).map(|(a, b)| (a - b) * (a - b)).sum::<f64>();
            let before = sse(&cur);
            t.apply(&mut cur, &s);
            let after = sse(&cur);
            assert!((after - before - s.delta).abs() <= 1e-9 * before, "{} {}", after - before, s.delta);
        }
    }

    #[test]
    fn mix_is_splitmix64() {
        // SplitMix64（状態 0）の最初の出力
        assert_eq!(mix(0x9E37_79B9_7F4A_7C15), 0xE220_A839_7B1D_CDAF);
        assert_eq!(seed_for(0, 1, 0), mix(mix(mix(0) ^ 1)));
        assert_ne!(seed_for(1, 1, 0), seed_for(0, 7634, 80));
    }

    fn plan(shapes: usize, batch: usize, threads: usize) -> Plan {
        Plan { shapes, searches: 3, threads, seed: 42, max_r0: 8.0, pow: 3.0, batch }
    }

    fn run_all(t: &Target, p: &Plan) -> (Vec<Option<Shape>>, Vec<f64>, Stats) {
        let mut cur = vec![128.0; t.w * t.h * 3];
        let mut out = Vec::new();
        let st = t
            .run(&mut cur, p, |n, s, _| {
                assert_eq!(n, out.len() + 1);
                out.push(s.copied());
                Ok(())
            })
            .unwrap();
        (out, cur, st)
    }

    /// 10 画素四方の区画ごとに色がばらばらの絵（図形が局所にとどまる）
    fn stripes() -> Target {
        target(160, 120, |x, y, c| (mix(((x / 10) * 100 + y / 10) as u64 * 3 + c as u64) % 256) as f64, 0.5)
    }

    #[test]
    fn kinds_same_result_for_any_threads() {
        // 種類ごとと混ぜるときも、-j によらず同じ。三角形は最小の高さの下限を守る
        for ks in ["triangle", "rect", "mix"] {
            let mut t = stripes();
            t.params.kinds = Kinds::parse(ks).unwrap();
            let one = run_all(&t, &plan(30, 6, 1));
            assert!(one.0.iter().flatten().count() > 5, "{ks}");
            for s in one.0.iter().flatten() {
                if let Geom::Tri(p) = s.e {
                    assert!(min_height(&p) >= MIN_H - 1e-9);
                }
            }
            if ks == "mix" {
                let kinds: std::collections::HashSet<_> = one.0.iter().flatten().map(|s| s.e.kind()).collect();
                assert!(kinds.len() >= 2, "{kinds:?}");
            }
            for j in [3, 8] {
                assert_eq!(one, run_all(&t, &plan(30, 6, j)), "{ks} threads {j}");
            }
        }
    }

    #[test]
    fn same_result_for_any_threads() {
        let t = stripes();
        for batch in [1, 7] {
            // 43 は 7 の倍数でない（最後のラウンドは残りの数）
            let one = run_all(&t, &plan(43, batch, 1));
            assert_eq!(one.0.len(), 43);
            assert!(one.0.iter().flatten().count() > 10);
            for j in [2, 4, 8] {
                assert_eq!(one, run_all(&t, &plan(43, batch, j)), "batch {batch} threads {j}");
            }
        }
    }

    #[test]
    fn grid_is_kept() {
        // 格子（GDR-FIT-015）: 置いた長方形は向き 0・左上と大きさが升目の倍数。升目の市松の絵は差 0 まで描けて止まる
        let g = 4usize;
        let mut t = target(32, 24, |x, y, c| if (x / g + y / g) % 2 == 0 { [220.0, 40.0, 40.0][c] } else { [30.0, 60.0, 200.0][c] }, 1.0);
        t.params.kinds = Kinds::parse("rect").unwrap();
        t.params.grid = g as f64;
        let mut cur = vec![128.0; 32 * 24 * 3];
        let mut shapes = Vec::new();
        let st = t.run(&mut cur, &plan(400, 4, 2), |_, b, _| { if let Some(b) = b { shapes.push(*b); } Ok(()) }).unwrap();
        for s in &shapes {
            let Geom::Rect(e) = s.e else { panic!() };
            let (l, tp, w, h) = (e.x - e.rx, e.y - e.ry, 2.0 * e.rx, 2.0 * e.ry);
            for v in [l, tp, w, h] {
                assert!((v / g as f64 - (v / g as f64).round()).abs() < 1e-9 && e.a == 0.0, "{e:?}");
            }
        }
        assert!(st.stopped.is_some() && t.max_diff(&cur) < 1.0, "{:?} {}", st.stopped, t.max_diff(&cur));
    }

    #[test]
    fn cap_and_circle_are_kept() {
        // 半径の上限と円の縛り（GDR-FIT-013）: 乱択・山登り・丸めの後も守られる
        let mut t = stripes();
        t.params.cap = 4.0;
        t.params.circle = true;
        let (shapes, _, _) = run_all(&t, &plan(40, 4, 2));
        let mut n = 0;
        for s in shapes.iter().flatten() {
            if let Geom::Ellipse(e) = s.e {
                assert!(e.rx <= 4.0 && e.ry <= 4.0 && e.rx == e.ry, "{e:?}");
                n += 1;
            }
        }
        assert!(n > 5);
    }

    #[test]
    fn late_searches_use_one_try() {
        // GDR-FIT-012: 最大の半径が下の限りに着いた後だけ、s ≥ 1 の探索は乱択 LATE_TRIES。前半と s = 0 は今のまま
        let p = Plan { shapes: 1000, searches: 4, threads: 1, seed: 0, max_r0: 100.0, pow: 2.0, batch: 1 };
        let late = (1..=1000).find(|&n| p.max_r(n) <= MAX_R_FLOOR).unwrap();
        assert!(late > 1 && late < 1000);
        assert_eq!(p.tries(late - 1, 1, 60), 60);
        assert_eq!(p.tries(late, 0, 60), 60);
        assert_eq!((p.tries(late, 1, 60), p.tries(1000, 3, 60)), (LATE_TRIES, LATE_TRIES));
    }

    #[test]
    fn stops_when_close_everywhere() {
        // 2 色の平たい絵は、上限より前に、評価の RMSE が STOP_RMSE 以下・差がどこでも STOP_DIFF 以下になって止まる（GDR-FIT-010）
        let t = target(30, 20, |x, _, c| if x < 12 { [200.0, 40.0, 40.0][c] } else { [30.0, 90.0, 160.0][c] }, 0.5);
        let mut cur = vec![128.0; 30 * 20 * 3];
        let mut last = 0;
        // ラウンドの終わりの絵ごとに、条件を満たしたか（最後の番号で見る）
        let mut met = Vec::new();
        let st = t
            .run(&mut cur, &plan(3000, 4, 2), |n, _, now| {
                last = n;
                if n % 4 == 0 {
                    met.push((n, t.max_diff(now) <= STOP_DIFF && t.rmse(now) <= STOP_RMSE));
                }
                Ok(())
            })
            .unwrap();
        let n = st.stopped.expect("止まらなかった");
        assert!(n < 3000 && last == n, "{n} {last}");
        assert!(t.max_diff(&cur) <= STOP_DIFF && t.rmse(&cur) <= STOP_RMSE);
        // 止めたラウンドより前のラウンドの終わりでは、条件を満たしていない（止めどころが条件どおり）
        assert!(met.iter().all(|&(k, ok)| k == n || !ok), "{met:?}");
        // 縞の絵（写真の代わり）は止まらない
        assert!(run_all(&stripes(), &plan(43, 7, 1)).2.stopped.is_none());
    }

    #[test]
    fn elongation_is_kept() {
        // 細長さの下限（GDR-FIT-008）: 置いた楕円は、丸めた後も長い半径 ≥ 短い半径 × elong（rx が長い軸）
        let mut t = stripes();
        t.params.elong = 4.0;
        t.params.min_r = 1.5;
        let (shapes, _, _) = run_all(&t, &plan(30, 4, 2));
        let mut n = 0;
        for s in shapes.iter().flatten() {
            if let Geom::Ellipse(e) = s.e {
                assert!(e.rx >= e.ry * 4.0 - 1e-9 && e.ry >= 1.5, "{e:?}");
                n += 1;
            }
        }
        assert!(n > 5);
    }

    #[test]
    fn batch_one_is_sequential() {
        // M = 1 は、1 枚ずつ探して置く動きと同じ
        let t = stripes();
        let p = plan(30, 1, 3);
        let mut cur = vec![128.0; t.w * t.h * 3];
        let mut seq = Vec::new();
        for n in 1..=p.shapes {
            let b = t.search_best(&cur, &p, n).map(|b| t.rounded(&cur, &b)).filter(|b| b.delta < 0.0);
            if let Some(b) = &b {
                t.apply(&mut cur, b);
            }
            seq.push(b);
        }
        let got = run_all(&t, &p);
        assert_eq!((got.0, got.1), (seq, cur));
    }

    #[test]
    fn round_deltas_add_up() {
        // 1 ラウンドで置いた図形の Δ の和は、前後の二乗誤差の差に等しい（重ならなければ独立）
        let t = stripes();
        let p = plan(24, 24, 4);
        let (shapes, cur, st) = run_all(&t, &p);
        let sse = |c: &[f64]| c.iter().zip(&t.px).map(|(a, b)| (a - b) * (a - b)).sum::<f64>();
        let before = sse(&vec![128.0; t.w * t.h * 3]);
        let sum: f64 = shapes.iter().flatten().map(|s| s.delta).sum();
        assert!(st.placed > 1);
        assert!((sse(&cur) - before - sum).abs() <= 1e-9 * before);
    }

    #[test]
    fn disjoint_boxes_have_disjoint_pixels() {
        let t = target(200, 150, |_, _, _| 0.0, 0.5);
        let mut r = Rng::new(5);
        for _ in 0..3000 {
            let (a, b) = (rand_ellipse(&mut r, t.w, t.h), rand_ellipse(&mut r, t.w, t.h));
            if overlap(&bbox(&a), &bbox(&b)) {
                continue;
            }
            // 覆われた割合では、箱を画素の境目まで広げて判定する（GDR-FIT-005）
            let mut pa = std::collections::HashSet::new();
            t.cover(&a, |i, _| {
                pa.insert(i);
            });
            t.cover(&b, |i, _| assert!(!pa.contains(&i), "{a:?} {b:?}"));
        }
    }

    #[test]
    fn errmap_update_matches_rebuild() {
        let t = stripes();
        let mut cur = vec![100.0; t.w * t.h * 3];
        let mut em = ErrMap::new(&t, &cur);
        let mut r = Rng::new(9);
        for _ in 0..50 {
            let s = t.eval(&cur, rand_ellipse(&mut r, t.w, t.h));
            let mut rows = vec![false; t.h];
            t.apply(&mut cur, &s);
            mark_rows(&s.e, &mut rows);
            em.update(&t, &cur, &rows);
        }
        let fresh = ErrMap::new(&t, &cur);
        assert_eq!((em.cum, em.rows), (fresh.cum, fresh.rows));
    }

    #[test]
    fn errmap_samples_only_where_wrong() {
        let mut t = target(30, 20, |_, _, _| 50.0, 0.5);
        // 差があるのは (7, 3) と (20, 15) だけ。(20, 15) は描いてはいけない画素
        t.px[(3 * 30 + 7) * 3] = 200.0;
        t.px[(15 * 30 + 20) * 3] = 200.0;
        t.mask[15 * 30 + 20] = false;
        let cur = vec![50.0; 30 * 20 * 3];
        let em = ErrMap::new(&t, &cur);
        let mut r = Rng::new(1);
        for _ in 0..200 {
            assert_eq!(em.sample(&mut r), Some((7, 3)));
        }
        let flat = ErrMap::new(&t, &t.px.clone());
        assert_eq!(flat.sample(&mut r), None);
    }

    /// 人工の字形（穴・同じ向きの入れ子・重なる輪郭・斜めの辺）の表。10 字とも同じ形
    fn odd_digits(seq: &str) -> std::sync::Arc<crate::digit::Digits> {
        let mut t = String::new();
        for d in 0..10 {
            // 外の四角・逆向きの穴・同じ向きの入れ子・はみ出して重なる三角
            t += &format!("G {d}\nM 0 0\nL 100 0\nL 100 200\nL 0 200\nZ\nM 20 20\nL 20 80\nL 80 80\nL 80 20\nZ\nM 30 120\nL 70 120\nL 70 180\nL 30 180\nZ\nM 60 90\nL 140 150\nL 60 190\nZ\n");
        }
        let g = crate::glyph::Glyphs::parse(&t, "test", 4).unwrap();
        std::sync::Arc::new(crate::digit::Digits::new(g, seq, 50).unwrap())
    }

    /// 点が字形の中か（非零の巻き数。細かい点で数える基準）
    fn inside_edges(ed: &[(f64, f64, f64, f64)], x: f64, y: f64) -> bool {
        let mut wn = 0;
        for &(x0, y0, x1, y1) in ed {
            if (y0 <= y) != (y1 <= y) {
                let xi = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
                if xi < x {
                    wn += if y1 > y0 { 1 } else { -1 };
                }
            }
        }
        wn != 0
    }

    #[test]
    fn digit_cover_matches_fine_sampling() {
        let mut t = target(40, 40, |_, _, _| 0.0, 0.5);
        t.digit = Some(odd_digits("free"));
        for (i, &(x, y, s, a)) in [(20.0, 20.0, 12.0, 0.0), (17.3, 21.9, 15.5, 0.7), (3.0, 35.0, 9.0, 2.5)].iter().enumerate() {
            let d = i as u8;
            let g = Geom::Digit { e: Ellipse { x, y, rx: s * t.digit.as_ref().unwrap().glyphs.g[0].hw, ry: s, a }, d };
            let ed = crate::glyph::edges(&t.digit.as_ref().unwrap().glyphs.g[0], x, y, s, a);
            let mut got = vec![0.0; 40 * 40];
            t.cover(&g, |i, w| got[i / 3] += w);
            // 基準: 線は覆う割合と同じ 6 本、x は 400 等分の点
            for py in 0..40 {
                for px in 0..40 {
                    let mut n = 0;
                    for yc in SUB_Y {
                        for k in 0..400 {
                            if inside_edges(&ed, px as f64 + (k as f64 + 0.5) / 400.0, py as f64 + yc) {
                                n += 1;
                            }
                        }
                    }
                    let want = n as f64 / (SUB * 400) as f64;
                    assert!((got[py * 40 + px] - want).abs() < 0.01, "({px}, {py}): {} と {want}", got[py * 40 + px]);
                }
            }
        }
    }

    #[test]
    fn digit_order_places_in_sequence() {
        let mut t = target(48, 32, |x, y, k| if (x / 6 + y / 6 + k) % 2 == 0 { 230.0 } else { 20.0 }, 0.5);
        t.params.kinds = Kinds::parse("digit").unwrap();
        t.params.digit_min = 2.0;
        t.digit = Some(odd_digits("31415"));
        let mut ds = Vec::new();
        let mut cur = vec![128.0; 48 * 32 * 3];
        t.run(&mut cur, &plan(40, 4, 3), |_, b, _| {
            if let Some(Shape { e: Geom::Digit { d, .. }, .. }) = b {
                ds.push(*d);
            }
            Ok(())
        })
        .unwrap();
        assert!(ds.len() > 10);
        for (i, d) in ds.iter().enumerate() {
            assert_eq!(*d, [3, 1, 4, 1, 5][i % 5]);
        }
    }

    /// 文の順を置き終えたら図形で補う（GDR-FIT-021）: 並びの字が順に、その後は補う種類だけ。補う間は --batch が効き、スレッドの数によらない
    #[test]
    fn fill_after_sequence() {
        let run = |threads: usize| {
            let mut t = target(48, 32, |x, y, k| if (x / 6 + y / 6 + k) % 2 == 0 { 230.0 } else { 20.0 }, 0.5);
            t.params.kinds = Kinds::parse("digit").unwrap();
            t.params.digit_min = 2.0;
            let mut d = (*odd_digits("314")).clone();
            d.fill = Some(Kinds::parse("rect,triangle").unwrap());
            t.digit = Some(std::sync::Arc::new(d));
            let mut out = Vec::new();
            let mut cur = vec![128.0; 48 * 32 * 3];
            let mut p = plan(30, 4, threads);
            p.batch = 4;
            t.run(&mut cur, &p, |_, b, _| {
                if let Some(b) = b {
                    out.push(b.e);
                }
                Ok(())
            })
            .unwrap();
            out
        };
        let a = run(1);
        assert_eq!(a, run(3));
        let digits: Vec<u8> = a.iter().filter_map(|e| if let Geom::Digit { d, .. } = e { Some(*d) } else { None }).collect();
        assert_eq!(digits, vec![3, 1, 4]);
        assert!(a[..3].iter().all(|e| matches!(e, Geom::Digit { .. })));
        assert!(a.len() > 10 && a[3..].iter().all(|e| matches!(e, Geom::Rect(_) | Geom::Tri(_))));
        assert!(a.iter().any(|e| matches!(e, Geom::Rect(_))) && a.iter().any(|e| matches!(e, Geom::Tri(_))));
    }
}
