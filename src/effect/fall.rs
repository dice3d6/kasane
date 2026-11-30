//! 降る族（GDR-ANIM-018）: 画面全体に新しく作る粒。粒ごとの道と輪で、速さは狙いのまま・周期のあと並びが元に重なる。
//! シャボン玉だけは現れてから消える（下から昇ってはじける）。

use super::{count, draw, omega, rgb_of, velocity, Ctx, Fx, Rng};
use std::f64::consts::TAU;

/// 粒ごとの道: 入り口・向き・道の長さ・輪の長さ・並べる数・速さ・位相
#[derive(Clone, Copy, Debug)]
pub struct Path {
    ex: f64,
    ey: f64,
    ux: f64,
    uy: f64,
    l0: f64,
    ring: f64,
    copies: usize,
    v: f64,
    s0: f64,
}

impl Path {
    /// 速さ (vx, vy) で、点 (qx, qy) を通る道を、四角 [lo, hi] の中で作る（周期 p）
    pub fn new(qx: f64, qy: f64, vx: f64, vy: f64, lo: (f64, f64), hi: (f64, f64), p: f64, phase: f64) -> Path {
        let v = vx.hypot(vy).max(1e-6);
        let (ux, uy) = (vx / v, vy / v);
        // 道が四角を通る区間 [smin, smax]（四角の板で切る）
        let (mut smin, mut smax) = (f64::MIN, f64::MAX);
        for (q, d, a, b) in [(qx, ux, lo.0, hi.0), (qy, uy, lo.1, hi.1)] {
            if d.abs() < 1e-12 {
                continue;
            }
            let (s1, s2) = ((a - q) / d, (b - q) / d);
            smin = smin.max(s1.min(s2));
            smax = smax.min(s1.max(s2));
        }
        let l0 = (smax - smin).max(1.0);
        let vp = v * p;
        let (ring, copies) = if vp >= l0 {
            let k = (vp / l0).floor().max(1.0);
            (vp / k, 1)
        } else {
            let m = (l0 / vp).ceil();
            (m * vp, m as usize)
        };
        Path { ex: qx + smin * ux, ey: qy + smin * uy, ux, uy, l0, ring, copies, v, s0: phase * ring }
    }

