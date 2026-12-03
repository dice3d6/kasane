//! 崩す族（GDR-ANIM-020）: 一度きり（ループしない）。描いた図形を全部使い、評価の大きさで描く。
//! tornado-away: 写真 → 描いた絵 → 竜巻が立つ → 足元に近く小さい図形から剥がれて渦に吸い込まれる → キャンバス。
//! tornado-build はその時間の逆（竜巻が図形を吐き出して絵を組み上げる）。

use super::scatter::Tornado;
use super::{seed_of, Ctx, Fx, Opts, Place, Region, Rng};
use crate::fit::{Shape, Target};
use crate::geom::{Ellipse, Geom};
use crate::movie::Screen;
use std::f64::consts::TAU;

/// 1 つの図形が剥がれてから消えるまで（秒）
pub const FLY: f64 = 2.5;
/// 写真・移る・竜巻が立つ の区切り（秒）
const PHOTO: f64 = 1.0;
const MORPH: f64 = 2.0;
const RISE: f64 = 3.0;

pub struct Sweep<'a> {
    t: Target,
    shapes: &'a [Shape],
    photo: &'a [f64],
    /// 描き始めの地（キャンバス）と、描き終えた絵
    canvas: Vec<f64>,
    full: Vec<f64>,
    alpha: f64,
    scr: Screen,
    pl: Place,
    /// 図形ごとの剥がれる時刻・回る位相・回る速さ
    start: Vec<f64>,
    ph: Vec<f64>,
    spin: Vec<f64>,
    tornado: Tornado,
    total: f64,
    reverse: bool,
}

/// 図形を中心のまわりで k 倍し、ang（ラジアン）回し、(dx, dy) ずらす
pub fn moved(s: &Shape, dx: f64, dy: f64, k: f64, ang: f64) -> Shape {
    let c = seed_of(s);
    let e = match s.e {
        Geom::Ellipse(e) => Geom::Ellipse(Ellipse { x: e.x + dx, y: e.y + dy, rx: e.rx * k, ry: e.ry * k, a: e.a + ang }),
        Geom::Rect(e) => Geom::Rect(Ellipse { x: e.x + dx, y: e.y + dy, rx: e.rx * k, ry: e.ry * k, a: e.a + ang }),
        Geom::Digit { e, d } => Geom::Digit { e: Ellipse { x: e.x + dx, y: e.y + dy, rx: e.rx * k, ry: e.ry * k, a: e.a + ang }, d },
        Geom::Tri(p) => {
            let (si, co) = ang.sin_cos();
            Geom::Tri(p.map(|(x, y)| {
                let (ux, uy) = ((x - c.x) * k, (y - c.y) * k);
                (c.x + ux * co - uy * si + dx, c.y + ux * si + uy * co + dy)
            }))
        }
    };
    Shape { e, color: s.color, delta: s.delta }
}

/// 剥がれる順（0〜1）: 足元からの近さ 7 割・小ささ 3 割の重みで並べ、順位を等間隔にする
pub fn order(shapes: &[Shape], g: (f64, f64)) -> Vec<f64> {
    order_w(shapes, g, 0.3)
}

