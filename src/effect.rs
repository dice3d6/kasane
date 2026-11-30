//! エフェクトの動画（GDR-ANIM-017）。元の写真を背景に、描き終えた図形から選んだ「種」の写しを動かすループ。
//! 種類は `--effect-type`（今は sakura だけ）。値は試作の画面（1080×1920）を基準にし、画面の短い辺に比べて縮める。

use crate::fit::Shape;
use crate::geom::Geom;
use crate::movie::{Open, Sink};
use std::f64::consts::TAU;

/// エフェクトの種類
pub const TYPES: [&str; 1] = ["sakura"];
/// コマの数（毎秒）
const FPS: f64 = 30.0;
/// 種の上限（量で増やす分は種ではなく出る数で増やす）
pub const MAX_SEEDS: usize = 3000;
/// 色を指定したとき、塗りの色とこの距離（RGB）以内の図形を種にする
pub const COLOR_DIST: f64 = 48.0;
/// 種の大きさ: 絵の長い辺に対する割合（試作の 3〜26 px ÷ 1920）
const SIZE_MIN: f64 = 3.0 / 1920.0;
const SIZE_MAX: f64 = 26.0 / 1920.0;

/// 共通の指定
#[derive(Clone, Debug, PartialEq)]
pub struct Opts {
    /// 風の向き（度。0 = 右へ・90 = 上へ・180 = 左へ）
    pub wind: f64,
    /// 量（倍率）
    pub amount: f64,
    /// 長さ（秒）
    pub len: f64,
    pub seed: u64,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { wind: 180.0, amount: 1.0, len: 15.0, seed: 0 }
    }
}

impl Opts {
    /// コマの数と周期（秒）。周期はコマの数 ÷ 30 で、頭と終わりがつながる
    pub fn frames(&self) -> (usize, f64) {
        let n = (self.len * FPS).round().max(1.0) as usize;
        (n, n as f64 / FPS)
    }
}

/// 種: 評価の大きさの座標での中心・大きさ・向き（ラジアン）・塗りの色
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seed {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub angle: f64,
    pub color: [f64; 3],
}

/// 図形から種の形（中心・大きさ √(rx·ry)・向き）を取り出す。三角形は面積の同じ円の半径、向きはいちばん長い辺
pub fn seed_of(s: &Shape) -> Seed {
    let (x, y, size, angle) = match &s.e {
        Geom::Ellipse(e) | Geom::Rect(e) => (e.x, e.y, (e.rx * e.ry).sqrt(), e.a),
        Geom::Tri(p) => {
            let area = ((p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1)).abs() / 2.0;
            let (mut best, mut ang) = (-1.0, 0.0);
            for i in 0..3 {
                let (a, b) = (p[i], p[(i + 1) % 3]);
                let l = (b.0 - a.0).hypot(b.1 - a.1);
                if l > best {
                    best = l;
                    ang = (b.1 - a.1).atan2(b.0 - a.0);
                }
            }
            ((p[0].0 + p[1].0 + p[2].0) / 3.0, (p[0].1 + p[1].1 + p[2].1) / 3.0, (area / std::f64::consts::PI).sqrt(), ang)
        }
    };
    Seed { x, y, size, angle, color: s.color }
}

/// sakura の色の条件（淡い桃かほぼ白。試作の条件）
pub fn sakura_color(c: [f64; 3]) -> bool {
    let [r, g, b] = c;
    r > 200.0 && g > 170.0 && b > 185.0 && r >= g + 4.0
}

/// `--effect-color` の値（rrggbb をカンマで。1 色から）
pub fn parse_colors(v: &str) -> Result<Vec<[f64; 3]>, String> {
    v.split(',')
        .map(|w| {
            let h = w.trim().trim_start_matches('#');
            if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("--effect-color の色は rrggbb（16 進 6 桁）をカンマで並べます: {w}"));
            }
            let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64;
            Ok([c(0), c(2), c(4)])
        })
        .collect()
}

