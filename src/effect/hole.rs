//! 崩す族の黒い穴（GDR-ANIM-041）: 一度きり。描いた図形を全部使い、評価の大きさで描く。
//! blackhole-away: 写真 → 描いた絵 → ゆっくり回る黒い穴が開く → 穴に近い図形から渦を巻いて吸い込まれ、縮みながらフェードして消える → 穴が閉じ、キャンバス。
//! blackhole-build はその時間の逆（穴から図形が出てきて絵が組み上がる）。値は表から読む `--effect-hole-*`。

use super::draw;
use super::sweep::{moved, order_w};
use super::{seed_of, Fx, Opts, Rng};
use crate::fit::{Shape, Target};
use crate::movie::Screen;
use crate::opts::{Set, Spec, Ty};
use std::f64::consts::TAU;

/// オプションの頭の名前
pub const PREFIX: &str = "--effect-hole-";

/// オプションの表（GDR-ANIM-041 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "radius", ty: Ty::Num(0.01, 0.5, 0.09), help: "穴の半径（絵の短い辺に対する割合）" },
    Spec { name: "spin", ty: Ty::Num(-2.0, 2.0, 0.08), help: "穴が回る速さ（回転毎秒。正で反時計回り・負で時計回り）" },
    Spec { name: "fade", ty: Ty::Num(0.5, 10.0, 2.5), help: "1 つの図形が吸い込まれ始めてから消えるまで（秒）" },
    Spec { name: "swirl", ty: Ty::Num(0.0, 6.0, 1.5), help: "吸い込まれる間に穴のまわりを回る数（周）" },
    Spec { name: "open", ty: Ty::Num(0.1, 5.0, 1.0), help: "穴が開く長さ（秒）" },
    Spec { name: "accel", ty: Ty::Num(0.3, 3.0, 1.6), help: "吸い込まれ始めの割り当ての曲がり（1 で等間隔・大きいほど後に詰まる）" },
    Spec { name: "order", ty: Ty::Choice(&["near", "far", "random"], "near"), help: "吸い込まれる順（near 穴に近く小さい図形から・far 遠い図形から・random ばらばら）" },
    Spec { name: "order-size", ty: Ty::Num(0.0, 1.0, 0.3), help: "順の重みの小ささの割合（残りが穴からの近さ）" },
    Spec { name: "close", ty: Ty::Num(0.1, 5.0, 1.0), help: "穴が閉じる長さ（秒）" },
    Spec { name: "hold", ty: Ty::Num(0.0, 5.0, 0.5), help: "最後にキャンバスだけで止める長さ（秒）" },
    Spec { name: "shrink-time", ty: Ty::Num(0.1, 3.0, 0.6), help: "吸い込まれ始めに縮める長さ（秒）" },
    Spec { name: "shrink-fit", ty: Ty::Num(0.1, 2.0, 0.6), help: "縮める先（穴の半径に対する割合）" },
    Spec { name: "rim-at", ty: Ty::Num(0.3, 0.95, 0.75), help: "図形が穴の縁に着く時（吸い込まれる長さに対する割合。残りで中心へ）" },
    Spec { name: "keep", ty: Ty::Num(0.0, 1.0, 0.85), help: "縁に着いた時の不透明さ（元に対する割合。その後 0 へ）" },
    Spec { name: "arms", ty: Ty::Num(0.0, 8.0, 3.0), help: "穴の中の渦の腕の本数（整数。0 で腕なし）" },
    Spec { name: "arm-light", ty: Ty::Num(0.0, 1.0, 0.25), help: "腕の明るさ" },
    Spec { name: "ring", ty: Ty::Num(0.0, 2.0, 0.7), help: "縁の光の輪の明るさ（0 で輪なし）" },
    Spec { name: "ring-width", ty: Ty::Num(0.02, 1.0, 0.12), help: "輪の太さ（穴の半径に対する割合）" },
    Spec { name: "glow", ty: Ty::Num(0.0, 3.0, 0.8), help: "輪のまわりのにじみの広さ（穴の半径に対する割合。0 でなし）" },
    Spec { name: "ring-color", ty: Ty::Color("8f7bff"), help: "縁の光の輪と腕の色" },
    Spec { name: "color", ty: Ty::Color("000000"), help: "穴の色" },
];

/// 既定の値の表
pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 写真・移る の区切り（秒。竜巻と共通）
const PHOTO: f64 = 1.0;
const MORPH: f64 = 2.0;

/// 表から読んだ値
#[derive(Clone, Debug)]
pub struct Params {
    pub radius: f64,
    pub spin: f64,
    pub fade: f64,
    pub swirl: f64,
    pub open: f64,
    pub accel: f64,
    pub order: String,
    pub order_size: f64,
    pub close: f64,
    pub hold: f64,
    pub shrink_time: f64,
    pub shrink_fit: f64,
    pub rim_at: f64,
    pub keep: f64,
    pub arms: f64,
    pub arm_light: f64,
    pub ring: f64,
    pub ring_width: f64,
    pub glow: f64,
    pub ring_color: [f64; 3],
    pub color: [f64; 3],
}