/// 剥がれる順（0〜1）: 中心 g からの近さ 1 − w・小ささ w の重みで並べ、順位を等間隔にする（黒い穴も使う。GDR-ANIM-041）
pub fn order_w(shapes: &[Shape], g: (f64, f64), w: f64) -> Vec<f64> {
    let n = shapes.len();
    if n == 0 {
        return vec![];
    }
    let seeds: Vec<_> = shapes.iter().map(seed_of).collect();
    let dmax = seeds.iter().map(|s| (s.x - g.0).hypot(s.y - g.1)).fold(1e-9, f64::max);
    let mut by_size: Vec<usize> = (0..n).collect();
    by_size.sort_by(|&a, &b| seeds[a].size.total_cmp(&seeds[b].size));
    let mut size_rank = vec![0.0; n];
    for (r, &i) in by_size.iter().enumerate() {
        size_rank[i] = r as f64 / (n.max(2) - 1) as f64;
    }
    let key: Vec<f64> = (0..n).map(|i| (1.0 - w) * (seeds[i].x - g.0).hypot(seeds[i].y - g.1) / dmax + w * size_rank[i]).collect();
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| key[a].total_cmp(&key[b]));
    let mut q = vec![0.0; n];
    for (r, &i) in idx.iter().enumerate() {
        q[i] = r as f64 / (n.max(2) - 1) as f64;
    }
    q
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl<'a> Sweep<'a> {
    /// c の範囲・位置・画面は評価の大きさ（倍率 1）。g は足元（評価の座標）
    #[allow(clippy::too_many_arguments)]
    pub fn new(c: &Ctx, t0: &Target, shapes: &'a [Shape], photo: &'a [f64], base: [f64; 3], scr: Screen, g: (f64, f64), o: &Opts) -> Sweep<'a> {
        let canvas: Vec<f64> = (0..t0.w * t0.h * 3).map(|i| base[i % 3]).collect();
        // 剥がれて飛ぶ図形は範囲・透明な所で切り抜かない
        let t = Target { w: t0.w, h: t0.h, px: Vec::new(), mask: vec![true; t0.w * t0.h], params: t0.params.clone(), palette: Vec::new(), digit: t0.digit.clone() };
        let mut full = canvas.clone();
        for s in shapes {
            t.apply_alpha(&mut full, s, t.params.alpha);
        }
        let total = o.frames().1;
        let q = order(shapes, g);
        let span = (total - 8.0).max(0.5);
        let start = q.iter().map(|q| RISE + q * span).collect();
        let (ph, spin) = (0..shapes.len())
            .map(|i| {
                let mut r = Rng(o.seed, i as u64, 131);
                (r.f() * TAU, r.r(-4.0, 4.0))
            })
            .unzip();
        // 竜巻の渦（足元は画面の座標）。写しは持たない
        let tc = Ctx { name: "tornado", seeds: &[], pl: c.pl, o: o.clone(), region: c.region.clone(), colors: vec![], base: c.base, at: Some((c.pl.ox + g.0, c.pl.oy + g.1)) };
        Sweep { alpha: t.params.alpha, t, shapes, photo, canvas, full, scr, pl: c.pl, start, ph, spin, tornado: Tornado::new(&tc), total, reverse: c.name == "tornado-build" }
    }

    /// 剥がれてから a 秒の図形 i（評価の座標）。消えていれば None
    fn flying(&self, i: usize, a: f64, tt: f64) -> Option<(Shape, f64)> {
        if !(0.0..FLY).contains(&a) {
            return None;
        }
        let s = &self.shapes[i];
        let c = seed_of(s);
        let tw = &self.tornado;
        let (top, bot) = (tw.top_y(), tw.bot_y());
        // 足元へ引き寄せられ（0.8 秒）、渦を巻いて昇る
        let b = smooth(a / 0.8);
        let up = ((a - 0.3).max(0.0) / (FLY - 0.3)).powf(1.2);
        let ty = bot - (bot - top) * up;
        let (r, ax) = tw.at(ty, tt);
        // 引き寄せる間に、渦の太さに収まるまで縮める
        let fit = (0.8 * r / c.size.max(1e-6)).min(1.0);
        let ang = self.ph[i] + 6.0 * a;
        let (sx, sy) = (ax + r * ang.cos() - self.pl.ox, ty + 0.12 * r * ang.sin() - self.pl.oy);
        let (x, y) = (c.x + (sx - c.x) * b, c.y + (sy - c.y) * b);
        let k = (1.0 + (fit - 1.0) * b) * (1.0 - 0.7 * a / FLY);
        let al = self.alpha * ((FLY - a) / 0.6).min(1.0);
        Some((moved(s, x - c.x, y - c.y, k, self.spin[i] * a), al))
    }

    /// 流れの時刻 tt の絵（評価の大きさ）
    fn picture(&self, tt: f64) -> Vec<f64> {
        if tt < PHOTO {
            return self.photo.to_vec();
        }
        if tt < MORPH {
            let k = smooth(tt - PHOTO);
            return self.photo.iter().zip(&self.full).map(|(p, f)| p + (f - p) * k).collect();
        }
        if tt < RISE {
            return self.full.clone();
        }
        // 収まっている図形と飛ぶ図形を、描いた順に重ねる（剥がれた瞬間に色が飛ばない）
        let mut cur = self.canvas.clone();
        for (i, s) in self.shapes.iter().enumerate() {
            if tt < self.start[i] {
                self.t.apply_alpha(&mut cur, s, self.alpha);
            } else if let Some((m, al)) = self.flying(i, tt - self.start[i], tt) {
                self.t.apply_alpha(&mut cur, &m, al);
            }
        }
        cur
    }
}

