//! 散る族（GDR-ANIM-018）: 描いた図形のうち選んだ種の写しが、現れてから消えるまで動く。
//! sakura・petals・leaves は花びらの動き（GDR-ANIM-017 の試作）を値の組で共用する。embers は光を足し、tornado は渦に巻き上げる。

use super::{count, draw, omega, velocity, Ctx, Fx, Rng};
use std::f64::consts::TAU;

/// sakura の色の条件（淡い桃かほぼ白。試作の条件）
pub fn sakura_color(c: [f64; 3]) -> bool {
    let [r, g, b] = c;
    r > 200.0 && g > 170.0 && b > 185.0 && r >= g + 4.0
}

/// petals の色の条件（鮮やかさ 0.35 以上・明るさ 0.5 以上。HSV）
pub fn vivid_color(c: [f64; 3]) -> bool {
    let (_, s, v) = super::hsv(c);
    v >= 0.5 && s >= 0.35
}

/// leaves の色の条件（秋の色: 色相 0〜60 度・鮮やかさ 0.35 以上・明るさ 0.25〜0.95）
pub fn leaf_color(c: [f64; 3]) -> bool {
    let (h, s, v) = super::hsv(c);
    h <= 60.0 && s >= 0.35 && (0.25..=0.95).contains(&v)
}

/// embers の色の条件（火: 色相 0〜50 度・鮮やかさ 0.5 以上・明るさ 0.7 以上）
pub fn ember_color(c: [f64; 3]) -> bool {
    let (h, s, v) = super::hsv(c);
    h <= 50.0 && s >= 0.5 && v >= 0.7
}

/// 花びらの値の組（長さ・速さは試作の画面の基準）
struct Style {
    /// 写しの大きさ = 種の大きさ × (a + b·r) を lo〜hi に収める
    size: (f64, f64),
    clamp: (f64, f64),
    /// 短い半径の比 a + b·r
    ry: (f64, f64),
    /// 色: 0 = 桜色へ寄せる・1 = 図形の色のまま（明るさを ±8%）
    tint: bool,
    life: (f64, f64),
    /// 風の速さ a + b·r^p
    wind: (f64, f64, f64),
    weight: (f64, f64),
    flip: (f64, f64),
    spin: f64,
    sway: (f64, f64),
    /// 散り方の境（ふつう・渦・舞い上がり・速く回る）
    modes: (f64, f64, f64),
    ra: (f64, f64),
    rf: (f64, f64),
    lift: (f64, f64),
    fq: (f64, f64),
    /// ふだん（15 秒あたり）・突風ごとの出方
    rate: (f64, f64),
}

const SAKURA: Style = Style {
    size: (0.55, 0.35),
    clamp: (4.0, 16.0),
    ry: (0.5, 0.2),
    tint: true,
    life: (5.5, 4.0),
    wind: (50.0, 330.0, 0.8),
    weight: (30.0, 200.0),
    flip: (2.0, 4.0),
    spin: 260.0,
    sway: (20.0, 45.0),
    modes: (0.5, 0.7, 0.85),
    ra: (20.0, 50.0),
    rf: (1.2, 2.0),
    lift: (80.0, 160.0),
    fq: (0.6, 1.2),
    rate: (0.55, 0.6),
};

const LEAVES: Style = Style {
    size: (0.9, 0.6),
    clamp: (8.0, 26.0),
    ry: (0.45, 0.15),
    tint: false,
    life: (6.5, 3.0),
    wind: (30.0, 160.0, 1.0),
    weight: (50.0, 60.0),
    flip: (0.8, 1.6),
    spin: 120.0,
    sway: (50.0, 80.0),
    modes: (0.65, 0.8, 0.95),
    ra: (30.0, 60.0),
    rf: (0.6, 1.0),
    lift: (40.0, 80.0),
    fq: (0.35, 0.5),
    rate: (0.35, 0.35),
};

/// 舞う 1 枚（画面の座標・試作の画面の基準を縮めた値）
#[derive(Clone, Copy, Debug)]
pub struct Petal {
    x: f64,
    y: f64,
    rx: f64,
    ry: f64,
    /// 向き（度）
    rot: f64,
    col: [f64; 3],
    t0: f64,
    life: f64,
    vx: f64,
    vy: f64,
    flip: f64,
    spin: f64,
    ph: f64,
    sway: f64,
    mode: u8,
    ra: f64,
    rf: f64,
    lift: f64,
    fq: f64,
}