impl Params {
    pub fn from(s: &Set) -> Params {
        Params {
            radius: s.num("radius"),
            spin: s.num("spin"),
            fade: s.num("fade"),
            swirl: s.num("swirl"),
            open: s.num("open"),
            accel: s.num("accel"),
            order: s.str("order").to_string(),
            order_size: s.num("order-size"),
            close: s.num("close"),
            hold: s.num("hold"),
            shrink_time: s.num("shrink-time"),
            shrink_fit: s.num("shrink-fit"),
            rim_at: s.num("rim-at"),
            keep: s.num("keep"),
            arms: s.num("arms"),
            arm_light: s.num("arm-light"),
            ring: s.num("ring"),
            ring_width: s.num("ring-width"),
            glow: s.num("glow"),
            ring_color: s.color("ring-color"),
            color: s.color("color"),
        }
    }

    /// 吸い込まれ始めの幅（秒）。0.5 より短ければ誤り
    pub fn span(&self, total: f64) -> f64 {
        total - MORPH - self.open - self.fade - self.close - self.hold
    }

    /// 長さの検査（描く前に）
    pub fn check(&self, len: f64) -> Result<(), String> {
        if self.arms.fract() != 0.0 {
            return Err(format!("--effect-hole-arms は 0〜8 の整数です: {}", self.arms));
        }
        if self.span(len) < 0.5 {
            let need = len - self.span(len) + 0.5;
            return Err(format!(
                "黒い穴の吸い込む時間が足りません（長さ {len} 秒 − 2 − open {} − fade {} − close {} − hold {} が 0.5 秒より短い）。--effect-len を {:.1} 秒以上にするか、--effect-hole-fade・open・close・hold を短く",
                self.open, self.fade, self.close, self.hold, need.ceil()
            ));
        }
        Ok(())
    }
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub struct BlackHole<'a> {
    t: Target,
    shapes: &'a [Shape],
    photo: &'a [f64],
    canvas: Vec<f64>,
    full: Vec<f64>,
    alpha: f64,
    scr: Screen,
    p: Params,
    /// 穴の中心（評価の座標）と開いた時の半径（画素）
    g: (f64, f64),
    r0: f64,
    /// 図形ごとの吸い込まれ始めの時刻・回る速さ
    start: Vec<f64>,
    spin: Vec<f64>,
    total: f64,
    reverse: bool,
}

