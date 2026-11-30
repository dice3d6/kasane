//! 光る族（GDR-ANIM-018）: 範囲の中に新しく作るもの（光・生き物・虹）。周期の整数分の 1 の波と事象（時刻で起きるもの）でループする。

use super::{count, draw, omega, rgb_of, Ctx, Fx, Region, Rng};
use std::f64::consts::TAU;

/// 事象の時刻（周期を n に等分してから、間隔の jitter 割だけずらす）
fn event_times(n: usize, p: f64, r: &mut Rng, jitter: f64) -> Vec<f64> {
    (0..n).map(|k| ((k as f64 + 0.5 + jitter * (r.f() - 0.5)) * p / n as f64).rem_euclid(p)).collect()
}

/// 範囲の面積の、試作の画面の半分（1080×960）に対する比
fn area_k(rg: &Region, u: f64) -> f64 {
    let n = rg.mask.iter().filter(|&&b| b).count() as f64;
    (n / (u * u * 1080.0 * 960.0)).max(0.05)
}

fn pick(cs: &[[f64; 3]], r: &mut Rng) -> [f64; 3] {
    cs[((r.f() * cs.len() as f64) as usize).min(cs.len() - 1)]
}

fn mix(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k)
}

pub fn build(c: &Ctx) -> Box<dyn Fx> {
    match c.name {
        "fireworks" => Box::new(Fireworks::new(c)),
        "fireflies" | "sparkle" | "stars" => Box::new(Points::new(c)),
        "aurora" => Box::new(Aurora::new(c)),
        "rainbow" => Box::new(Rainbow::new(c)),
        "meteor" | "meteor-shower" => Box::new(Meteors::new(c)),
        "lightning" => Box::new(Lightning::new(c)),
        "moon" => Box::new(Moon::new(c)),
        "sun" => Box::new(Sun::new(c)),
        _ => Box::new(Butterflies::new(c)),
    }
}

/// 共通: 周期・縮尺・画面
#[derive(Clone, Copy)]
struct Fr {
    p: f64,
    u: f64,
    w: usize,
    h: usize,
}

impl Fr {
    fn of(c: &Ctx) -> Fr {
        Fr { p: c.o.frames().1, u: c.pl.u(), w: c.pl.fw, h: c.pl.fh }
    }
}

// ---- 花火 ----

struct Shell {
    t0: f64,
    cx: f64,
    cy: f64,
    by: f64,
    col: [f64; 3],
    sparks: Vec<(f64, f64, f64, f64)>,
}

struct Fireworks {
    f: Fr,
    s: Vec<Shell>,
}

const RISE: f64 = 0.7;
const BURST: f64 = 2.2;

impl Fireworks {
    fn new(c: &Ctx) -> Fireworks {
        let f = Fr::of(c);
        let mut g = Rng(c.o.seed, 0, 51);
        let n = count(0.35 * f.p * c.o.amount, g.f()).max(1);
        let times = event_times(n, f.p, &mut g, 0.6);
        let s = times
            .into_iter()
            .enumerate()
            .map(|(i, t0)| {
                let mut r = Rng(c.o.seed, i as u64, 52);
                let (cx, cy) = c.region.sample(&mut r);
                let col = pick(&c.colors, &mut r);
                let v0 = r.r(220.0, 320.0) * f.u;
                let m = 70;
                let sparks = (0..m).map(|k| (TAU * (k as f64 + r.f() * 0.6) / m as f64, v0 * r.r(0.85, 1.0), r.f() * TAU, r.r(18.0, 30.0))).collect();
                Shell { t0, cx, cy, by: c.region.bbox.3, col, sparks }
            })
            .collect();
        Fireworks { f, s }
    }
}

