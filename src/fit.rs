//! 図形を 1 枚置くごとに、元の絵との差がいちばん減る楕円（位置・大きさ・向き）と色を探す。
//! 色は形が決まれば最小二乗で一意に決まるので、探すのは形だけ（乱択 60 個から山登り）。

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Ellipse {
    pub x: f64,
    pub y: f64,
    pub rx: f64,
    pub ry: f64,
    /// 向き（ラジアン）
    pub a: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub e: Ellipse,
    pub color: [f64; 3],
    /// 置いたときの二乗誤差の変化（負なら良くなる）
    pub delta: f64,
}

/// xorshift64。外部の crate を使わないための小さな乱数
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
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

impl Target {
    #[inline]
    pub fn each<F: FnMut(usize)>(&self, e: &Ellipse, mut f: F) {
        let (c, s) = (e.a.cos(), e.a.sin());
        let r = e.rx.max(e.ry);
        let x0 = ((e.x - r) as i64).max(0) as usize;
        let y0 = ((e.y - r) as i64).max(0) as usize;
        let x1 = (((e.x + r) as i64) + 1).clamp(0, self.w as i64) as usize;
        let y1 = (((e.y + r) as i64) + 1).clamp(0, self.h as i64) as usize;
        let (irx, iry) = (1.0 / e.rx, 1.0 / e.ry);
        for y in y0..y1 {
            let dy = y as f64 + 0.5 - e.y;
            for x in x0..x1 {
                let dx = x as f64 + 0.5 - e.x;
                let u = (dx * c + dy * s) * irx;
                let v = (-dx * s + dy * c) * iry;
                if u * u + v * v <= 1.0 && self.mask[y * self.w + x] {
                    f((y * self.w + x) * 3);
                }
            }
        }
    }

    pub fn eval(&self, cur: &[f64], e: Ellipse) -> Shape {
        let al = self.params.alpha;
        let mut sum = [0.0; 3];
        let mut n = 0usize;
        self.each(&e, |i| {
            for k in 0..3 {
                sum[k] += (self.px[i + k] - cur[i + k] * (1.0 - al)) / al;
            }
            n += 1;
        });
        if n == 0 {
            return Shape { e, color: [0.0; 3], delta: 0.0 };
        }
        let color = sum.map(|s| (s / n as f64).clamp(0.0, 255.0));
        let mut d = 0.0;
        self.each(&e, |i| {
            for k in 0..3 {
                let nv = cur[i + k] * (1.0 - al) + color[k] * al;
                let a = self.px[i + k] - cur[i + k];
                let b = self.px[i + k] - nv;
                d += b * b - a * a;
            }
        });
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

    pub fn search(&self, cur: &[f64], seed: u64, max_r: f64) -> Shape {
        let mut r = Rng::new(seed);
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

    /// スレッドごとに別の種で探し、いちばん良いものを返す
    pub fn search_parallel(&self, cur: &[f64], seed: u64, max_r: f64, threads: usize) -> Shape {
        std::thread::scope(|sc| {
            let hs: Vec<_> = (0..threads).map(|q| sc.spawn(move || self.search(cur, seed + q as u64, max_r))).collect();
            hs.into_iter()
                .map(|h| h.join().unwrap())
                .min_by(|a, b| a.delta.total_cmp(&b.delta))
                .unwrap()
        })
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