impl Fx for Sweep<'_> {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let tt = if self.reverse { self.total - t } else { t };
        let img = self.scr.render(&self.picture(tt));
        buf.copy_from_slice(&img);
        // 竜巻: 立ち上がる（2〜3 秒）・消える（T − 2.5〜T − 1 秒）
        let k = smooth(tt - MORPH).min(smooth((self.total - 1.0 - tt) / 1.5));
        if k > 0.0 {
            self.tornado.funnel(buf, tt, k);
        }
    }
    fn note(&self) -> String {
        format!("{}・図形 {}", if self.reverse { "竜巻が組み上げる" } else { "竜巻で崩れる" }, self.shapes.len())
    }
}

/// 崩す族の画面（評価の大きさ・倍率 1）と範囲
pub fn place(w: usize, h: usize, aspect: Option<(usize, usize)>) -> (Screen, Place, Region) {
    let scr = Screen::new(w, h, aspect);
    let pl = Place { ox: scr.ox as f64, oy: scr.oy as f64, scale: 1.0, fw: scr.fw, fh: scr.fh, iw: w, ih: h };
    let rg = Region::rect(&pl, (0.0, 0.0, 1.0, 1.0));
    (scr, pl, rg)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{sh, PINK};
    use super::*;
    use crate::fit::Params;

    #[test]
    fn sweeps_away_and_builds() {
        let (w, h) = (60, 40);
        let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: Params::default(), palette: Vec::new(), digit: None };
        let shapes: Vec<Shape> = (0..30).map(|i| sh(5.0 + (i % 10) as f64 * 5.0, 8.0 + (i / 10) as f64 * 10.0, 3.0 + (i % 3) as f64, PINK)).collect();
        let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
        let (scr, pl, rg) = place(w, h, None);
        let base = vec![0u8; pl.fw * pl.fh * 3];
        let frame = |sw: &Sweep, f: usize| {
            let mut b = base.clone();
            sw.draw(&mut b, f as f64 / 30.0);
            b
        };
        for len in [10.0, 60.0] {
            let o = Opts { len, ..Opts::default() };
            let (n, total) = o.frames();
            let mk = |name| {
                let c = Ctx { name, seeds: &[], pl, o: o.clone(), region: rg.clone(), colors: vec![], base: &base, at: None };
                Sweep::new(&c, &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, (30.0, 38.0), &o)
            };
            let (away, build) = (mk("tornado-away"), mk("tornado-build"));
            let (ph, cv, full) = (scr.render(&photo), scr.render(&away.canvas), scr.render(&away.full));
            // 崩れる: 最初は写真・最後に書くコマはキャンバスだけ。2〜3 秒は描き終えた絵（竜巻が現れる前の 2 秒ちょうど）
            assert!(frame(&away, 0) == ph && frame(&away, n - 1) == cv, "len {len}");
            assert!(frame(&away, 60) == full);
            // T − 2.5 秒より後に図形は残らない
            assert!(away.start.iter().all(|s| s + FLY <= total - 2.5 + 1e-9));
            // 組み上げる: 崩れるの逆の順（コマ f は崩れるの時刻 T − f/30）
            for f in [0, 37, n / 2, n - 1] {
                let mut b = base.clone();
                away.draw(&mut b, total - f as f64 / 30.0);
                assert!(frame(&build, f) == b, "len {len} f {f}");
            }
        }
        // 剥がれる順: 足元に近く小さい図形が先
        let q = order(&shapes, (30.0, 38.0));
        let near = (0..30).min_by(|&a, &b| q[a].total_cmp(&q[b])).unwrap();
        assert!(seed_of(&shapes[near]).y > 25.0);
        // 図形を動かす: 中心が (dx, dy) ずれ、大きさが k 倍
        let m = moved(&shapes[0], 3.0, -2.0, 0.5, 0.0);
        let (a, b) = (seed_of(&shapes[0]), seed_of(&m));
        assert!((b.x - a.x - 3.0).abs() < 1e-9 && (b.y - a.y + 2.0).abs() < 1e-9 && (b.size - a.size * 0.5).abs() < 1e-9);
    }

    #[test]
    fn tornado_foot() {
        // --effect-at: 軸は X・下の端は Y・高さは「上の端まで」と「絵の高さの 35%」の大きいほう
        let (_, pl, rg) = place(100, 200, None);
        let base = vec![0u8; pl.fw * pl.fh * 3];
        let c = Ctx { name: "tornado", seeds: &[], pl, o: Opts::default(), region: rg, colors: vec![], base: &base, at: Some((30.0, 40.0)) };
        let tw = Tornado::new(&c);
        assert!((tw.bot_y() - 40.0).abs() < 1e-9 && (tw.top_y() - (40.0 - 70.0)).abs() < 1e-9);
        assert!((tw.at(40.0, 0.0).1 - 30.0).abs() < 1e-9);
    }
}