impl Fx for Fireworks {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let Fr { p, u, w, h } = self.f;
        for s in &self.s {
            let a = (t - s.t0).rem_euclid(p);
            if a < RISE {
                // 打ち上げ: 範囲の下の端から開く所へ
                let k = a / RISE;
                let k = 1.0 - (1.0 - k) * (1.0 - k);
                let y = s.by + (s.cy - s.by) * k;
                draw::glow(buf, w, h, s.cx, y, 2.5 * u, [255.0, 220.0, 170.0], 0.5);
                draw::streak(buf, w, h, (s.cx, y + 40.0 * u), (s.cx, y), 0.8 * u, [255.0, 200.0, 150.0], (0.0, 0.5), true);
                continue;
            }
            let b = a - RISE;
            if b > BURST {
                continue;
            }
            let fade = (1.0 - b / BURST).powf(1.5);
            let core = mix(s.col, [255.0; 3], 0.55);
            for &(ang, v, ph, tw) in &s.sparks {
                let pos = |b: f64| {
                    let d = v * (1.0 - (-2.2 * b).exp()) / 2.2;
                    (s.cx + ang.cos() * d, s.cy + ang.sin() * d + 0.5 * 60.0 * u * b * b)
                };
                let (x, y) = pos(b);
                let twk = if b > 1.2 { 0.6 + 0.4 * (tw * b + ph).sin() } else { 1.0 };
                let br = fade * twk;
                let (tx, ty) = pos((b - 0.12).max(0.0));
                draw::streak(buf, w, h, (tx, ty), (x, y), 0.9 * u, s.col, (0.0, 0.45 * br), true);
                draw::glow(buf, w, h, x, y, 5.0 * u, s.col, 0.45 * br);
                draw::disc(buf, w, h, x, y, 1.3 * u, 0.8, core, 0.9 * br, true);
            }
        }
    }
    fn note(&self) -> String {
        format!("花火 {} 発", self.s.len())
    }
}

// ---- 蛍・光の粒・星空（点の光） ----

#[derive(Clone, Copy, PartialEq)]
enum PKind {
    Firefly,
    Sparkle,
    Star,
}

struct Pt {
    x: f64,
    y: f64,
    ax: (f64, f64, f64, f64),
    ay: (f64, f64, f64, f64),
    w1: f64,
    w2: f64,
    wb: f64,
    ph: f64,
    size: f64,
    col: [f64; 3],
    hue: f64,
}

struct Points {
    k: PKind,
    f: Fr,
    pts: Vec<Pt>,
    hue_w: f64,
}

impl Points {
    fn new(c: &Ctx) -> Points {
        let f = Fr::of(c);
        let k = match c.name {
            "fireflies" => PKind::Firefly,
            "sparkle" => PKind::Sparkle,
            _ => PKind::Star,
        };
        let base = match k {
            PKind::Firefly => 30.0,
            PKind::Sparkle => 120.0,
            PKind::Star => 260.0,
        };
        let mut g = Rng(c.o.seed, 0, 61);
        let n = count(base * c.o.amount * area_k(&c.region, f.u), g.f()).max(3);
        let u = f.u;
        let pts = (0..n)
            .map(|i| {
                let mut r = Rng(c.o.seed, i as u64, 62);
                let (x, y) = c.region.sample(&mut r);
                let (amp1, amp2) = match k {
                    PKind::Firefly => (r.r(30.0, 90.0) * u, r.r(10.0, 30.0) * u),
                    PKind::Sparkle => (r.r(10.0, 30.0) * u, r.r(4.0, 10.0) * u),
                    PKind::Star => (0.0, 0.0),
                };
                let m = r.f().powi(3);
                let size = match k {
                    PKind::Firefly => r.r(1.5, 2.3) * u,
                    PKind::Sparkle => r.r(1.0, 2.0) * u,
                    PKind::Star => (0.5 + 2.0 * m) * u,
                };
                let col = match k {
                    PKind::Firefly => c.colors[0],
                    PKind::Sparkle => [255.0; 3],
                    PKind::Star => pick(&[[255.0, 255.0, 255.0], [215.0, 228.0, 255.0], [255.0, 240.0, 210.0]], &mut r),
                };
                Pt {
                    x,
                    y,
                    ax: (amp1, r.f() * TAU, amp2, r.f() * TAU),
                    ay: (0.6 * amp1, r.f() * TAU, 0.6 * amp2, r.f() * TAU),
                    w1: omega(f.p, r.r(6.0, 14.0)),
                    w2: omega(f.p, r.r(3.0, 6.0)),
                    wb: omega(
                        f.p,
                        match k {
                            PKind::Firefly => r.r(2.5, 5.0),
                            PKind::Sparkle => r.r(1.5, 3.5),
                            PKind::Star => r.r(0.8, 3.0),
                        },
                    ),
                    ph: r.f() * TAU,
                    size,
                    col,
                    hue: r.f() * 360.0,
                }
            })
            .collect();
        Points { k, f, pts, hue_w: omega(f.p, 6.0) }
    }
}

