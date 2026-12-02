//! 野火の燃える音（GDR-IO-023）: 火が届く時刻の表から燃えている広さ A(t) を求め、パチパチ（数が A に比べる短い弾け）・
//! ゴー（大きさが √A に比べる低い雑音）・火が付く音（段の火・飛び火で膨らんで消える雑音）を混ぜる。描く前に 1 本のスレッドで作る。
//! 合図の表（火・飛び火・いちばん燃えている時刻・段の終わり）も作る。

use crate::synth::{whoosh, WhooshCfg};
use std::f64::consts::{PI, TAU};

/// ならしの基準（既定の 1 段の平均の燃えている割合 = 既定の burn ÷ 既定の燃え広がる時間）と上限
const A0: f64 = 0.45 / 9.5;
const A_MAX: f64 = 4.0;

/// 段の燃え方（音のため）
pub struct StageBurn {
    /// 画素の火が届く時刻（昇順）
    tc: Vec<f64>,
    pub burn: f64,
    /// 火の時刻・終わりの時刻
    pub start: f64,
    pub end: f64,
    /// 重ねた段の現れ方（火の時刻からこの秒で 0 → 1。重ねないなら None）
    pub fade_in: Option<f64>,
    /// 飛び火の時刻（本火を除く）
    pub spots: Vec<f64>,
}

impl StageBurn {
    pub fn new(tc: &[f64], burn: f64, start: f64, end: f64, fade_in: Option<f64>, spots: Vec<f64>) -> StageBurn {
        let mut tc = tc.to_vec();
        tc.sort_by(f64::total_cmp);
        StageBurn { tc, burn, start, end, fade_in, spots }
    }

    /// 燃えている画素の割合 A(t) = F(t) − F(t − burn)（現れ方を掛ける）
    pub fn area(&self, t: f64) -> f64 {
        let n = self.tc.len().max(1) as f64;
        let f = |x: f64| self.tc.partition_point(|&v| v <= x) as f64;
        let a = (f(t) - f(t - self.burn)) / n;
        a * self.presence(t)
    }

    fn presence(&self, t: f64) -> f64 {
        match self.fade_in {
            Some(d) if d > 0.0 => {
                let x = ((t - self.start) / d).clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            }
            _ => 1.0,
        }
    }
}

/// ならした燃えている広さ A' = min(4, ΣA ÷ A0)
pub fn norm_area(stages: &[StageBurn], t: f64) -> f64 {
    (stages.iter().map(|s| s.area(t)).sum::<f64>() / A0).min(A_MAX)
}

/// 音の値（表から）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundCfg {
    pub volume: f64,
    pub crackle: f64,
    pub roar: f64,
    pub roar_tone: f64,
    pub ignite: f64,
}

/// 小さな乱数（音のための番号。絵の乱数と別）
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x5f1e_50dd_a11c_e0de)
    }
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn noise(&mut self) -> f64 {
        self.next() * 2.0 - 1.0
    }
}

/// 2 次の帯域通過（RBJ）の係数
fn bandpass(f: f64, q: f64, rate: f64) -> [f64; 5] {
    let w = TAU * f / rate;
    let al = w.sin() / (2.0 * q);
    let a0 = 1.0 + al;
    [al / a0, 0.0, -al / a0, -2.0 * w.cos() / a0, (1.0 - al) / a0]
}