/// 0〜1 の乱数（番号と札から決まる。種の番号ごとに引くので、種が増えても残る種の動きは変わらない）
fn rnd(seed: u64, i: u64, k: u64) -> f64 {
    let z = crate::fit::mix(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ crate::fit::mix(i.wrapping_mul(0xD1B5_4A32_D192_ED03) ^ k));
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// 1 本の乱数の列（種ごと）
struct Rng(u64, u64, u64);
impl Rng {
    fn f(&mut self) -> f64 {
        self.2 += 1;
        rnd(self.0, self.1, self.2)
    }
}

/// 種を選ぶ。inside は評価の座標で範囲の内側か。long は絵の長い辺（評価の大きさ）。上限を超えたら等しい確率で間引く
pub fn pick(shapes: &[Shape], inside: impl Fn(f64, f64) -> bool, colors: Option<&[[f64; 3]]>, long: f64, seed: u64) -> Vec<Seed> {
    let ok_color = |c: [f64; 3]| match colors {
        Some(cs) => cs.iter().any(|d| (0..3).map(|k| (c[k] - d[k]).powi(2)).sum::<f64>() <= COLOR_DIST * COLOR_DIST),
        None => sakura_color(c),
    };
    let mut v: Vec<(usize, Seed)> = shapes
        .iter()
        .map(seed_of)
        .enumerate()
        .filter(|(_, s)| s.size >= SIZE_MIN * long && s.size <= SIZE_MAX * long && ok_color(s.color) && inside(s.x, s.y))
        .collect();
    if v.len() > MAX_SEEDS {
        v.sort_by(|a, b| rnd(seed, a.0 as u64, 99).total_cmp(&rnd(seed, b.0 as u64, 99)));
        v.truncate(MAX_SEEDS);
        v.sort_by_key(|a| a.0);
    }
    v.into_iter().map(|(_, s)| s).collect()
}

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

/// 画面の配置: 絵の左上（ox, oy）・評価の座標から画面の画素への倍率・画面の大きさ
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub ox: f64,
    pub oy: f64,
    pub scale: f64,
    pub fw: usize,
    pub fh: usize,
}

impl Place {
    /// 試作の画面（1080×1920）に対する縮尺。短い辺で比べる（横長の画面でも、同じ高さなら同じ大きさ）
    fn u(&self) -> f64 {
        self.fw.min(self.fh) as f64 / 1080.0
    }
}

/// 整数の分は必ず・端数は確率で、λ 個にする
fn count(lambda: f64, r: f64) -> usize {
    lambda.floor() as usize + usize::from(r < lambda.fract())
}

/// 風の速さ（風の向きへ）と重さ（下へ）を足した速さ（試作の (−風, 重さ) を θ で回した形。θ = 180 で試作と同じ）
pub fn velocity(theta_deg: f64, wind: f64, weight: f64) -> (f64, f64) {
    let th = theta_deg.to_radians();
    (wind * th.cos(), -wind * th.sin() + weight)
}