impl Fx for Points {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let Fr { u, w, h, .. } = self.f;
        for q in &self.pts {
            let x = q.x + q.ax.0 * (q.w1 * t + q.ax.1).sin() + q.ax.2 * (q.w2 * t + q.ax.3).sin();
            let y = q.y + q.ay.0 * (q.w1 * t + q.ay.1).cos() + q.ay.2 * (q.w2 * t + q.ay.3).cos();
            let s = (q.wb * t + q.ph).sin();
            match self.k {
                PKind::Firefly => {
                    let br = s.max(0.0).powi(2);
                    draw::glow(buf, w, h, x, y, 7.0 * u, q.col, 0.55 * br);
                    draw::disc(buf, w, h, x, y, q.size, 0.8, mix(q.col, [255.0, 255.0, 220.0], 0.6), br, true);
                }
                PKind::Sparkle => {
                    let tw = s.max(0.0).powi(6);
                    let br = 0.15 + 0.85 * tw;
                    let col = rgb_of(q.hue + self.hue_w.to_degrees() * t, 0.6, 1.0);
                    draw::glow(buf, w, h, x, y, 2.5 * u, col, 0.5 * br);
                    draw::disc(buf, w, h, x, y, q.size, 0.8, mix(col, [255.0; 3], 0.5), br, true);
                    if tw > 0.3 {
                        let l = 12.0 * u * tw;
                        draw::streak(buf, w, h, (x - l, y), (x + l, y), 0.5 * u, col, (0.6 * tw, 0.6 * tw), true);
                        draw::streak(buf, w, h, (x, y - l), (x, y + l), 0.5 * u, col, (0.6 * tw, 0.6 * tw), true);
                    }
                }
                PKind::Star => {
                    let br = 0.65 + 0.35 * s;
                    draw::disc(buf, w, h, x, y, q.size, 1.0, q.col, br, true);
                    if q.size > 1.7 * u {
                        draw::glow(buf, w, h, x, y, 2.2 * q.size, q.col, 0.25 * br);
                    }
                }
            }
        }
    }
    fn note(&self) -> String {
        let what = match self.k {
            PKind::Firefly => "蛍",
            PKind::Sparkle => "光の粒",
            PKind::Star => "星",
        };
        format!("{what} {}", self.pts.len())
    }
}

// ---- オーロラ ----

struct Aurora {
    f: Fr,
    rg: Region,
    cols: [[f64; 3]; 3],
    ws: [f64; 4],
    ks: [f64; 4],
    ph: [f64; 4],
}

impl Aurora {
    fn new(c: &Ctx) -> Aurora {
        let f = Fr::of(c);
        let mut r = Rng(c.o.seed, 0, 71);
        let cs = &c.colors;
        let cols = [cs[0], cs[1 % cs.len()], cs[2 % cs.len()]];
        let wd = c.region.width().max(1.0);
        Aurora {
            f,
            rg: c.region.clone(),
            cols,
            ws: [omega(f.p, 8.0), omega(f.p, 5.0), omega(f.p, 6.0), omega(f.p, 4.0)],
            ks: [TAU * 1.3 / wd, TAU * 2.7 / wd, TAU * 3.0 / wd, TAU * 5.5 / wd],
            ph: [r.f() * TAU, r.f() * TAU, r.f() * TAU, r.f() * TAU],
        }
    }
}