    /// 時刻 t に見えている粒の位置（道の上の位置 s も）
    pub fn at(&self, t: f64, p: f64, mut f: impl FnMut(f64, f64, usize)) {
        for j in 0..self.copies {
            let s = (self.s0 + self.v * t + j as f64 * self.v * p).rem_euclid(self.ring);
            if s <= self.l0 {
                f(self.ex + s * self.ux, self.ey + s * self.uy, j);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Snow,
    Rain,
    Confetti,
    Storm,
}

struct Flake {
    path: Path,
    /// 大きさ（半径・長さなど）・副の大きさ・濃さ
    a: f64,
    b: f64,
    al: f64,
    sway: f64,
    sw: f64,
    flip_w: f64,
    rot0: f64,
    rot_w: f64,
    ph: f64,
    col: [f64; 3],
}

/// 雪・雨・紙吹雪・桜吹雪
pub struct Fall {
    kind: Kind,
    f: Vec<Flake>,
    period: f64,
    fw: usize,
    fh: usize,
}

impl Fall {
    pub fn new(c: &Ctx) -> Fall {
        let kind = match c.name {
            "rain" => Kind::Rain,
            "confetti" => Kind::Confetti,
            "sakura-storm" => Kind::Storm,
            _ => Kind::Snow,
        };
        let (pl, o) = (&c.pl, &c.o);
        let u = pl.u();
        let (_, period) = o.frames();
        let (fw, fh) = (pl.fw as f64, pl.fh as f64);
        let area = fw * fh / (1080.0 * 1920.0);
        let n0 = match kind {
            Kind::Snow => 300.0,
            Kind::Rain => 320.0,
            Kind::Confetti => 260.0,
            Kind::Storm => 500.0,
        };
        let mut g = Rng(o.seed, 0, 31);
        let n = count(n0 * o.amount * area, g.f());
        let mut f = Vec::with_capacity(n);
        for i in 0..n {
            let mut r = Rng(o.seed, i as u64, 32);
            let d = r.f().powi(2);
            let (vx, mut vy, a, b, al, sway, margin, col);
            match kind {
                Kind::Snow => {
                    let fall = (60.0 + 160.0 * d) * u;
                    (vx, vy) = velocity(o.wind, 40.0 * (0.5 + d) * u, fall);
                    vy = vy.max(0.3 * fall);
                    a = (1.5 + 6.5 * d) * u;
                    b = 0.0;
                    al = 0.45 + 0.5 * d;
                    sway = (6.0 + 24.0 * d) * u;
                    margin = a + sway + 4.0;
                    col = [248.0, 250.0, 255.0];
                }
                Kind::Rain => {
                    (vx, vy) = velocity(o.wind, 300.0 * (0.5 + d) * u, (1700.0 + 900.0 * d) * u);
                    vy = vy.max(800.0 * u);
                    a = (40.0 + 60.0 * d) * u;
                    b = (0.8 + 0.8 * d) * u;
                    al = 0.3 + 0.3 * d;
                    sway = 0.0;
                    margin = a + 4.0;
                    col = [230.0, 238.0, 250.0];
                }
                Kind::Confetti => {
                    let fall = (70.0 + 110.0 * d) * u;
                    (vx, vy) = velocity(o.wind, 50.0 * (0.5 + d) * u, fall);
                    vy = vy.max(0.3 * fall);
                    a = (6.0 + 6.0 * d) * u;
                    b = (3.0 + 2.5 * d) * u;
                    al = 0.95;
                    sway = (15.0 + 35.0 * d) * u;
                    margin = a + sway + 4.0;
                    col = c.colors[(r.f() * c.colors.len() as f64) as usize % c.colors.len().max(1)];
                }
                Kind::Storm => {
                    (vx, vy) = velocity(o.wind, (450.0 + 450.0 * d) * u, (60.0 + 120.0 * d) * u);
                    a = (5.0 + 7.0 * d) * u;
                    b = a * r.r(0.5, 0.7);
                    al = 0.85;
                    sway = (15.0 + 30.0 * d) * u;
                    margin = a + sway + 4.0;
                    col = [255.0, r.r(190.0, 220.0), r.r(205.0, 230.0)];
                }
            }
            let (lo, hi) = ((-margin, -margin), (fw + margin, fh + margin));
            let (qx, qy) = (r.r(lo.0, hi.0), r.r(lo.1, hi.1));
            let path = Path::new(qx, qy, vx, vy, lo, hi, period, r.f());
            f.push(Flake {
                path,
                a,
                b,
                al,
                sway,
                sw: omega(period, r.r(2.0, 4.0)),
                flip_w: omega(period, r.r(0.25, 0.6)),
                rot0: r.f() * 360.0,
                rot_w: omega(period, r.r(0.8, 3.0)) * if r.f() < 0.5 { -1.0 } else { 1.0 },
                ph: r.f() * TAU,
                col,
            });
        }
        Fall { kind, f, period, fw: pl.fw, fh: pl.fh }
    }
}

impl Fx for Fall {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let (w, h) = (self.fw, self.fh);
        for p in &self.f {
            let (nx, ny) = (-p.path.uy, p.path.ux);
            let s = p.sway * (p.sw * t + p.ph).sin();
            p.path.at(t, self.period, |x, y, _| {
                let (x, y) = (x + nx * s, y + ny * s);
                match self.kind {
                    Kind::Snow => draw::disc(buf, w, h, x, y, p.a, 0.4, p.col, p.al, false),
                    Kind::Rain => draw::streak(buf, w, h, (x - p.path.ux * p.a, y - p.path.uy * p.a), (x, y), p.b, p.col, (0.0, p.al), false),
                    Kind::Confetti => {
                        let fl = (p.flip_w * t + p.ph).cos();
                        let col = if fl < 0.0 { p.col.map(|v| v * 0.78) } else { p.col };
                        draw::rect(buf, w, h, (x, y, p.a * fl.abs().max(0.12), p.b, p.rot0 + p.rot_w.to_degrees() * t, p.al), col);
                    }
                    Kind::Storm => {
                        let fl = (p.flip_w * t + p.ph).cos().abs().max(0.15);
                        draw::ellipse(buf, w, h, (x, y, p.a * fl, p.b, p.rot0 + p.rot_w.to_degrees() * t, p.al), p.col);
                    }
                }
            });
        }
    }
    fn note(&self) -> String {
        let what = match self.kind {
            Kind::Snow => "雪片",
            Kind::Rain => "雨の筋",
            Kind::Confetti => "紙",
            Kind::Storm => "花びら",
        };
        format!("{what}の道 {}", self.f.len())
    }
}

struct Bubble {
    x: f64,
    y: f64,
    t0: f64,
    life: f64,
    vx: f64,
    vy: f64,
    sway: f64,
    sf: f64,
    ph: f64,
    r: f64,
    hue: f64,
}

/// シャボン玉: 下の外に現れてふわふわ昇り、寿命の終わりにはじけて消える
pub struct Bubbles {
    b: Vec<Bubble>,
    period: f64,
    u: f64,
    fw: usize,
    fh: usize,
}

impl Bubbles {
    pub fn new(c: &Ctx) -> Bubbles {
        let (pl, o) = (&c.pl, &c.o);
        let u = pl.u();
        let (_, period) = o.frames();
        let area = pl.fw as f64 * pl.fh as f64 / (1080.0 * 1920.0);
        let mut g = Rng(o.seed, 0, 41);
        let n = count(22.0 * o.amount * area * period / 8.0, g.f());
        let b = (0..n)
            .map(|i| {
                let mut r = Rng(o.seed, i as u64, 42);
                let rad = (12.0 + 30.0 * r.f().powi(2)) * u;
                let (vx, vy) = velocity(o.wind, r.r(10.0, 35.0) * u, -r.r(45.0, 120.0) * u);
                Bubble {
                    x: r.f() * pl.fw as f64,
                    y: pl.fh as f64 * r.r(0.55, 1.0) + rad,
                    t0: r.f() * period,
                    life: r.r(6.0, 9.8),
                    vx,
                    vy,
                    sway: r.r(10.0, 40.0) * u,
                    sf: r.r(0.6, 1.4),
                    ph: r.f() * TAU,
                    r: rad,
                    hue: r.f() * 360.0,
                }
            })
            .collect();
        Bubbles { b, period, u, fw: pl.fw, fh: pl.fh }
    }
}

/// 玉の縁（光を足す。色相が縁に沿って移ろう）と膜（半透明）
fn bubble(buf: &mut [u8], w: usize, h: usize, cx: f64, cy: f64, r: f64, hue: f64, al: f64, u: f64) {
    let rim = (0.07 * r).max(1.2 * u);
    let pad = r + 3.0 * rim;
    if cx + pad < 0.0 || cy + pad < 0.0 || cx - pad > w as f64 || cy - pad > h as f64 || w == 0 || h == 0 {
        return;
    }
    let (x0, x1) = ((cx - pad).max(0.0) as usize, (cx + pad).min(w as f64 - 1.0) as usize);
    let (y0, y1) = ((cy - pad).max(0.0) as usize, (cy + pad).min(h as f64 - 1.0) as usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let d = dx.hypot(dy);
            let ang = dy.atan2(dx);
            let col = rgb_of(hue + 140.0 * ang.sin(), 0.55, 1.0);
            let o = (y * w + x) * 3;
            if d < r {
                draw::blend(buf, o, col, 0.06 * al);
            }
            let k = (-((d - r) / rim).powi(2)).exp();
            if k > 0.01 {
                draw::add(buf, o, col, 0.45 * al * k);
            }
        }
    }
    draw::disc(buf, w, h, cx - 0.38 * r, cy - 0.42 * r, 0.16 * r, 0.8, [255.0; 3], 0.6 * al, true);
}

impl Fx for Bubbles {
    fn draw(&self, buf: &mut [u8], t: f64) {
        for p in &self.b {
            let a = (t - p.t0).rem_euclid(self.period);
            if a > p.life {
                continue;
            }
            let x = p.x + p.vx * a + p.sway * (p.ph + a * p.sf).sin();
            let y = p.y + p.vy * a;
            let pop = ((a - (p.life - 0.15)) / 0.15).clamp(0.0, 1.0);
            let al = (a / 0.4).min(1.0) * (1.0 - pop);
            let hue = p.hue + 40.0 * a;
            bubble(buf, self.fw, self.fh, x, y, p.r * (1.0 + 0.2 * pop), hue, al, self.u);
        }
    }
    fn note(&self) -> String {
        format!("シャボン玉 {}", self.b.len())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::loops;
    use super::*;

    #[test]
    fn paths_keep_speed_and_loop() {
        // 速さは狙いのまま。周期のあと、見えている粒の位置の並びが元に重なる。継ぎ目は四角の外
        for (v, p) in [(133.0, 15.0), (40.0, 10.0), (900.0, 23.4)] {
            let path = Path::new(50.0, 80.0, 0.0, v, (-10.0, -10.0), (110.0, 210.0), p, 0.37);
            assert!((path.v - v).abs() < 1e-9);
            let pts = |t: f64| {
                let mut out = vec![];
                path.at(t, p, |x, y, _| out.push(((x * 1e6).round() as i64, (y * 1e6).round() as i64)));
                out.sort();
                out
            };
            for t in [0.0, 1.3, 4.0] {
                assert_eq!(pts(t), pts(t + p), "v {v} p {p}");
            }
            // 見えている粒は道の上（四角の中）
            path.at(2.0, p, |_, y, _| assert!((-10.0 - 1e-6..=210.0 + 1e-6).contains(&y)));
        }
        for name in ["snow", "rain", "confetti", "sakura-storm", "bubbles"] {
            loops(name, &[]);
        }
    }
}