/// sakura の花びらを作る（種ごとに、ふだん・突風・上の外から）
pub fn sakura(seeds: &[Seed], pl: &Place, o: &Opts) -> Vec<Petal> {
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
        for _ in 0..count(0.55 * period / 15.0 * o.amount, r.f()) {
            times.push(r.f() * period);
        }
        let delay = (proj(x, y) - pmin) / gust_speed;
        for &tg in &gusts {
            for _ in 0..count(0.6 * o.amount, r.f()) {
                times.push((tg + 1.2 * r.f() * r.f() + delay).rem_euclid(period));
            }
        }
        for t0 in times {
            let gust = gusts.iter().any(|&tg| (t0 - tg).rem_euclid(period) < window);
            let k = if gust { 1.6 } else { 1.0 };
            let pr = (size * (0.55 + 0.35 * r.f())).clamp(4.0 * u, 16.0 * u);
            let ry = pr * (0.5 + 0.2 * r.f());
            let rot = s.angle.to_degrees() + 90.0 * r.f();
            let ck = 0.35 + 0.3 * r.f();
            let [cr, cg, cb] = s.color;
            let col = [cr + (255.0 - cr) * ck, cg + (178.0 - cg) * ck, cb + (200.0 - cb) * ck];
            let life = 5.5 + 4.0 * r.f();
            let wind = (50.0 + 330.0 * r.f().powf(0.8)) * k * u;
            let weight = (30.0 + 200.0 * r.f()) * u;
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
                flip: 2.0 + 4.0 * r.f(),
                spin: (r.f() - 0.5) * 260.0,
                ph: r.f() * 6.28,
                sway: (20.0 + 45.0 * r.f()) * u,
                mode: {
                    let m = r.f();
                    if m < 0.5 {
                        0
                    } else if m < 0.7 {
                        1
                    } else if m < 0.85 {
                        2
                    } else {
                        3
                    }
                },
                ra: (20.0 + 50.0 * r.f()) * u,
                rf: 1.2 + 2.0 * r.f(),
                lift: (80.0 + 160.0 * r.f()) * u,
                fq: 0.6 + 1.2 * r.f(),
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
    out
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

/// 楕円を 2×2 の標本で縁をならして重ねる
fn ellipse(buf: &mut [u8], w: usize, h: usize, (sx, sy, rx, ry, rot, al): (f64, f64, f64, f64, f64, f64), col: [f64; 3]) {
    let rmax = rx.max(ry) + 1.0;
    if sx + rmax < 0.0 || sx - rmax > w as f64 || sy + rmax < 0.0 || sy - rmax > h as f64 || al <= 0.0 || rx < 0.3 || ry < 0.3 {
        return;
    }
    let (c, s) = (rot.to_radians().cos(), rot.to_radians().sin());
    let (x0, x1) = ((sx - rmax).max(0.0) as usize, (sx + rmax).min(w as f64 - 1.0) as usize);
    let (y0, y1) = ((sy - rmax).max(0.0) as usize, (sy + rmax).min(h as f64 - 1.0) as usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let mut cov = 0.0;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (dx, dy) = (x as f64 + ox - sx, y as f64 + oy - sy);
                let (a, b) = ((dx * c + dy * s) / rx, (-dx * s + dy * c) / ry);
                if a * a + b * b <= 1.0 {
                    cov += 0.25;
                }
            }
            if cov > 0.0 {
                let a = al * cov;
                let o = (y * w + x) * 3;
                for k in 0..3 {
                    let v = buf[o + k] as f64;
                    buf[o + k] = (v + (col[k] - v) * a).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// コマ f を描く（背景の写しに花びらを重ねる）
pub fn frame(base: &[u8], pl: &Place, petals: &[Petal], f: usize, period: f64) -> Vec<u8> {
    let mut buf = base.to_vec();
    let t = f as f64 / FPS;
    for p in petals {
        if let Some(q) = pose(p, t, period, pl.u()) {
            ellipse(&mut buf, pl.fw, pl.fh, q, p.col);
        }
    }
    buf
}

/// ループの動画を書く（コマはスレッドに分けて描く）
pub fn write<S: Sink>(base: &[u8], pl: &Place, petals: &[Petal], o: &Opts, threads: usize, open: impl Open<S>) -> std::io::Result<S::Out> {
    let (n, period) = o.frames();
    let mut mov = open(pl.fw, pl.fh, n)?;
    let chunk = threads.max(1) * 2;
    let mut f = 0;
    while f < n {
        let ids: Vec<usize> = (f..(f + chunk).min(n)).collect();
        let imgs: Vec<Vec<u8>> = std::thread::scope(|sc| {
            let hs: Vec<_> = ids.iter().map(|&k| sc.spawn(move || frame(base, pl, petals, k, period))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for im in &imgs {
            mov.push(im)?;
        }
        f += ids.len();
    }
    mov.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Ellipse;

    fn sh(x: f64, y: f64, r: f64, c: [f64; 3]) -> Shape {
        Shape { e: Geom::Ellipse(Ellipse { x, y, rx: r, ry: r, a: 0.3 }), color: c, delta: 0.0 }
    }

    const PINK: [f64; 3] = [250.0, 220.0, 230.0];

    #[test]
    fn picks_seeds() {
        // 長い辺 1000 なら大きさ 1.56〜13.54。色は sakura の条件・範囲は inside
        let ss = vec![sh(10.0, 10.0, 5.0, PINK), sh(20.0, 10.0, 1.0, PINK), sh(30.0, 10.0, 20.0, PINK), sh(40.0, 10.0, 5.0, [120.0, 160.0, 140.0]), sh(600.0, 10.0, 5.0, PINK)];
        let v = pick(&ss, |x, _| x < 500.0, None, 1000.0, 0);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].x, v[0].size), (10.0, 5.0));
        // 色を指定: 48 以内
        let v = pick(&ss, |_, _| true, Some(&[[125.0, 160.0, 140.0]]), 1000.0, 0);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].x, 40.0);
        // 上限で間引く（順は元のまま・種で変わる）
        let many: Vec<Shape> = (0..4000).map(|i| sh(i as f64 * 0.2, 0.0, 5.0, PINK)).collect();
        let a = pick(&many, |_, _| true, None, 1000.0, 1);
        assert_eq!(a.len(), MAX_SEEDS);
        assert!(a.windows(2).all(|w| w[0].x < w[1].x));
        assert_ne!(a, pick(&many, |_, _| true, None, 1000.0, 2));
        // 三角形: 面積の同じ円の半径・いちばん長い辺の向き
        let t = Shape { e: Geom::Tri([(0.0, 0.0), (4.0, 0.0), (0.0, 2.0)]), color: PINK, delta: 0.0 };
        let s = seed_of(&t);
        assert!((s.size - (4.0 / std::f64::consts::PI).sqrt()).abs() < 1e-9);
        assert!((s.angle - (2.0f64).atan2(-4.0)).abs() < 1e-9);
        assert_eq!(parse_colors("f4c6d4, #FFFFFF").unwrap(), vec![[244.0, 198.0, 212.0], [255.0; 3]]);
        assert!(parse_colors("f4c6").is_err());
    }

    #[test]
    fn wind_matches_prototype() {
        // θ = 180 で試作の (−風, 重さ)。θ = 0 は左右の鏡、θ = 90 は上へ
        let (vx, vy) = velocity(180.0, 200.0, 50.0);
        assert!((vx + 200.0).abs() < 1e-9 && (vy - 50.0).abs() < 1e-9);
        let (vx, vy) = velocity(0.0, 200.0, 50.0);
        assert!((vx - 200.0).abs() < 1e-9 && (vy - 50.0).abs() < 1e-9);
        let (vx, vy) = velocity(90.0, 200.0, 50.0);
        assert!(vx.abs() < 1e-9 && (vy + 150.0).abs() < 1e-9);
    }

    #[test]
    fn loops_and_counts() {
        let pl = Place { ox: 0.0, oy: 0.0, scale: 1.0, fw: 96, fh: 160 };
        let seeds: Vec<Seed> = (0..20).map(|i| seed_of(&sh(10.0 + 3.0 * i as f64, 30.0, 4.0, PINK))).collect();
        for len in [10.0, 15.0, 23.4] {
            let o = Opts { len, ..Opts::default() };
            let (n, period) = o.frames();
            let ps = sakura(&seeds, &pl, &o);
            assert!(!ps.is_empty());
            // 寿命は周期より短い
            assert!(ps.iter().all(|p| p.life < period));
            // 周期のコマ（n）は最初のコマと同じ
            let base = vec![30u8; 96 * 160 * 3];
            assert_eq!(frame(&base, &pl, &ps, n, period), frame(&base, &pl, &ps, 0, period), "len {len}");
        }
        // 量 2 で花びらはおよそ 2 倍
        let a = sakura(&seeds, &pl, &Opts::default()).len() as f64;
        let b = sakura(&seeds, &pl, &Opts { amount: 2.0, ..Opts::default() }).len() as f64;
        assert!((b / a - 2.0).abs() < 0.35, "{a} {b}");
        // 種が増えても、前の種の花びらは同じ
        let more: Vec<Seed> = seeds.iter().copied().chain(std::iter::once(seeds[0])).collect();
        let (p, q) = (sakura(&seeds, &pl, &Opts::default()), sakura(&more, &pl, &Opts::default()));
        assert_eq!(format!("{:?}", p[0]), format!("{:?}", q[0]));
    }

    #[test]
    fn writes_all_frames() {
        let pl = Place { ox: 0.0, oy: 0.0, scale: 1.0, fw: 16, fh: 8 };
        let o = Opts { len: 10.0, ..Opts::default() };
        let out = write(&vec![0u8; 16 * 8 * 3], &pl, &[], &o, 2, crate::movie::mem).unwrap();
        let mdat = u32::from_be_bytes(out[20..24].try_into().unwrap()) as usize;
        assert_eq!(mdat, 8 + 300 * 16 * 8 * 3);
    }
}