impl Fx for Aurora {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let Fr { w, .. } = self.f;
        let (x0, y0, x1, y1) = self.rg.bbox;
        let hh = (y1 - y0).max(1.0);
        let (ws, ks, ph) = (self.ws, self.ks, self.ph);
        for x in x0 as usize..(x1 as usize).min(w) {
            let xf = x as f64;
            let base = y0 + hh * (0.62 + 0.12 * (ks[0] * xf + ws[0] * t + ph[0]).sin() + 0.06 * (ks[1] * xf - ws[1] * t + ph[1]).sin());
            let ray = 0.5 + 0.5 * (0.6 * (ks[2] * xf + ws[2] * t + ph[2]).sin() + 0.4 * (ks[3] * xf - ws[3] * t + ph[3]).sin());
            let ray = 0.35 + 0.65 * ray.clamp(0.0, 1.0).powf(1.2);
            let edge = ((xf - x0) / (0.12 * (x1 - x0))).min((x1 - xf) / (0.12 * (x1 - x0))).clamp(0.0, 1.0);
            let amp = 0.7 * ray * edge;
            if amp < 0.01 {
                continue;
            }
            for y in y0 as usize..y1 as usize {
                if !self.rg.mask[y * w + x] {
                    continue;
                }
                let yf = y as f64;
                let v = if yf < base { (-(base - yf) / (0.45 * hh)).exp() } else { (-((yf - base) / (0.04 * hh)).powi(2)).exp() };
                let a = amp * v;
                if a < 0.01 {
                    continue;
                }
                let up = ((base - yf) / (0.6 * hh)).clamp(0.0, 1.0);
                let col = if up < 0.5 { mix(self.cols[0], self.cols[1], up * 2.0) } else { mix(self.cols[1], self.cols[2], up * 2.0 - 1.0) };
                draw::add(buf, (y * w + x) * 3, col, a);
            }
        }
    }
    fn note(&self) -> String {
        "オーロラ 1".into()
    }
}

// ---- 虹 ----

struct Rainbow {
    px: Vec<(usize, [f64; 3], f64)>,
    wb: f64,
}

impl Rainbow {
    fn new(c: &Ctx) -> Rainbow {
        let f = Fr::of(c);
        let (x0, y0, x1, y1) = c.region.bbox;
        let (wd, hh) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
        // 弧: てっぺんが四角の上・両端が四角の下の角
        let rad = (wd * wd / 4.0 + hh * hh) / (2.0 * hh);
        let (cx, cy) = ((x0 + x1) / 2.0, y0 + rad);
        let band = 0.07 * rad.min(2.0 * wd);
        let cols = [[255.0, 60.0, 60.0], [255.0, 150.0, 50.0], [255.0, 235.0, 70.0], [80.0, 220.0, 90.0], [70.0, 170.0, 255.0], [80.0, 90.0, 230.0], [160.0, 80.0, 220.0]];
        let mut px = Vec::new();
        for y in y0 as usize..(y1 as usize).min(f.h) {
            for x in x0 as usize..(x1 as usize).min(f.w) {
                if !c.region.mask[y * f.w + x] {
                    continue;
                }
                let d = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
                let k = (rad - d) / band;
                if !(0.0..1.0).contains(&k) {
                    continue;
                }
                let kk = k * 7.0;
                let i = (kk as usize).min(6);
                let fr = kk - i as f64;
                let col = if fr > 0.5 && i < 6 { mix(cols[i], cols[i + 1], fr - 0.5) } else if fr < 0.5 && i > 0 { mix(cols[i], cols[i - 1], 0.5 - fr) } else { cols[i] };
                let edge = (k * (1.0 - k) * 4.0).min(1.0).sqrt();
                let low = ((y1 - y as f64) / (0.35 * hh)).clamp(0.0, 1.0);
                px.push((y * f.w + x, col, 0.32 * edge * low));
            }
        }
        Rainbow { px, wb: omega(f.p, 6.0) }
    }
}

impl Fx for Rainbow {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let k = 0.75 + 0.25 * (self.wb * t).sin();
        for &(i, col, a) in &self.px {
            draw::blend(buf, i * 3, col, a * k);
        }
    }
    fn note(&self) -> String {
        "虹 1".into()
    }
}

// ---- 流れ星・流星群 ----

struct Streak {
    t0: f64,
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
}

struct Meteors {
    f: Fr,
    s: Vec<Streak>,
    speed: f64,
    dur: f64,
    tail: f64,
    col: [f64; 3],
    shower: bool,
}

