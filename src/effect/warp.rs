//! 揺らす族（GDR-ANIM-018）: 背景の写真そのものを、範囲の内側の画素だけずらして描き直す。縁へ向けてずれを 0 にする。
//! mirage は細かい波で陽炎のように揺らし（上ほど弱く）、ripple は雫の丸い波が広がる所を散らす（事象）。

use super::{count, omega, Ctx, Fx, Rng};
use std::f64::consts::TAU;

struct Drop {
    t0: f64,
    x: f64,
    y: f64,
}

pub struct Warp {
    ripple: bool,
    base: Vec<u8>,
    w: usize,
    h: usize,
    /// 範囲の外接の四角（整数）と、画素ごとの重み（縁で 0 へ。mirage は上ほど弱く）
    bx: (usize, usize, usize, usize),
    wt: Vec<f32>,
    u: f64,
    p: f64,
    amp: f64,
    ws: [f64; 3],
    ph: [f64; 3],
    drops: Vec<Drop>,
}

/// 1 チャンネルの箱のぼかし（横と縦）
fn blur(v: &mut [f32], w: usize, h: usize, r: usize) {
    let mut tmp = vec![0f32; v.len()];
    for y in 0..h {
        let row = &v[y * w..(y + 1) * w];
        let mut acc = 0f32;
        let n = (2 * r + 1) as f32;
        for x in 0..w + r {
            if x < w {
                acc += row[x];
            }
            if x >= 2 * r + 1 && x - (2 * r + 1) < w {
                acc -= row[x - (2 * r + 1)];
            }
            if x >= r && x - r < w {
                tmp[y * w + x - r] = acc / n;
            }
        }
    }
    for x in 0..w {
        let mut acc = 0f32;
        let n = (2 * r + 1) as f32;
        for y in 0..h + r {
            if y < h {
                acc += tmp[y * w + x];
            }
            if y >= 2 * r + 1 && y - (2 * r + 1) < h {
                acc -= tmp[(y - (2 * r + 1)) * w + x];
            }
            if y >= r && y - r < h {
                v[(y - r) * w + x] = acc / n;
            }
        }
    }
}

pub const DROP: f64 = 2.5;

impl Warp {
    pub fn new(c: &Ctx) -> Warp {
        let (pl, o) = (&c.pl, &c.o);
        let u = pl.u();
        let (_, p) = o.frames();
        let ripple = c.name == "ripple";
        let (x0, y0, x1, y1) = c.region.bbox;
        let bx = (x0.max(0.0) as usize, y0.max(0.0) as usize, (x1 as usize).min(pl.fw), (y1 as usize).min(pl.fh));
        let (bw, bh) = (bx.2.saturating_sub(bx.0), bx.3.saturating_sub(bx.1));
        let mut wt = vec![0f32; bw * bh];
        for y in 0..bh {
            for x in 0..bw {
                wt[y * bw + x] = f32::from(u8::from(c.region.mask[(y + bx.1) * pl.fw + x + bx.0]));
            }
        }
        let rb = ((10.0 * u).round() as usize).max(1);
        blur(&mut wt, bw, bh, rb);
        blur(&mut wt, bw, bh, rb);
        for y in 0..bh {
            for x in 0..bw {
                let i = y * bw + x;
                let inside = c.region.mask[(y + bx.1) * pl.fw + x + bx.0];
                let k = if inside { (2.0 * wt[i] - 1.0).clamp(0.0, 1.0) } else { 0.0 };
                let up = if ripple { 1.0 } else { ((y as f32 + 0.5) / bh.max(1) as f32).powf(0.8) };
                wt[i] = k * up;
            }
        }
        let mut g = Rng(o.seed, 0, 121);
        let ph = [g.f() * TAU, g.f() * TAU, g.f() * TAU];
        let drops = if ripple {
            let n = count(0.8 * p * o.amount, g.f()).max(1);
            (0..n)
                .map(|i| {
                    let mut r = Rng(o.seed, i as u64, 122);
                    let (x, y) = c.region.sample(&mut r);
                    Drop { t0: ((i as f64 + r.f()) * p / n as f64).rem_euclid(p), x, y }
                })
                .collect()
        } else {
            vec![]
        };
        Warp {
            ripple,
            base: c.base.to_vec(),
            w: pl.fw,
            h: pl.fh,
            bx,
            wt,
            u,
            p,
            amp: if ripple { 4.0 } else { 3.0 * o.amount } * u,
            ws: [omega(p, 1.2), omega(p, 0.7), omega(p, 0.9)],
            ph,
            drops,
        }
    }

