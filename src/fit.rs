//! 図形を 1 枚置くごとに、元の絵との差がいちばん減る楕円（位置・大きさ・向き）と色を探す。
//! 色は形が決まれば最小二乗で一意に決まるので、探すのは形だけ（乱択 60 個から山登り）。
//! 色と誤差の変化は、楕円の内側の 5 つの和から式で求める（GDR-FIT-001）。
//! 1 枚ごとの探索の数は固定し、スレッドは速さだけに効かせる（GDR-PERF-001）。

use std::f64::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse {
    pub x: f64,
    pub y: f64,
    pub rx: f64,
    pub ry: f64,
    /// 向き（ラジアン）
    pub a: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub e: Ellipse,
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
    fn n(&mut self, k: u64) -> u64 {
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
}

impl Default for Params {
    fn default() -> Self {
        Params { alpha: 0.5, tries: 60, patience: 120 }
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
}

impl Plan {
    /// 図形 n（1 から）の最大の半径。初めは大きく、だんだん細かく
    pub fn max_r(&self, n: usize) -> f64 {
        (self.max_r0 * (1.0 - n as f64 / self.shapes as f64).powf(1.5)).max(3.0)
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
    /// 楕円の内側（画素の中心で判定）を行ごとの区間で返す。f(y, x0, x1) の x1 は含まない（GDR-FIT-001 §4.2）
    #[inline]
    pub fn spans<F: FnMut(usize, usize, usize)>(&self, e: &Ellipse, mut f: F) {
        let (si, co) = e.a.sin_cos();
        let (irx2, iry2) = (1.0 / (e.rx * e.rx), 1.0 / (e.ry * e.ry));
        let a = co * co * irx2 + si * si * iry2;
        let bk = 2.0 * co * si * (irx2 - iry2);
        let dk = si * si * irx2 + co * co * iry2;
        let hy = (e.rx * e.rx * si * si + e.ry * e.ry * co * co).sqrt();
        let y0 = ((e.y - hy - 0.5).ceil() as i64).max(0);
        let y1 = ((e.y + hy - 0.5).floor() as i64).min(self.h as i64 - 1);
        let inv2a = 0.5 / a;
        for y in y0..=y1 {
            let dy = y as f64 + 0.5 - e.y;
            let b = bk * dy;
            let d = dk * dy * dy - 1.0;
            let disc = b * b - 4.0 * a * d;
            if disc < 0.0 {
                continue;
            }
            let sq = disc.sqrt();
            let lo = (-b - sq) * inv2a;
            let hi = (-b + sq) * inv2a;
            let xa = ((e.x + lo - 0.5).ceil() as i64).max(0);
            let xb = ((e.x + hi - 0.5).floor() as i64).min(self.w as i64 - 1);
            if xa <= xb {
                f(y as usize, xa as usize, xb as usize + 1);
            }
        }
    }

    /// 楕円の内側で、描いてよい画素の添字（RGB の先頭）を返す
    #[inline]
    pub fn each<F: FnMut(usize)>(&self, e: &Ellipse, mut f: F) {
        self.spans(e, |y, x0, x1| {
            let row = y * self.w;
            for x in x0..x1 {
                if self.mask[row + x] {
                    f((row + x) * 3);
                }
            }
        });
    }

    /// 楕円の色と Δ を、内側の 5 つの和から式で求める（GDR-FIT-001 §4.1）。
    /// 桁落ちを減らすため、t と c から 128 を引いてから和を取る（Δ は平行移動で変わらない）
    pub fn eval(&self, cur: &[f64], e: Ellipse) -> Shape {
        const O: f64 = 128.0;
        let al = self.params.alpha;
        let (mut st, mut sc, mut stc, mut scc) = ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3]);
        let mut n = 0usize;
        self.each(&e, |i| {
            for k in 0..3 {
                let t = self.px[i + k] - O;
                let c = cur[i + k] - O;
                st[k] += t;
                sc[k] += c;
                stc[k] += t * c;
                scc[k] += c * c;
            }
            n += 1;
        });
        if n == 0 {
            return Shape { e, color: [0.0; 3], delta: 0.0 };
        }
        let nf = n as f64;
        let mut color = [0.0; 3];
        let mut d = 0.0;
        for k in 0..3 {
            let col = ((st[k] - (1.0 - al) * sc[k]) / (al * nf) + O).clamp(0.0, 255.0);
            color[k] = col;
            let cc = col - O;
            let sa = st[k] - sc[k];
            let sac = stc[k] - scc[k];
            d += 2.0 * al * (sac - cc * sa) + al * al * (scc[k] - 2.0 * cc * sc[k] + nf * cc * cc);
        }
        Shape { e, color, delta: d }
    }

    fn random(&self, r: &mut Rng, max_r: f64) -> Ellipse {
        Ellipse {
            x: r.f() * self.w as f64,
            y: r.f() * self.h as f64,
            rx: 1.0 + r.f() * max_r,
            ry: 1.0 + r.f() * max_r,
            a: r.f() * PI,
        }
    }

    /// 1 回の探索（乱択から山登り）。state は乱数の状態
    pub fn search(&self, cur: &[f64], state: u64, max_r: f64) -> Shape {
        let mut r = Rng::new(state);
        let mut best = Shape { e: Ellipse { x: 0., y: 0., rx: 1., ry: 1., a: 0. }, color: [0.; 3], delta: f64::INFINITY };
        for _ in 0..self.params.tries {
            let t = self.eval(cur, self.random(&mut r, max_r));
            if t.delta < best.delta {
                best = t;
            }
        }
        let mut miss = 0;
        while miss < self.params.patience {
            let mut e = best.e;
            match r.n(3) {
                0 => {
                    e.x += r.norm() * 4.0;
                    e.y += r.norm() * 4.0;
                }
                1 => {
                    e.rx = (e.rx + r.norm() * 3.0).max(1.0);
                    e.ry = (e.ry + r.norm() * 3.0).max(1.0);
                }
                _ => e.a += r.norm() * 0.3,
            }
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

    /// 図形 n の探索を K 回行い、(Δ, s) でいちばん良いものを返す。結果はスレッドの数によらない
    pub fn search_best(&self, cur: &[f64], plan: &Plan, n: usize) -> Option<Shape> {
        let k = plan.searches.max(1);
        let max_r = plan.max_r(n);
        let next = AtomicUsize::new(0);
        let work = || {
            let mut best: Option<(Shape, usize)> = None;
            loop {
                let s = next.fetch_add(1, Ordering::Relaxed);
                if s >= k {
                    break;
                }
                let t = self.search(cur, seed_for(plan.seed, n as u64, s as u64), max_r);
                if better(&t, s, &best) {
                    best = Some((t, s));
                }
            }
            best
        };
        let threads = plan.threads.clamp(1, k);
        let results: Vec<Option<(Shape, usize)>> = if threads == 1 {
            vec![work()]
        } else {
            std::thread::scope(|sc| {
                let hs: Vec<_> = (0..threads).map(|_| sc.spawn(work)).collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            })
        };
        let mut best = None;
        for (t, s) in results.into_iter().flatten() {
            if better(&t, s, &best) {
                best = Some((t, s));
            }
        }
        best.map(|(t, _)| t)
    }

    /// 図形を計画どおり置いていく。step(n, 置いた図形, 今の絵) を図形ごとに呼ぶ
    pub fn run<F>(&self, cur: &mut [f64], plan: &Plan, mut step: F) -> Result<(), String>
    where
        F: FnMut(usize, Option<&Shape>, &[f64]) -> Result<(), String>,
    {
        for n in 1..=plan.shapes {
            let best = self.search_best(cur, plan, n).filter(|b| b.delta < 0.0);
            if let Some(b) = &best {
                self.apply(cur, b);
            }
            step(n, best.as_ref(), cur)?;
        }
        Ok(())
    }

    pub fn apply(&self, cur: &mut [f64], s: &Shape) {
        let al = self.params.alpha;
        let mut idx = Vec::new();
        self.each(&s.e, |i| idx.push(i));
        for i in idx {
            for q in 0..3 {
                cur[i + q] = cur[i + q] * (1.0 - al) + s.color[q] * al;
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 変更前の総当たり（外接正方形のすべての画素を調べる）
    fn each_brute(t: &Target, e: &Ellipse) -> Vec<usize> {
        let (c, s) = (e.a.cos(), e.a.sin());
        let r = e.rx.max(e.ry);
        let x0 = ((e.x - r) as i64).max(0) as usize;
        let y0 = ((e.y - r) as i64).max(0) as usize;
        let x1 = (((e.x + r) as i64) + 1).clamp(0, t.w as i64) as usize;
        let y1 = (((e.y + r) as i64) + 1).clamp(0, t.h as i64) as usize;
        let (irx, iry) = (1.0 / e.rx, 1.0 / e.ry);
        let mut out = Vec::new();
        for y in y0..y1 {
            let dy = y as f64 + 0.5 - e.y;
            for x in x0..x1 {
                let dx = x as f64 + 0.5 - e.x;
                let u = (dx * c + dy * s) * irx;
                let v = (-dx * s + dy * c) * iry;
                if u * u + v * v <= 1.0 && t.mask[y * t.w + x] {
                    out.push((y * t.w + x) * 3);
                }
            }
        }
        out
    }

    /// 変更前の 2 回の走査
    fn eval_brute(t: &Target, cur: &[f64], e: Ellipse) -> Shape {
        let al = t.params.alpha;
        let idx = each_brute(t, &e);
        if idx.is_empty() {
            return Shape { e, color: [0.0; 3], delta: 0.0 };
        }
        let mut sum = [0.0; 3];
        for &i in &idx {
            for k in 0..3 {
                sum[k] += (t.px[i + k] - cur[i + k] * (1.0 - al)) / al;
            }
        }
        let color = sum.map(|s| (s / idx.len() as f64).clamp(0.0, 255.0));
        let mut d = 0.0;
        for &i in &idx {
            for k in 0..3 {
                let nv = cur[i + k] * (1.0 - al) + color[k] * al;
                let a = t.px[i + k] - cur[i + k];
                let b = t.px[i + k] - nv;
                d += b * b - a * a;
            }
        }
        Shape { e, color, delta: d }
    }

    fn target(w: usize, h: usize, f: impl Fn(usize, usize, usize) -> f64, alpha: f64) -> Target {
        let px = (0..w * h * 3).map(|i| f((i / 3) % w, (i / 3) / w, i % 3)).collect();
        Target { w, h, px, mask: vec![true; w * h], params: Params { alpha, ..Params::default() } }
    }

    fn rand_ellipse(r: &mut Rng, w: usize, h: usize) -> Ellipse {
        Ellipse {
            x: r.f() * (w as f64 + 40.0) - 20.0,
            y: r.f() * (h as f64 + 40.0) - 20.0,
            rx: 1.0 + r.f() * 60.0 * r.f(),
            ry: 1.0 + r.f() * 60.0 * r.f(),
            a: r.f() * 2.0 * PI,
        }
    }

    #[test]
    fn spans_match_brute() {
        let mut t = target(220, 165, |_, _, _| 0.0, 0.5);
        let mut r = Rng::new(7);
        for i in 0..t.mask.len() {
            t.mask[i] = r.n(5) != 0;
        }
        for _ in 0..3000 {
            let e = rand_ellipse(&mut r, t.w, t.h);
            let mut got = Vec::new();
            t.each(&e, |i| got.push(i));
            assert_eq!(got, each_brute(&t, &e), "{e:?}");
        }
    }

    #[test]
    fn eval_matches_brute() {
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
                for _ in 0..300 {
                    let e = rand_ellipse(&mut r, t.w, t.h);
                    let (a, b) = (t.eval(cur, e), eval_brute(t, cur, e));
                    let n = each_brute(t, &e).len() as f64;
                    for k in 0..3 {
                        assert!((a.color[k] - b.color[k]).abs() < 1e-6, "{a:?} {b:?}");
                    }
                    assert!((a.delta - b.delta).abs() <= 1e-9 * b.delta.abs() + 1e-11 * n * 255.0 * 255.0, "{a:?} {b:?}");
                }
            }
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

    #[test]
    fn same_result_for_any_threads() {
        let t = target(60, 45, |x, y, c| ((x * 5 + y * 9 + c * 70) % 256) as f64, 0.5);
        let shapes = |threads| {
            let plan = Plan { shapes: 40, searches: 5, threads, seed: 42, max_r0: 20.0 };
            let mut cur = vec![128.0; 60 * 45 * 3];
            let mut out = Vec::new();
            t.run(&mut cur, &plan, |_, s, _| {
                out.push(s.copied());
                Ok(())
            })
            .unwrap();
            (out, cur)
        };
        let one = shapes(1);
        assert!(one.0.iter().flatten().count() > 10);
        for j in [2, 4, 8] {
            assert_eq!(one, shapes(j), "threads {j}");
        }
    }
}