impl Meteors {
    fn new(c: &Ctx) -> Meteors {
        let f = Fr::of(c);
        let shower = c.name == "meteor-shower";
        let mut g = Rng(c.o.seed, 0, 81);
        let n = count(if shower { 2.5 } else { 0.25 } * f.p * c.o.amount, g.f()).max(1);
        let th = c.o.wind.to_radians();
        let (wx, wy) = (th.cos(), -th.sin());
        let (x0, y0, x1, y1) = c.region.bbox;
        let reach = (x1 - x0).max(y1 - y0) * 0.8;
        let rad = ((x0 + x1) / 2.0 - wx * reach, (y0 + y1) / 2.0 - wy * reach);
        let times = event_times(n, f.p, &mut g, 0.8);
        let s = times
            .into_iter()
            .enumerate()
            .map(|(i, t0)| {
                let mut r = Rng(c.o.seed, i as u64, 82);
                let (x, y) = c.region.sample(&mut r);
                let (dx, dy) = if shower {
                    let (ex, ey) = (x - rad.0, y - rad.1);
                    let l = ex.hypot(ey).max(1e-6);
                    (ex / l, ey / l)
                } else {
                    let a = th + r.r(-12.0, 12.0).to_radians();
                    (a.cos(), -a.sin())
                };
                Streak { t0, x, y, dx, dy }
            })
            .collect();
        let u = f.u;
        Meteors {
            f,
            s,
            speed: if shower { 1100.0 } else { 1500.0 } * u,
            dur: if shower { 0.55 } else { 0.9 },
            tail: if shower { 140.0 } else { 260.0 } * u,
            col: c.colors[0],
            shower,
        }
    }
}

impl Fx for Meteors {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let Fr { p, u, w, h } = self.f;
        for s in &self.s {
            let a = (t - s.t0).rem_euclid(p);
            if a > self.dur {
                continue;
            }
            let br = (a / 0.1).min(1.0) * ((self.dur - a) / 0.3).min(1.0);
            let (hx, hy) = (s.x + s.dx * self.speed * a, s.y + s.dy * self.speed * a);
            let tl = self.tail.min(self.speed * a + 1.0);
            draw::streak(buf, w, h, (hx - s.dx * tl, hy - s.dy * tl), (hx, hy), 1.1 * u, self.col, (0.0, 0.9 * br), true);
            draw::glow(buf, w, h, hx, hy, 4.0 * u, self.col, 0.6 * br);
        }
    }
    fn note(&self) -> String {
        format!("{} {} 本", if self.shower { "流星群の流れ星" } else { "流れ星" }, self.s.len())
    }
}

// ---- 雷 ----

/// 1 回の雷の明滅（年齢 a の明るさ）。3 回まで・0.42 秒で終わる
pub fn flashes(a: f64) -> f64 {
    for (s, e, k) in [(0.0, 0.07, 1.0), (0.17, 0.24, 0.7), (0.36, 0.42, 0.5)] {
        if a >= s && a < e {
            return k;
        }
    }
    0.0
}

/// 雷どうしの最小の間（明滅の安全。どの 1 秒にも 3 回を超えない）
pub const STRIKE_GAP: f64 = 1.5;

struct Bolt {
    t0: f64,
    segs: Vec<((f64, f64), (f64, f64), f64)>,
}

struct Lightning {
    f: Fr,
    b: Vec<Bolt>,
    col: [f64; 3],
}

fn zigzag(r: &mut Rng, a: (f64, f64), b: (f64, f64), disp: f64, depth: u32, out: &mut Vec<((f64, f64), (f64, f64))>) {
    if depth == 0 {
        out.push((a, b));
        return;
    }
    let (mx, my) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy).max(1e-6);
    let off = disp * (r.f() - 0.5) * 2.0;
    let m = (mx - dy / l * off, my + dx / l * off);
    zigzag(r, a, m, disp * 0.55, depth - 1, out);
    zigzag(r, m, b, disp * 0.55, depth - 1, out);
}