    /// 背景を (x, y) で双一次に読む（絵の外は端を延ばす）
    fn sample(&self, x: f64, y: f64) -> [f64; 3] {
        let (w, h) = (self.w, self.h);
        let x = x.clamp(0.0, (w - 1) as f64);
        let y = y.clamp(0.0, (h - 1) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f64, y - y0 as f64);
        let at = |x: usize, y: usize, k: usize| self.base[(y * w + x) * 3 + k] as f64;
        [0, 1, 2].map(|k| {
            let a = at(x0, y0, k) * (1.0 - fx) + at(x1, y0, k) * fx;
            let b = at(x0, y1, k) * (1.0 - fx) + at(x1, y1, k) * fx;
            a * (1.0 - fy) + b * fy
        })
    }
}

impl Fx for Warp {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let (bx0, by0, bx1, by1) = self.bx;
        let bw = bx1.saturating_sub(bx0);
        let u = self.u;
        if !self.ripple {
            let (ky1, ky2, ky3) = (TAU / (18.0 * u), TAU / (7.0 * u), TAU / (11.0 * u));
            let kx = TAU / (60.0 * u);
            for y in by0..by1 {
                for x in bx0..bx1 {
                    let k = self.wt[(y - by0) * bw + (x - bx0)] as f64;
                    if k <= 0.0 {
                        continue;
                    }
                    let (xf, yf) = (x as f64, y as f64);
                    let dx = self.amp * k * (0.7 * (ky1 * yf + self.ws[0] * t + self.ph[0]).sin() + 0.3 * (ky2 * yf - self.ws[1] * t + kx * xf + self.ph[1]).sin());
                    let dy = 0.35 * self.amp * k * (ky3 * yf + kx * xf - self.ws[2] * t + self.ph[2]).sin();
                    let c = self.sample(xf + dx, yf + dy);
                    let o = (y * self.w + x) * 3;
                    for i in 0..3 {
                        buf[o + i] = c[i].round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
            return;
        }
        // 波紋: 動いている雫ごとに、輪の所の写真を外へずらし、明るさを変える
        let (v, wr, lam) = (70.0 * u, 10.0 * u, 12.0 * u);
        for d in &self.drops {
            let a = (t - d.t0).rem_euclid(self.p);
            if a > DROP {
                continue;
            }
            let fade = (1.0 - a / DROP).powi(2) * (a / 0.15).min(1.0);
            let r = v * a;
            let reach = r + 3.0 * wr;
            let (x0, x1) = (((d.x - reach).max(bx0 as f64)) as usize, ((d.x + reach).min(bx1 as f64 - 1.0)).max(0.0) as usize);
            let (y0, y1) = (((d.y - reach).max(by0 as f64)) as usize, ((d.y + reach).min(by1 as f64 - 1.0)).max(0.0) as usize);
            for y in y0..=y1.max(y0) {
                for x in x0..=x1.max(x0) {
                    if x >= bx1 || y >= by1 {
                        continue;
                    }
                    let k = self.wt[(y - by0) * bw + (x - bx0)] as f64;
                    if k <= 0.0 {
                        continue;
                    }
                    let (ex, ey) = (x as f64 + 0.5 - d.x, y as f64 + 0.5 - d.y);
                    let dist = ex.hypot(ey).max(1e-6);
                    let env = (-((dist - r) / wr).powi(2)).exp() * fade * k;
                    if env < 0.01 {
                        continue;
                    }
                    let ph = TAU * (dist - r) / lam;
                    let disp = self.amp * env * ph.sin();
                    let c = self.sample(x as f64 + ex / dist * disp, y as f64 + ey / dist * disp);
                    let db = 22.0 * env * ph.cos();
                    let o = (y * self.w + x) * 3;
                    for i in 0..3 {
                        buf[o + i] = (c[i] + db).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    fn note(&self) -> String {
        if self.ripple { format!("波紋 {} 回", self.drops.len()) } else { "陽炎 1".into() }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::loops;
    use super::*;

    #[test]
    fn warps_loop() {
        for name in ["mirage", "ripple"] {
            loops(name, &[]);
        }
        let mut v = vec![0f32; 25];
        v[12] = 25.0;
        blur(&mut v, 5, 5, 1);
        assert!((v.iter().sum::<f32>() - 25.0).abs() < 1e-3 && (v[12] - 25.0 / 9.0).abs() < 1e-4);
    }
}