impl<'a> BlackHole<'a> {
    /// t0 は評価の大きさの描く道具・g は穴の中心（評価の座標）
    #[allow(clippy::too_many_arguments)]
    pub fn new(name: &str, t0: &Target, shapes: &'a [Shape], photo: &'a [f64], base: [f64; 3], scr: Screen, g: (f64, f64), o: &Opts, p: Params) -> BlackHole<'a> {
        let canvas: Vec<f64> = (0..t0.w * t0.h * 3).map(|i| base[i % 3]).collect();
        // 吸い込まれる図形は範囲・透明な所で切り抜かない
        let t = Target { w: t0.w, h: t0.h, px: Vec::new(), mask: vec![true; t0.w * t0.h], params: t0.params.clone(), palette: Vec::new(), digit: t0.digit.clone() };
        let mut full = canvas.clone();
        for s in shapes {
            t.apply_alpha(&mut full, s, t.params.alpha);
        }
        let total = o.frames().1;
        let n = shapes.len();
        let q: Vec<f64> = match p.order.as_str() {
            "far" => order_w(shapes, g, p.order_size).iter().map(|q| 1.0 - q).collect(),
            "random" => {
                let mut idx: Vec<(f64, usize)> = (0..n).map(|i| (Rng(o.seed, i as u64, 173).f(), i)).collect();
                idx.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut q = vec![0.0; n];
                for (r, &(_, i)) in idx.iter().enumerate() {
                    q[i] = r as f64 / (n.max(2) - 1) as f64;
                }
                q
            }
            _ => order_w(shapes, g, p.order_size),
        };
        let s0 = MORPH + p.open;
        let span = p.span(total).max(0.0);
        // 始めは少なく後で多く（accel > 1 で後に詰まる）
        let start = q.iter().map(|q| s0 + span * q.powf(1.0 / p.accel)).collect();
        let spin = (0..n).map(|i| Rng(o.seed, i as u64, 137).r(-2.0, 2.0)).collect();
        let r0 = p.radius * t0.w.min(t0.h) as f64;
        BlackHole { alpha: t.params.alpha, t, shapes, photo, canvas, full, scr, p, g, r0, start, spin, total, reverse: name == "blackhole-build" }
    }

    /// 流れの時刻 tt の穴の半径
    fn radius(&self, tt: f64) -> f64 {
        let opened = smooth((tt - MORPH) / self.p.open);
        let closing = smooth((self.total - self.p.hold - tt) / self.p.close);
        self.r0 * opened.min(closing)
    }

    /// 渦の向き（画面の角度の増える向き。y が下向きなので、正の spin = 反時計回り = 角度が減る）
    fn dir(&self) -> f64 {
        if self.p.spin < 0.0 {
            1.0
        } else {
            -1.0
        }
    }

    /// 吸い込まれ始めてから a 秒の図形 i（評価の座標）と不透明さ。消えていれば None
    fn flying(&self, i: usize, a: f64) -> Option<(Shape, f64)> {
        let p = &self.p;
        if !(0.0..p.fade).contains(&a) {
            return None;
        }
        let s = &self.shapes[i];
        let c = seed_of(s);
        let u = a / p.fade;
        let (dx0, dy0) = (c.x - self.g.0, c.y - self.g.1);
        let d0 = dx0.hypot(dy0);
        let th0 = dy0.atan2(dx0);
        // 近づき方: rim_at で縁に着き（だんだん速く）、残りで中心へ
        let rim = (self.r0 * 0.95).min(d0);
        let d = if u < p.rim_at {
            let v = u / p.rim_at;
            rim + (d0 - rim) * (1.0 - v * v)
        } else {
            rim * (1.0 - (u - p.rim_at) / (1.0 - p.rim_at))
        };
        // 渦: 中へ行くほど速く回る
        let th = th0 + self.dir() * p.swirl * TAU * u.powf(1.5);
        let (x, y) = (self.g.0 + d * th.cos(), self.g.1 + d * th.sin());
        // 縮み: shrink_time で穴の半径 × shrink_fit まで（1 まで）、中心に着くまでにさらに 0.2 倍へ
        let fit = (p.shrink_fit * self.r0 / c.size.max(1e-6)).min(1.0);
        let k = (1.0 + (fit - 1.0) * smooth(a / p.shrink_time)) * (1.0 - 0.8 * u);
        // 不透明さ: 縁までは keep までゆっくり、縁を越えて 0 へ
        let al = if u < p.rim_at { 1.0 - (1.0 - p.keep) * u / p.rim_at } else { p.keep * (1.0 - (u - p.rim_at) / (1.0 - p.rim_at)) };
        Some((moved(s, x - c.x, y - c.y, k, th - th0 + self.spin[i] * a), self.alpha * al))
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
        let mut cur = self.canvas.clone();
        for (i, s) in self.shapes.iter().enumerate() {
            if tt < self.start[i] {
                self.t.apply_alpha(&mut cur, s, self.alpha);
            } else if let Some((m, al)) = self.flying(i, tt - self.start[i]) {
                self.t.apply_alpha(&mut cur, &m, al);
            }
        }
        cur
    }

    /// 穴を画面に描く（回る腕・縁の光の輪・にじみ）
    fn hole(&self, buf: &mut [u8], tt: f64) {
        let r = self.radius(tt);
        if r < 0.5 {
            return;
        }
        let p = &self.p;
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let (cx, cy) = (self.g.0 + self.scr.ox as f64, self.g.1 + self.scr.oy as f64);
        let k = r / self.r0;
        let rot = p.spin * TAU * tt;
        let rw = (p.ring_width * r).max(0.8);
        let reach = r + (3.0 * rw).max(p.glow * r * 3.0);
        let (x0, x1) = (((cx - reach).floor().max(0.0)) as usize, ((cx + reach).ceil().min(fw as f64 - 1.0)).max(0.0) as usize);
        let (y0, y1) = (((cy - reach).floor().max(0.0)) as usize, ((cy + reach).ceil().min(fh as f64 - 1.0)).max(0.0) as usize);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                let d = dx.hypot(dy);
                if d > reach {
                    continue;
                }
                let o = (y * fw + x) * 3;
                let phi = dy.atan2(dx) + rot;
                // 穴の中（縁は 1 画素でなめらかに）
                let cover = (r - d + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let mut col = p.color;
                    if p.arms > 0.0 && p.arm_light > 0.0 {
                        let f = d / r;
                        let w = 0.5 + 0.5 * (p.arms * phi + 5.0 * f).cos();
                        let b = p.arm_light * w.powi(3) * f * (1.0 - f).max(0.0).sqrt() * 2.0;
                        for c in 0..3 {
                            col[c] += (p.ring_color[c] - col[c]) * b.min(1.0);
                        }
                    }
                    draw::blend(buf, o, col, cover);
                }
                // 縁の光の輪（明るさのむらが回る）とにじみ
                if p.ring > 0.0 {
                    let mot = 0.6 + 0.25 * (2.0 * phi + 0.7).cos() + 0.15 * (5.0 * phi + 2.1).cos();
                    let ring = (-((d - r) / rw).powi(2)).exp();
                    let glow = if p.glow > 0.0 && d > r { 0.35 * (-(d - r) / (p.glow * r)).exp() } else { 0.0 };
                    let a = p.ring * k * mot * (ring + glow);
                    if a > 0.002 {
                        draw::add(buf, o, p.ring_color, a.min(2.0));
                    }
                }
            }
        }
    }
}