impl Lightning {
    fn new(c: &Ctx) -> Lightning {
        let f = Fr::of(c);
        let mut g = Rng(c.o.seed, 0, 91);
        let max_n = ((f.p * 0.7 / STRIKE_GAP).floor() as usize).max(1);
        let n = count(0.12 * f.p * c.o.amount, g.f()).clamp(1, max_n);
        let times = event_times(n, f.p, &mut g, 0.3);
        let (x0, y0, x1, _) = c.region.bbox;
        let b = times
            .into_iter()
            .enumerate()
            .map(|(i, t0)| {
                let mut r = Rng(c.o.seed, i as u64, 92);
                let end = c.region.sample(&mut r);
                let start = (end.0 + r.r(-0.2, 0.2) * (x1 - x0), y0 - 5.0);
                let len = (end.0 - start.0).hypot(end.1 - start.1);
                let mut main = Vec::new();
                zigzag(&mut r, start, end, 0.15 * len, 6, &mut main);
                let mut segs: Vec<_> = main.iter().map(|&(a, b)| (a, b, 1.0)).collect();
                for _ in 0..(2 + (r.f() * 2.0) as usize) {
                    let k = r.r(0.2, 0.7);
                    let (a, _) = main[((k * main.len() as f64) as usize).min(main.len() - 1)];
                    let ang = r.r(0.3, 1.2) * if r.f() < 0.5 { -1.0 } else { 1.0 };
                    let bl = len * r.r(0.15, 0.35);
                    let bend = (a.0 + ang.sin() * bl, a.1 + ang.cos() * bl);
                    let mut br = Vec::new();
                    zigzag(&mut r, a, bend, 0.15 * bl, 4, &mut br);
                    segs.extend(br.into_iter().map(|(a, b)| (a, b, 0.5)));
                }
                Bolt { t0, segs }
            })
            .collect();
        Lightning { f, b, col: c.colors[0] }
    }
}

impl Fx for Lightning {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let Fr { p, u, w, h } = self.f;
        for bo in &self.b {
            let a = (t - bo.t0).rem_euclid(p);
            let k = flashes(a);
            if k <= 0.0 {
                continue;
            }
            // 画面全体を明るくする（上げ幅は 0.22 まで）
            for px in buf.chunks_mut(3) {
                for (i, v) in px.iter_mut().enumerate() {
                    *v = (*v as f64 + self.col[i] * 0.22 * k).round().min(255.0) as u8;
                }
            }
            for &(s, e, wt) in &bo.segs {
                draw::streak(buf, w, h, s, e, 4.0 * u * wt, self.col, (0.25 * k, 0.25 * k), true);
                draw::streak(buf, w, h, s, e, 1.2 * u * wt.max(0.6), [255.0; 3], (k, k), true);
            }
        }
    }
    fn note(&self) -> String {
        format!("雷 {} 回", self.b.len())
    }
}

// ---- 月 ----

struct Moon {
    f: Fr,
    cx: f64,
    cy: f64,
    rad: f64,
    col: [f64; 3],
    maria: Vec<(f64, f64, f64, f64, f64)>,
    clouds: Vec<(f64, Vec<(f64, f64, f64, f64)>)>,
    dir: (f64, f64),
    wb: f64,
}

const CLOUD: f64 = 7.0;

impl Moon {
    fn new(c: &Ctx) -> Moon {
        let f = Fr::of(c);
        let (x0, y0, x1, y1) = c.region.bbox;
        let (wd, hh) = (x1 - x0, y1 - y0);
        let rad = (0.11 * wd.min(2.0 * hh)).max(12.0 * f.u);
        let mut r = Rng(c.o.seed, 0, 101);
        let maria = (0..6).map(|_| (r.r(-0.5, 0.5) * rad, r.r(-0.5, 0.5) * rad, r.r(0.15, 0.35) * rad, r.r(0.1, 0.25) * rad, r.f() * 180.0)).collect();
        let n = count(0.06 * f.p, r.f()).max(1);
        let times = event_times(n, f.p, &mut r, 0.5);
        let clouds = times.into_iter().map(|t0| (t0, (0..6).map(|_| (r.r(-1.2, 1.2) * rad, r.r(-0.35, 0.35) * rad, r.r(0.8, 1.6) * rad, r.r(0.12, 0.25) * rad)).collect())).collect();
        let th = c.o.wind.to_radians();
        Moon { f, cx: x0 + 0.72 * wd, cy: y0 + 0.42 * hh, rad, col: c.colors[0], maria, clouds, dir: (th.cos(), -th.sin()), wb: omega(f.p, 5.0) }
    }
}