pub struct Petals {
    pub petals: Vec<Petal>,
    period: f64,
    u: f64,
    fw: usize,
    fh: usize,
    seeds: usize,
    /// 絵が流れる（GDR-ANIM-026）: 絵の範囲の写真（画面の地から切り出したもの）・左上・大きさと、カメラの速さ（画素毎秒）
    slide: Option<Slide>,
}

/// 流れる絵（上下左右に鏡写しで並べる。GDR-ANIM-026）
pub struct Slide {
    img: Vec<u8>,
    ox: usize,
    oy: usize,
    iw: usize,
    ih: usize,
    vel: (f64, f64),
}

/// 鏡写しで並べた絵の座標 x が、絵のどの列か
fn fold(x: i64, n: usize) -> usize {
    let m = x.rem_euclid(2 * n as i64) as usize;
    if m < n { m } else { 2 * n - 1 - m }
}

/// 絵の中の位置 l（0〜n）の写しのうち、カメラが cam のとき画面の真ん中にいちばん近いものの画面の位置
fn nearest_copy(l: f64, n: usize, cam: f64) -> f64 {
    let (n, per) = (n as f64, 2.0 * n as f64);
    [l, per - l]
        .iter()
        .map(|&b| {
            let s = b - cam;
            s - per * ((s - n / 2.0) / per).round()
        })
        .min_by(|a, b| (a - n / 2.0).abs().total_cmp(&(b - n / 2.0).abs()))
        .unwrap()
}