impl Fx for BlackHole<'_> {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let tt = if self.reverse { self.total - t } else { t };
        let img = self.scr.render(&self.picture(tt));
        buf.copy_from_slice(&img);
        self.hole(buf, tt);
    }
    fn note(&self) -> String {
        format!(
            "{}・図形 {}・穴の半径 {:.0} 画素・{:.2} 回転毎秒・消えるまで {:.1} 秒",
            if self.reverse { "黒い穴から組み上がる" } else { "黒い穴に吸い込まれる" },
            self.shapes.len(),
            self.r0,
            self.p.spin,
            self.p.fade
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::sweep::place;
    use super::super::tests::{sh, PINK};
    use super::*;
    use crate::fit::Params as FitParams;

    #[test]
    fn swallows_and_builds() {
        let (w, h) = (60, 40);
        let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
        let shapes: Vec<Shape> = (0..30).map(|i| sh(5.0 + (i % 10) as f64 * 5.0, 8.0 + (i / 10) as f64 * 10.0, 3.0 + (i % 3) as f64, PINK)).collect();
        let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
        let (scr, _, _) = place(w, h, None);
        let blank = vec![0u8; scr.fw * scr.fh * 3];
        let frame = |b: &BlackHole, f: usize| {
            let mut buf = blank.clone();
            b.draw(&mut buf, f as f64 / 30.0);
            buf
        };
        for (len, order) in [(10.0, "near"), (60.0, "far"), (12.0, "random")] {
            let o = Opts { len, ..Opts::default() };
            let (n, total) = o.frames();
            let mut s = defaults();
            s.force("order", order).unwrap();
            let p = Params::from(&s);
            p.check(len).unwrap();
            let mk = |name| BlackHole::new(name, &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, (30.0, 20.0), &o, p.clone());
            let (away, build) = (mk("blackhole-away"), mk("blackhole-build"));
            let (ph, cv) = (scr.render(&photo), scr.render(&away.canvas));
            // 最初は写真・最後のコマはキャンバスだけ（穴は閉じている）・2 秒ちょうどは描き終えた絵
            assert!(frame(&away, 0) == ph && frame(&away, n - 1) == cv, "len {len}");
            assert!(frame(&away, 60) == scr.render(&away.full));
            // 穴が閉じ始める前に図形は全部消える
            assert!(away.start.iter().all(|s| s + p.fade <= total - p.hold - p.close + 1e-9), "len {len}");
            // 開いている間は穴の中心が穴の色
            let mid = ((20 + scr.oy) * scr.fw + 30 + scr.ox) * 3;
            assert!(frame(&away, (4.0 * 30.0) as usize)[mid..mid + 3] == [0, 0, 0]);
            // 組み上げる: 時間の逆
            for f in [0, 37, n / 2, n - 1] {
                let mut b = blank.clone();
                away.draw(&mut b, total - f as f64 / 30.0);
                assert!(frame(&build, f) == b, "len {len} f {f}");
            }
        }
        // 吸い込まれる図形: 縁で keep、終わりで中心へ・不透明さ 0 に近づく
        let o = Opts { len: 12.0, ..Opts::default() };
        let p = Params::from(&defaults());
        let b = BlackHole::new("blackhole-away", &t, &shapes, &photo, [0.0; 3], scr, (30.0, 20.0), &o, p.clone());
        let (m, al) = b.flying(0, p.fade * 0.999).unwrap();
        let c = seed_of(&m);
        assert!((c.x - 30.0).hypot(c.y - 20.0) < 0.1 && al < 0.01);
        assert!(b.flying(0, p.fade).is_none());
        let (_, al) = b.flying(0, p.fade * p.rim_at).unwrap();
        assert!((al - b.alpha * p.keep).abs() < 1e-9);
    }

    #[test]
    fn length_check() {
        let p = Params::from(&defaults());
        assert!(p.check(10.0).is_ok());
        let mut s = defaults();
        s.force("fade", "8").unwrap();
        assert!(Params::from(&s).check(10.0).is_err() && Params::from(&s).check(15.0).is_ok());
        s.force("arms", "2.5").unwrap();
        assert!(Params::from(&s).check(30.0).is_err());
    }
}