impl Fx for Moon {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let Fr { p, w, h, .. } = self.f;
        let breathe = 0.85 + 0.15 * (self.wb * t).sin();
        draw::glow(buf, w, h, self.cx, self.cy, 2.6 * self.rad, self.col, 0.18 * breathe);
        // 月の丸は半透明で重ねる（足すと白く飛び、淡い黄が出ない）
        draw::disc(buf, w, h, self.cx, self.cy, self.rad, 0.05, self.col, 0.92, false);
        for &(dx, dy, rx, ry, rot) in &self.maria {
            draw::ellipse(buf, w, h, (self.cx + dx, self.cy + dy, rx, ry, rot, 0.16), [150.0, 150.0, 150.0]);
        }
        for (t0, parts) in &self.clouds {
            let a = (t - t0).rem_euclid(p);
            if a > CLOUD {
                continue;
            }
            let k = a / CLOUD;
            let al = 0.35 * (k * (1.0 - k) * 4.0).min(1.0);
            let off = (k - 0.5) * 6.0 * self.rad;
            let ang = self.dir.1.atan2(self.dir.0).to_degrees();
            for &(dx, dy, rx, ry) in parts {
                draw::ellipse(buf, w, h, (self.cx + self.dir.0 * off + dx, self.cy + self.dir.1 * off + dy, rx, ry, ang, al), [120.0, 125.0, 140.0]);
            }
        }
    }
    fn note(&self) -> String {
        format!("月 1・雲 {} 回", self.clouds.len())
    }
}

// ---- 太陽 ----

struct Sun {
    f: Fr,
    cx: f64,
    cy: f64,
    rad: f64,
    col: [f64; 3],
    nrot: f64,
    wb: f64,
    flares: Vec<(f64, f64, [f64; 3])>,
}

const RAYS: usize = 14;

impl Sun {
    fn new(c: &Ctx) -> Sun {
        let f = Fr::of(c);
        let (x0, y0, x1, y1) = c.region.bbox;
        let (wd, hh) = (x1 - x0, y1 - y0);
        let rad = (0.07 * wd.min(2.0 * hh)).max(10.0 * f.u);
        let flares = vec![(0.6, 0.5, [255.0, 200.0, 120.0]), (1.0, 0.25, [140.0, 255.0, 200.0]), (1.4, 0.8, [180.0, 160.0, 255.0]), (1.9, 0.4, [255.0, 170.0, 200.0])];
        Sun { f, cx: x0 + 0.3 * wd, cy: y0 + 0.38 * hh, rad, col: c.colors[0], nrot: 2.0 * (f.p / 30.0).round().max(1.0), wb: omega(f.p, 4.0), flares }
    }
}

impl Fx for Sun {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let Fr { p, w, h, .. } = self.f;
        let breathe = 0.85 + 0.15 * (self.wb * t).sin();
        let rot = TAU / RAYS as f64 * self.nrot * t / p;
        for k in 0..RAYS {
            let a = TAU * k as f64 / RAYS as f64 + rot;
            // 長い筋と短い筋を交互に（筋 2 本分ずつ回るので、周期のあと同じ形に戻る）
            let l = self.rad * (4.0 + 1.2 * (self.wb * t + std::f64::consts::PI * k as f64).sin()) * breathe;
            draw::streak(buf, w, h, (self.cx + a.cos() * l, self.cy + a.sin() * l), (self.cx, self.cy), 0.16 * self.rad, self.col, (0.0, 0.35), true);
        }
        draw::glow(buf, w, h, self.cx, self.cy, 2.2 * self.rad, self.col, 0.55 * breathe);
        draw::disc(buf, w, h, self.cx, self.cy, self.rad, 0.15, [255.0, 255.0, 245.0], 1.0, true);
        // レンズフレア: 太陽から画面の中心の向こうへ
        let (mx, my) = (w as f64 / 2.0, h as f64 / 2.0);
        for &(fr, rr, col) in &self.flares {
            let (x, y) = (self.cx + (mx - self.cx) * fr, self.cy + (my - self.cy) * fr);
            draw::disc(buf, w, h, x, y, rr * self.rad, 0.5, col, 0.12 * breathe, true);
        }
    }
    fn note(&self) -> String {
        "太陽 1".into()
    }
}

// ---- 蝶 ----