impl Slide {
    /// 時刻 t の絵の範囲を buf に描く（流れの端数は隣の画素と混ぜる）
    fn draw(&self, buf: &mut [u8], fw: usize, t: f64) {
        let (cx, cy) = (self.vel.0 * t, self.vel.1 * t);
        let (ix, fx, iy, fy) = (cx.floor() as i64, cx - cx.floor(), cy.floor() as i64, cy - cy.floor());
        let px = |x: i64, y: i64, k: usize| self.img[(fold(y, self.ih) * self.iw + fold(x, self.iw)) * 3 + k] as f64;
        for y in 0..self.ih as i64 {
            for x in 0..self.iw as i64 {
                let o = ((y as usize + self.oy) * fw + x as usize + self.ox) * 3;
                let (wx, wy) = (x + ix, y + iy);
                for k in 0..3 {
                    let v = (px(wx, wy, k) * (1.0 - fx) + px(wx + 1, wy, k) * fx) * (1.0 - fy) + (px(wx, wy + 1, k) * (1.0 - fx) + px(wx + 1, wy + 1, k) * fx) * fy;
                    buf[o + k] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

impl Petals {
    /// 画面の中に同時に出ている写しの枚数の平均（ループを 0.1 秒ごとに見て、中心が画面の中にあり見えているものを数える。GDR-ANIM-025）
    pub fn on_screen(&self) -> f64 {
        let n = (self.period / 0.1).round().max(1.0) as usize;
        let (fw, fh) = (self.fw as f64, self.fh as f64);
        let seen: usize = (0..n)
            .map(|k| {
                let t = k as f64 * self.period / n as f64;
                self.petals.iter().filter(|p| pose(p, t, self.period, self.u).is_some_and(|q| q.5 > 0.0 && (0.0..fw).contains(&q.0) && (0.0..fh).contains(&q.1))).count()
            })
            .sum();
        seen as f64 / n as f64
    }
}

/// 花びらの組（sakura・petals・leaves）を作る（種ごとに、ふだん・突風・上の外から）
pub fn petals(c: &Ctx) -> Petals {
    petals_slide(c, (0.0, 0.0))
}

/// 花びらの組。vel が 0 でなければ絵が流れ（カメラの速さ。画素毎秒）、写しは飛び立つ時刻の絵の上の位置から出る（GDR-ANIM-026）
pub fn petals_slide(c: &Ctx, vel: (f64, f64)) -> Petals {
    let st = match c.name {
        "leaves" => &LEAVES,
        _ => &SAKURA,
    };
    let tint = st.tint && c.name == "sakura";
    let (pl, o, seeds) = (&c.pl, &c.o, c.seeds);
    let u = pl.u();
    let (_, period) = o.frames();
    let th = o.wind.to_radians();
    let (fw, fh) = (pl.fw as f64, pl.fh as f64);
    // 風の向きに測った長さ（画面の y は下向き）と、いちばん風上の角・画面の奥行き
    let proj = |x: f64, y: f64| x * th.cos() - y * th.sin();
    let corners = [proj(0.0, 0.0), proj(fw, 0.0), proj(0.0, fh), proj(fw, fh)];
    let (pmin, pmax) = (corners.iter().copied().fold(f64::MAX, f64::min), corners.iter().copied().fold(f64::MIN, f64::max));
    let gust_speed = 900.0 * u;
    let window = 1.3 + (pmax - pmin) / gust_speed;
    let ng = (period / 5.0).round().max(1.0) as usize;
    let gusts: Vec<f64> = (0..ng).map(|k| (k as f64 + 0.5) * period / ng as f64).collect();
    let mut out = Vec::new();
    for (i, s) in seeds.iter().enumerate() {
        let mut r = Rng(o.seed, i as u64, 0);
        let (x, y) = (pl.ox + s.x * pl.scale, pl.oy + s.y * pl.scale);
        let size = s.size * pl.scale;
        let mut times = vec![];
        for _ in 0..count(st.rate.0 * period / 15.0 * o.amount, r.f()) {
            times.push(r.f() * period);
        }
        let delay = (proj(x, y) - pmin) / gust_speed;
        for &tg in &gusts {
            for _ in 0..count(st.rate.1 * o.amount, r.f()) {
                times.push((tg + 1.2 * r.f() * r.f() + delay).rem_euclid(period));
            }
        }
        for t0 in times {
            // 絵が流れるときは、飛び立つ時刻に画面の真ん中にいちばん近い写しの位置から
            let (x, y) = if vel == (0.0, 0.0) { (x, y) } else { (pl.ox + nearest_copy(x - pl.ox, pl.iw, vel.0 * t0), pl.oy + nearest_copy(y - pl.oy, pl.ih, vel.1 * t0)) };
            let gust = gusts.iter().any(|&tg| (t0 - tg).rem_euclid(period) < window);
            let k = if gust { 1.6 } else { 1.0 };
            let pr = (size * (st.size.0 + st.size.1 * r.f())).clamp(st.clamp.0 * u, st.clamp.1 * u);
            let ry = pr * (st.ry.0 + st.ry.1 * r.f());
            let rot = s.angle.to_degrees() + 90.0 * r.f();
            let ck = 0.35 + 0.3 * r.f();
            let [cr, cg, cb] = s.color;
            // sakura は桜色へ寄せる。petals・leaves は図形の色のまま（明るさを ±8% ゆらす）
            let col = if tint { [cr + (255.0 - cr) * ck, cg + (178.0 - cg) * ck, cb + (200.0 - cb) * ck] } else { [cr, cg, cb].map(|v| (v * (0.92 + 0.16 * (ck - 0.35) / 0.3)).min(255.0)) };
            let life = st.life.0 + st.life.1 * r.f();
            let wind = (st.wind.0 + st.wind.1 * r.f().powf(st.wind.2)) * k * u;
            let weight = (st.weight.0 + st.weight.1 * r.f()) * u;
            let (vx, vy) = velocity(o.wind, wind, weight);
            let mut p = Petal {
                x,
                y,
                rx: pr,
                ry,
                rot,
                col,
                t0,
                life,
                vx,
                vy,
                flip: st.flip.0 + st.flip.1 * r.f(),
                spin: (r.f() - 0.5) * st.spin,
                // 6.28 は位相の幅。TAU にすると散る位相が変わり出力が変わるので、近い値のまま（GDR-DEV-009）
                #[allow(clippy::approx_constant)]
                ph: r.f() * 6.28,
                sway: (st.sway.0 + st.sway.1 * r.f()) * u,
                mode: {
                    let m = r.f();
                    if m < st.modes.0 {
                        0
                    } else if m < st.modes.1 {
                        1
                    } else if m < st.modes.2 {
                        2
                    } else {
                        3
                    }
                },
                ra: (st.ra.0 + st.ra.1 * r.f()) * u,
                rf: st.rf.0 + st.rf.1 * r.f(),
                lift: (st.lift.0 + st.lift.1 * r.f()) * u,
                fq: st.fq.0 + st.fq.1 * r.f(),
            };
            // 足してから全体を ±25 度回す
            let a = (r.f() - 0.5) * 50f64.to_radians();
            let (c, sn) = (a.cos(), a.sin());
            (p.vx, p.vy) = (p.vx * c - p.vy * sn, p.vx * sn + p.vy * c);
            if p.mode == 3 {
                p.flip *= 2.5;
                p.spin *= 2.5;
                p.vy *= 1.5;
            }
            out.push(p);
        }
    }
    // 画面の上の外から降らせる分（3 つおきの写し。横は風上へずらす）
    let n0 = out.len();
    for i in 0..n0 / 3 {
        let mut r = Rng(o.seed, (seeds.len() + i) as u64, 1 << 32);
        let mut q = out[i * 3 % n0];
        q.x = (-th.cos() * 0.15 + r.f()) * fw;
        q.y = (-20.0 - 120.0 * r.f()) * u;
        q.t0 = r.f() * period;
        q.vy = (60.0 + 160.0 * r.f()) * u;
        out.push(q);
    }
    let slide = (vel != (0.0, 0.0)).then(|| {
        let (ox, oy) = (pl.ox.round() as usize, pl.oy.round() as usize);
        let img = (0..pl.ih).flat_map(|y| (0..pl.iw * 3).map(move |i| (y, i))).map(|(y, i)| c.base[((y + oy) * pl.fw) * 3 + ox * 3 + i]).collect();
        Slide { img, ox, oy, iw: pl.iw, ih: pl.ih, vel }
    });
    Petals { petals: out, period, u, fw: pl.fw, fh: pl.fh, seeds: seeds.len(), slide }
}

/// 時刻 t の花びらの位置・大きさ・向き・濃さ（見えなければ None）
fn pose(p: &Petal, t: f64, period: f64, u: f64) -> Option<(f64, f64, f64, f64, f64, f64)> {
    let e = (t - p.t0).rem_euclid(period);
    if e > p.life {
        return None;
    }
    let k = e / p.life;
    let push = 1.0 - (-1.8 * e).exp();
    let mut x = p.x + p.vx * (0.6 * e + 0.4 * push / 1.8) + p.sway * (p.ph + e * 1.9 * p.fq).sin();
    let mut y = p.y + p.vy * e + 0.5 * p.sway * (p.ph * 1.3 + e * 2.7 * p.fq).cos();
    match p.mode {
        1 => {
            let r = p.ra * push;
            x += r * (p.ph + e * p.rf * 3.0).cos();
            y += r * (p.ph + e * p.rf * 3.0).sin();
        }
        2 => y -= p.lift * e * (-0.9 * e).exp(),
        _ => {}
    }
    // 揺らぐ風（全体。波の数は周期の整数分の 1 なので輪がつながる）
    let w = TAU / period;
    let n = |sec: f64| (period / sec).round().max(1.0);
    let ramp = (e / 1.5).min(1.0);
    x += ramp * u * (60.0 * (w * n(7.5) * t + y * 0.003 / u).sin() + 30.0 * (w * n(3.0) * t + y * 0.007 / u + 1.3).sin());
    y += ramp * u * 25.0 * (w * n(5.0) * t + x * 0.004 / u).sin();
    let fl = (p.ph + e * p.flip).cos().abs().max(0.15);
    let al = 0.9 * (e / 0.3).min(1.0) * if k < 0.75 { 1.0 } else { 1.0 - (k - 0.75) / 0.25 };
    Some((x, y, p.rx * fl, p.ry, p.rot + p.spin * e, al))
}

impl Fx for Petals {
    fn draw(&self, buf: &mut [u8], t: f64) {
        if let Some(sl) = &self.slide {
            sl.draw(buf, self.fw, t);
        }
        for p in &self.petals {
            if let Some(q) = pose(p, t, self.period, self.u) {
                draw::ellipse(buf, self.fw, self.fh, q, p.col);
            }
        }
    }
    fn note(&self) -> String {
        format!("写しにする図形 {}・舞う写し {}・同時に平均 {:.0} 枚", self.seeds, self.petals.len(), self.on_screen())
    }
}

/// 火の粉の 1 粒
struct Ember {
    x: f64,
    y: f64,
    t0: f64,
    life: f64,
    vx: f64,
    vy: f64,
    wig: f64,
    wf: f64,
    ph: f64,
    flick: f64,
    r: f64,
    col: [f64; 3],
}

/// 火の粉: 火の色の種から光る粒が立ちのぼる。種がなければ画面の下の外の全幅から
pub struct Embers {
    e: Vec<Ember>,
    period: f64,
    fw: usize,
    fh: usize,
    seeds: usize,
}

impl Embers {
    pub fn new(c: &Ctx) -> Embers {
        let (pl, o) = (&c.pl, &c.o);
        let u = pl.u();
        let (_, period) = o.frames();
        let mut e = Vec::new();
        let mut make = |r: &mut Rng, x: f64, y: f64, col: [f64; 3], life: (f64, f64)| {
            let t0 = r.f() * period;
            let lf = r.r(life.0, life.1);
            let (vx, vy) = velocity(o.wind, r.r(20.0, 80.0) * u, -r.r(60.0, 200.0) * u);
            e.push(Ember { x, y, t0, life: lf, vx, vy, wig: r.r(6.0, 25.0) * u, wf: r.r(2.0, 5.0), ph: r.f() * TAU, flick: r.r(8.0, 20.0), r: r.r(1.2, 3.2) * u, col });
        };
        if c.seeds.is_empty() {
            // 画面の下の外の全幅から（秒あたり 25 粒・画面の幅 1080 あたり）
            let mut r = Rng(o.seed, 0, 7);
            let n = count(25.0 * period * o.amount * pl.fw as f64 / 1080.0, r.f());
            for i in 0..n {
                let mut r = Rng(o.seed, i as u64, 8);
                let x = r.f() * pl.fw as f64;
                let col = [255.0, r.r(120.0, 190.0), r.r(40.0, 90.0)];
                make(&mut r, x, pl.fh as f64 + 5.0 * u, col, (3.0, 5.5));
            }
        } else {
            for (i, s) in c.seeds.iter().enumerate() {
                let mut r = Rng(o.seed, i as u64, 9);
                let (x, y) = (pl.ox + s.x * pl.scale, pl.oy + s.y * pl.scale);
                let col = [0.5 * (s.color[0] + 255.0), 0.5 * (s.color[1] + 190.0), 0.5 * (s.color[2] + 90.0)];
                for _ in 0..count(0.8 * period / 15.0 * o.amount, r.f()) {
                    make(&mut r, x, y, col, (1.8, 3.8));
                }
            }
        }
        Embers { e, period, fw: pl.fw, fh: pl.fh, seeds: c.seeds.len() }
    }
}

impl Fx for Embers {
    fn draw(&self, buf: &mut [u8], t: f64) {
        for p in &self.e {
            let a = (t - p.t0).rem_euclid(self.period);
            if a > p.life {
                continue;
            }
            let k = a / p.life;
            let x = p.x + p.vx * a + p.wig * (p.ph + a * p.wf).sin();
            let y = p.y + p.vy * a;
            let fade = (a / 0.2).min(1.0) * if k < 0.6 { 1.0 } else { 1.0 - (k - 0.6) / 0.4 };
            let br = fade * (0.65 + 0.35 * (p.ph * 2.0 + a * p.flick).sin());
            draw::glow(buf, self.fw, self.fh, x, y, p.r * 2.2, p.col, 0.35 * br);
            draw::disc(buf, self.fw, self.fh, x, y, p.r, 0.6, [255.0, 235.0, 200.0], 0.9 * br, true);
        }
    }
    fn note(&self) -> String {
        if self.seeds == 0 {
            format!("火の色の図形がないので画面の下から・粒 {}", self.e.len())
        } else {
            format!("写しにする図形 {}・粒 {}", self.seeds, self.e.len())
        }
    }
}

/// 竜巻: 範囲の外接の四角の中心に漏斗の渦を回し、範囲の中の図形の写しが巻き上げられて昇る
pub struct Tornado {
    cx: f64,
    top: f64,
    bot: f64,
    rt: f64,
    rb: f64,
    w: f64,
    omega: f64,
    sway_w: f64,
    streaks: Vec<(f64, f64, f64, f64)>,
    debris: Vec<Debris>,
    period: f64,
    u: f64,
    fw: usize,
    fh: usize,
    seeds: usize,
}

struct Debris {
    x: f64,
    y: f64,
    t0: f64,
    life: f64,
    ph: f64,
    spin_w: f64,
    rx: f64,
    ry: f64,
    rot: f64,
    rot_w: f64,
    col: [f64; 3],
}

impl Tornado {
    pub fn new(c: &Ctx) -> Tornado {
        let (pl, o) = (&c.pl, &c.o);
        let u = pl.u();
        let (_, period) = o.frames();
        let (x0, y0, x1, y1) = c.region.bbox;
        let (w, h) = (x1 - x0, y1 - y0);
        let mut r = Rng(o.seed, 0, 21);
        let streaks = (0..160).map(|_| (r.f().powf(0.8), r.f() * TAU, r.r(0.18, 0.38), r.r(0.25, 0.5))).collect();
        let mut debris = Vec::new();
        for (i, s) in c.seeds.iter().enumerate() {
            let mut r = Rng(o.seed, i as u64, 22);
            let sz = (s.size * pl.scale).clamp(2.0 * u, 12.0 * u);
            for _ in 0..count(0.3 * period / 15.0 * o.amount, r.f()) {
                debris.push(Debris {
                    x: pl.ox + s.x * pl.scale,
                    y: pl.oy + s.y * pl.scale,
                    t0: r.f() * period,
                    life: r.r(3.5, 8.0),
                    ph: r.f() * TAU,
                    spin_w: r.r(4.0, 8.0),
                    rx: sz,
                    ry: sz * r.r(0.4, 0.8),
                    rot: r.f() * 180.0,
                    rot_w: r.r(-300.0, 300.0),
                    col: s.color,
                });
            }
        }
        Tornado {
            // 足元（`--effect-at`）があればそこ。なければ範囲の外接の四角の横の中心・下の端（GDR-ANIM-020）
            // 漏斗の高さは「足元から絵の上の端まで」と「絵の高さの 35%」の大きいほう（上の端は絵の外へ出てよい）
            cx: c.at.map_or((x0 + x1) / 2.0, |a| a.0),
            top: c.at.map_or(y0, |a| pl.oy.min(a.1 - 0.35 * pl.ih as f64)),
            bot: c.at.map_or(y1, |a| a.1),
            rt: 0.28 * w.min(0.8 * h),
            rb: 0.03 * w.min(h),
            w,
            omega: omega(period, 1.0),
            sway_w: omega(period, 5.0),
            streaks,
            debris,
            period,
            u,
            fw: pl.fw,
            fh: pl.fh,
            seeds: c.seeds.len(),
        }
    }

    pub(crate) fn top_y(&self) -> f64 {
        self.top
    }

    pub(crate) fn bot_y(&self) -> f64 {
        self.bot
    }

    /// 高さ y の渦の半径と軸の横の位置
    pub(crate) fn at(&self, y: f64, t: f64) -> (f64, f64) {
        let f = ((self.bot - y) / (self.bot - self.top).max(1.0)).clamp(0.0, 1.0);
        let r = self.rb + (self.rt - self.rb) * f.powf(1.3);
        let ax = self.cx + 0.05 * self.w * f * (self.sway_w * t + 3.0 * f).sin();
        (r, ax)
    }
}

impl Tornado {
    /// 漏斗の渦を濃さ k で描く（後ろ → 前）
    pub(crate) fn funnel(&self, buf: &mut [u8], t: f64, k: f64) {
        let gray = [105.0, 100.0, 95.0];
        // 漏斗の筋（後ろ → 前）
        for back in [true, false] {
            for &(hf, ph, al, len) in &self.streaks {
                let y = self.bot - hf * (self.bot - self.top);
                let (r, ax) = self.at(y, t);
                let a = ph + self.omega * t;
                if (a.sin() > 0.0) == back {
                    continue;
                }
                let x = ax + r * a.cos();
                let yy = y + 0.12 * r * a.sin();
                let depth = if back { 0.55 } else { 1.0 };
                draw::ellipse(buf, self.fw, self.fh, (x, yy, (len * r).max(5.0 * self.u), (0.09 * r).max(2.0 * self.u), 8.0 * a.cos(), al * depth * k), gray);
            }
        }
    }
}

impl Fx for Tornado {
    fn draw(&self, buf: &mut [u8], t: f64) {
        self.funnel(buf, t, 1.0);
        // 巻き上げられる写し
        for d in &self.debris {
            let a = (t - d.t0).rem_euclid(self.period);
            if a > d.life {
                continue;
            }
            let s = a / d.life;
            let b = (s / 0.35).clamp(0.0, 1.0);
            let b = b * b * (3.0 - 2.0 * b);
            let ty = self.bot - (self.bot - self.top) * s.powf(1.1);
            let (r, ax) = self.at(ty, t);
            let ang = d.ph + d.spin_w * a;
            let tx = ax + r * ang.cos();
            let tyy = ty + 0.12 * r * ang.sin();
            let x = d.x + (tx - d.x) * b;
            let y = d.y + (tyy - d.y) * b;
            let al = 0.9 * (a / 0.3).min(1.0) * if s < 0.8 { 1.0 } else { 1.0 - (s - 0.8) / 0.2 };
            let shrink = 1.0 - 0.4 * s;
            draw::ellipse(buf, self.fw, self.fh, (x, y, d.rx * shrink, d.ry * shrink, d.rot + d.rot_w * a, al), d.col);
        }
    }
    fn note(&self) -> String {
        format!("写しにする図形 {}・巻き上がる写し {}", self.seeds, self.debris.len())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{loops, sh, PINK};
    use super::super::*;
    use super::*;

    #[test]
    fn petals_loop_and_count() {
        let pl = super::super::tests::place(96, 160);
        let seeds: Vec<Seed> = (0..20).map(|i| seed_of(&sh(10.0 + 3.0 * i as f64, 30.0, 4.0, PINK))).collect();
        let base = vec![30u8; 96 * 160 * 3];
        let mk = |name: &'static str, o: Opts| {
            let c = Ctx { name, seeds: &seeds, pl, o, region: Region::rect(&pl, (0.0, 0.0, 1.0, 1.0)), colors: vec![], base: &base, at: None };
            petals(&c)
        };
        for len in [10.0, 15.0, 23.4] {
            for name in ["sakura", "petals", "leaves"] {
                let o = Opts { len, ..Opts::default() };
                let p = mk(name, o);
                // 寿命は周期より短い
                assert!(p.petals.iter().all(|q| q.life < p.period), "{name}");
            }
        }
        for name in ["sakura", "petals", "leaves", "embers", "tornado"] {
            loops(name, &seeds);
        }
        // 量 2 で花びらはおよそ 2 倍
        let a = mk("sakura", Opts::default()).petals.len() as f64;
        let b = mk("sakura", Opts { amount: 2.0, ..Opts::default() }).petals.len() as f64;
        assert!((b / a - 2.0).abs() < 0.35, "{a} {b}");
        // 種が増えても、前の種の花びらは同じ
        let more: Vec<Seed> = seeds.iter().copied().chain(std::iter::once(seeds[0])).collect();
        let c2 = Ctx { name: "sakura", seeds: &more, pl, o: Opts::default(), region: Region::rect(&pl, (0.0, 0.0, 1.0, 1.0)), colors: vec![], base: &base, at: None };
        assert_eq!(format!("{:?}", mk("sakura", Opts::default()).petals[0]), format!("{:?}", petals(&c2).petals[0]));
        // 種がない火の粉は下から
        loops("embers", &[]);
    }

    #[test]
    fn colors() {
        assert!(sakura_color(PINK) && !sakura_color([200.0, 60.0, 60.0]));
        assert!(vivid_color([217.0, 101.0, 95.0]) && !vivid_color([180.0, 180.0, 160.0]));
        assert!(leaf_color([200.0, 120.0, 30.0]) && !leaf_color([60.0, 160.0, 60.0]));
        assert!(ember_color([255.0, 150.0, 40.0]) && !ember_color([120.0, 60.0, 30.0]));
    }
}