/// 燃える音（左右を交互・total 標本 × 2 ch・rate Hz）。弾けの数も返す
pub fn render(stages: &[StageBurn], c: &SoundCfg, seed: u64, rate: u32, total: usize) -> (Vec<f32>, usize) {
    let r = rate as f64;
    let mut out = vec![0.0f64; total * 2];
    let ap: Vec<f64> = (0..total).map(|k| norm_area(stages, k as f64 / r)).collect();
    let mut rng = Rng::new(seed);
    // ゴー: 雑音を roar-tone で 1 次の低域通過 2 回、実効値を 1 にならし、√A' とゆらぎを掛ける
    if c.roar > 0.0 {
        let a = 1.0 - (-TAU * c.roar_tone / r).exp();
        for ch in 0..2 {
            let mut nz = Rng::new(seed.wrapping_add(17 + ch as u64));
            let (mut p, mut q) = (0.0, 0.0);
            let mut v: Vec<f64> = (0..total)
                .map(|_| {
                    p += a * (nz.noise() - p);
                    q += a * (p - q);
                    q
                })
                .collect();
            let rms = (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt().max(1e-12);
            let ph = [rng.next() * TAU, rng.next() * TAU, rng.next() * TAU];
            for (k, x) in v.iter_mut().enumerate() {
                let t = k as f64 / r;
                let fl = 1.0 + 0.25 * (0.5 * (TAU * 0.7 * t + ph[0]).sin() + 0.3 * (TAU * 1.9 * t + ph[1]).sin() + 0.2 * (TAU * 2.9 * t + ph[2]).sin());
                out[k * 2 + ch] += *x / rms * c.roar * 0.15 * ap[k].sqrt() * fl;
            }
        }
    }
    // パチパチ: 率 crackle × 40 × A' の積分 Λ の上に、指数分布の間隔で弾けを置く
    let mut pops = 0;
    if c.crackle > 0.0 {
        let mut lam = 0.0;
        let mut next = -(1.0 - rng.next()).ln();
        for k in 0..total {
            lam += c.crackle * 40.0 * ap[k] / r;
            while lam >= next {
                next += -(1.0 - rng.next()).ln();
                pops += 1;
                let len = 0.002 + 0.010 * rng.next();
                let n = (len * r * 3.0) as usize;
                let bp = bandpass(1000.0 + 5000.0 * rng.next(), 1.5, r);
                let amp = 0.25 * (0.3 + 0.7 * rng.next());
                let th = (rng.next() + 0.5) * PI / 4.0;
                let (gl, gr) = (th.cos() * 2f64.sqrt(), th.sin() * 2f64.sqrt());
                let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
                // 帯を通すと山が小さくなるので、通す前の雑音を 4 倍に
                for i in 0..n.min(total - k) {
                    let x = 4.0 * rng.noise() * (-(i as f64) / (len * r / 3.0)).exp();
                    let y = bp[0] * x + bp[1] * x1 + bp[2] * x2 - bp[3] * y1 - bp[4] * y2;
                    (x2, x1, y2, y1) = (x1, x, y1, y);
                    out[(k + i) * 2] += y * amp * gl;
                    out[(k + i) * 2 + 1] += y * amp * gr;
                }
            }
        }
    }
    // 火が付く音: 段の火（0.8）と飛び火（× 0.4）で、雑音が膨らんで消える（箱の音の作り。雑音の種は固定）
    if c.ignite > 0.0 {
        let w = whoosh(&WhooshCfg { len: 0.5, tone_low: 0.02, tone_high: 0.27, pan: 0.0 }, rate, 2);
        for s in stages {
            let fires = std::iter::once((s.start, 0.8)).chain(s.spots.iter().map(|&t| (t, 0.32)));
            for (t, g) in fires {
                let k0 = (t * r).round().max(0.0) as usize;
                let g = g * c.ignite * s.presence(t + 0.25);
                for (i, v) in w.iter().enumerate() {
                    let o = k0 * 2 + i;
                    if o < out.len() {
                        out[o] += *v as f64 * g;
                    }
                }
            }
        }
    }
    (out.iter().map(|&v| (v * c.volume) as f32).collect(), pops)
}

/// 合図の表の行（時刻・種類・強さ）: 段の火・飛び火・いちばん燃えている時刻・段の終わり。時刻は初めて映るコマの時刻（GDR-ANIM-029）
pub fn cues(stages: &[StageBurn]) -> Vec<(f64, &'static str, f64)> {
    let frame = |t: f64| (t * super::FPS - 1e-9).ceil().max(0.0) / super::FPS;
    let mut rows = Vec::new();
    for s in stages {
        rows.push((frame(s.start), "ignite", 1.0));
        rows.extend(s.spots.iter().map(|&t| (frame(t), "spot", 0.4)));
        // いちばん燃えている時刻（コマごとに見る）
        let (mut bt, mut ba) = (s.start, 0.0);
        let mut f = (s.start * super::FPS) as usize;
        while (f as f64) / super::FPS < s.end {
            let t = f as f64 / super::FPS;
            let a = s.area(t);
            if a > ba {
                (bt, ba) = (t, a);
            }
            f += 1;
        }
        rows.push((frame(bt), "peak", (ba / A0).min(1.0)));
        rows.push((frame(s.end), "end", 1.0));
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(n: usize, start: f64, spread: f64) -> StageBurn {
        let tc: Vec<f64> = (0..n).map(|i| start + spread * i as f64 / n as f64).collect();
        StageBurn::new(&tc, 0.45, start, start + spread + 4.0, None, vec![start + spread * 0.6])
    }

    #[test]
    fn area_and_norm() {
        // 火の前と燃え尽きた後は 0・途中は burn ÷ spread・画素の数によらない・既定の速さで A' = 1
        let (a, b) = (stage(10000, 1.0, 9.5), stage(400, 1.0, 9.5));
        assert!(a.area(0.5) == 0.0 && a.area(12.0) == 0.0);
        assert!((a.area(5.0) - 0.45 / 9.5).abs() < 1e-3 && (a.area(5.0) - b.area(5.0)).abs() < 3e-3);
        assert!((norm_area(&[a], 5.0) - 1.0).abs() < 0.03);
        // 速く燃えると大きく（上限 4）
        assert_eq!(norm_area(&[stage(10000, 1.0, 1.0)], 1.5), 4.0);
    }

    #[test]
    fn sound() {
        let st = [stage(4000, 1.0, 9.5)];
        let c = SoundCfg { volume: 1.0, crackle: 1.0, roar: 1.0, roar_tone: 140.0, ignite: 1.0 };
        let total = 48000 * 16;
        let (v, pops) = render(&st, &c, 3, 48000, total);
        assert_eq!(v.len(), total * 2);
        // 弾けの数の期待は ∫ 40 A' dt ≒ 40 × 9.5
        assert!((pops as f64 - 380.0).abs() < 80.0, "{pops}");
        // 同じ種で同じ音・火の前（0.5 秒）は無音
        assert_eq!(render(&st, &c, 3, 48000, total).0, v);
        assert!(v[..48000].iter().all(|&x| x == 0.0));
        // ゴーだけ・0 で無音
        let quiet = SoundCfg { crackle: 0.0, ignite: 0.0, roar: 0.0, ..c };
        assert!(render(&st, &quiet, 3, 48000, total).0.iter().all(|&x| x == 0.0));
        let roar = SoundCfg { crackle: 0.0, ignite: 0.0, ..c };
        let rv = render(&st, &roar, 3, 48000, total).0;
        let rms = |a: usize, b: usize| (rv[a * 96000..b * 96000].iter().map(|&x| (x as f64).powi(2)).sum::<f64>() / ((b - a) * 96000) as f64).sqrt();
        assert!(rms(4, 6) > 0.08 && rms(4, 6) < 0.25, "{}", rms(4, 6));
    }

    #[test]
    fn cue_rows() {
        let st = [stage(4000, 1.0, 9.5)];
        let rows = cues(&st);
        let kinds: Vec<&str> = rows.iter().map(|r| r.1).collect();
        let mut sorted = kinds.clone();
        sorted.sort();
        assert_eq!(sorted, vec!["end", "ignite", "peak", "spot"]);
        assert!(rows.windows(2).all(|w| w[0].0 <= w[1].0) && rows[0] == (1.0, "ignite", 1.0) && rows.last().unwrap().1 == "end");
        assert!((rows.last().unwrap().0 - 14.5).abs() < 1e-9);
    }
}