struct Fly {
    x: f64,
    y: f64,
    a: [(f64, f64, f64); 2],
    b: [(f64, f64, f64); 2],
    wf: f64,
    ph: f64,
    size: f64,
    col: [f64; 3],
}

struct Butterflies {
    f: Fr,
    v: Vec<Fly>,
}

impl Butterflies {
    fn new(c: &Ctx) -> Butterflies {
        let f = Fr::of(c);
        let mut g = Rng(c.o.seed, 0, 111);
        let n = count(6.0 * c.o.amount, g.f()).max(1);
        let u = f.u;
        let v = (0..n)
            .map(|i| {
                let mut r = Rng(c.o.seed, i as u64, 112);
                let (x, y) = c.region.sample(&mut r);
                Fly {
                    x,
                    y,
                    a: [(r.r(80.0, 200.0) * u, omega(f.p, r.r(8.0, 15.0)), r.f() * TAU), (r.r(30.0, 80.0) * u, omega(f.p, r.r(3.0, 6.0)), r.f() * TAU)],
                    b: [(r.r(50.0, 120.0) * u, omega(f.p, r.r(7.0, 13.0)), r.f() * TAU), (r.r(20.0, 50.0) * u, omega(f.p, r.r(2.5, 5.0)), r.f() * TAU)],
                    wf: omega(f.p, r.r(0.18, 0.3)),
                    ph: r.f() * TAU,
                    size: r.r(18.0, 28.0) * u,
                    col: pick(&c.colors, &mut r),
                }
            })
            .collect();
        Butterflies { f, v }
    }
}

impl Fx for Butterflies {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let Fr { w, h, .. } = self.f;
        for b in &self.v {
            let pos = |t: f64| {
                let x = b.x + b.a.iter().map(|&(m, w, p)| m * (w * t + p).sin()).sum::<f64>();
                let y = b.y + b.b.iter().map(|&(m, w, p)| m * (w * t + p).sin()).sum::<f64>();
                (x, y)
            };
            let (x, y) = pos(t);
            let dx = b.a.iter().map(|&(m, w, p)| m * w * (w * t + p).cos()).sum::<f64>();
            let dy = b.b.iter().map(|&(m, w, p)| m * w * (w * t + p).cos()).sum::<f64>();
            let head = dy.atan2(dx);
            let open = 0.25 + 0.75 * (b.wf * t + b.ph).cos().abs();
            let s = b.size;
            let (fx, fy) = (head.cos(), head.sin());
            let (sx, sy) = (-fy, fx);
            let dark = b.col.map(|v| v * 0.55);
            for side in [-1.0, 1.0] {
                // 上の羽（前寄り・大きい）と下の羽（後ろ寄り・小さい）
                for &(fwd, rr, al) in &[(0.25, 0.75, 0.9), (-0.35, 0.5, 0.85)] {
                    let off = side * s * 0.6 * open;
                    let (cx, cy) = (x + fx * fwd * s + sx * off, y + fy * fwd * s + sy * off);
                    draw::ellipse(buf, w, h, (cx, cy, (s * rr * open).max(0.4), s * rr * 0.65, head.to_degrees() + side * 20.0 + 90.0, al), b.col);
                }
            }
            draw::ellipse(buf, w, h, (x, y, 0.55 * s, 0.12 * s, head.to_degrees(), 0.9), dark);
        }
    }
    fn note(&self) -> String {
        format!("蝶 {}", self.v.len())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::loops;
    use super::*;

    #[test]
    fn lights_loop() {
        for name in ["fireworks", "fireflies", "aurora", "rainbow", "meteor", "meteor-shower", "lightning", "sparkle", "stars", "moon", "sun", "butterflies"] {
            loops(name, &[]);
        }
    }

    #[test]
    fn lightning_is_safe() {
        // 1 回の雷は 3 回まで・0.42 秒で終わる。雷どうしは STRIKE_GAP 以上離すので、どの 1 秒にも明滅は 3 回まで
        let on: Vec<bool> = (0..300).map(|i| flashes(i as f64 / 100.0) > 0.0).collect();
        let starts = on.windows(2).filter(|w| !w[0] && w[1]).count() + usize::from(on[0]);
        assert_eq!(starts, 3);
        assert!(flashes(0.5) == 0.0 && STRIKE_GAP - 0.42 >= 1.0);
    }
}
