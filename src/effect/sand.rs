//! 崩す族の砂（GDR-ANIM-023）: 一度きり。写真が 1 点から丸く広がる縁で砂の粒になって散り、
//! 下の描いた絵（sand。縁が焼けて光る）かキャンバスの地（sand-away）が現れる。評価の大きさで描く。

use super::{draw, rnd, Fx, Opts};
use crate::movie::Screen;
use std::f64::consts::TAU;

/// 写真のまま・崩れ終わってから止める長さ（秒）
const HOLD0: f64 = 2.0;
const HOLD1: f64 = 4.0;
/// 光る縁の幅（1280 の画面で、崩れた側・残る側の画素）と、粒が縁の色から冷める時間（秒）
const GLOW_IN: f64 = 18.0;
const GLOW_OUT: f64 = 30.0;
const COOL: f64 = 0.7;

pub struct Sand<'a> {
    photo: &'a [f64],
    /// 下に現れるもの（描いた絵か地。photo と同じ大きさ）
    under: Vec<f64>,
    w: usize,
    h: usize,
    scr: Screen,
    /// 流れる世界（絵を上下左右に裏返しながら並べたもの。GDR-ANIM-023）: 左上（絵の座標）・幅・高さと、カメラの速さ（画素毎秒）
    wx0: i64,
    wy0: i64,
    ww: usize,
    wh: usize,
    vel: (f64, f64),
    /// 世界の画素ごとの崩れる時刻（番号は wi）
    tc: Vec<f64>,
    /// 粒になる世界の画素（崩れる時刻の順）
    grains: Vec<(f64, u32)>,
    /// 縁と粒の光の色（sand だけ）
    glow: Option<[f64; 3]>,
    /// 粒が飛ぶ向き（単位の向き）
    dir: (f64, f64),
    /// 前線の速さ（画素毎秒）と、1280 の画面に対する倍率
    front: f64,
    u: f64,
    seed: u64,
    /// 余白をこの色で埋める（透明で書くとき。なければぼかした絵。GDR-ANIM-024）
    margin: Option<[f64; 3]>,
}

impl<'a> Sand<'a> {
    /// photo・under は w×h。g は崩れの始まり（絵の座標。崩れ始めの時刻の画面の位置で、以後は絵と一緒に流れる）。
    /// slide は絵が流れる向き（度。0 右へ・90 上へ・180 左へ・270 下へ）と速さ（画素毎秒。0 なら流れない）。粒は o.wind の向きへ飛ぶ
    #[allow(clippy::too_many_arguments)]
    pub fn new(photo: &'a [f64], under: Vec<f64>, w: usize, h: usize, scr: Screen, g: (f64, f64), glow: Option<[f64; 3]>, slide: (f64, f64), o: &Opts) -> Sand<'a> {
        let total = o.frames().1;
        let (t0, t1) = (HOLD0, (total - HOLD1).max(HOLD0 + 1.0));
        let u = w.max(h) as f64 / 1280.0;
        // カメラは絵の流れと逆へ動く
        let th = slide.0.to_radians();
        let vel = (-slide.1 * th.cos(), slide.1 * th.sin());
        let (ex, ey) = (vel.0 * total, vel.1 * total);
        let (wx0, wy0) = (ex.min(0.0).floor() as i64 - 1, ey.min(0.0).floor() as i64 - 1);
        let (ww, wh) = ((ex.abs().ceil() as usize) + w + 3, (ey.abs().ceil() as usize) + h + 3);
        let (gx, gy) = (g.0 + vel.0 * t0, g.1 + vel.1 * t0);
        // 世界の画素ごとの「縁が届く距離」: 点からの距離 + 場所で決まる縁の波 + 砂目（縁の 40 画素ほどがまだらに抜ける）
        let dd: Vec<f64> = (0..ww * wh)
            .map(|i| {
                let (x, y) = (((i % ww) as i64 + wx0) as f64 + 0.5, ((i / ww) as i64 + wy0) as f64 + 0.5);
                let (sx, sy) = (x / u, y / u);
                let jag = 22.0 * (sx * 0.031).sin() * (sy * 0.043).cos() + 10.0 * (sx * 0.11 + sy * 0.07).sin();
                (x - gx).hypot(y - gy) + u * (jag + 40.0 * rnd(o.seed, i as u64, 401))
            })
            .collect();
        // 崩れ終わる時刻 t1 までに画面に出る所（カメラが 0〜t1 に動く間に見える四角）がすべて崩れるように、前線は一定の速さで広がる
        let (cx1, cy1) = (vel.0 * t1, vel.1 * t1);
        let seen = |i: usize| {
            let (x, y) = (((i % ww) as i64 + wx0) as f64, ((i / ww) as i64 + wy0) as f64);
            x >= cx1.min(0.0) - 1.0 && x <= cx1.max(0.0) + w as f64 + 1.0 && y >= cy1.min(0.0) - 1.0 && y <= cy1.max(0.0) + h as f64 + 1.0
        };
        let dmax = (0..ww * wh).filter(|&i| seen(i)).map(|i| dd[i]).fold(1e-9, f64::max);
        let front = dmax / (t1 - t0);
        // その先（まだ画面の外）は t1 に崩す
        let tc: Vec<f64> = dd.iter().map(|&d| t0 + (d.max(0.0) / front).min(t1 - t0)).collect();
        // 粒: 画素の一部（量で増える）
        let keep = (0.06 * o.amount).min(1.0);
        let mut grains: Vec<(f64, u32)> = (0..ww * wh).filter(|&i| seen(i) && rnd(o.seed, i as u64, 402) < keep).map(|i| (tc[i] + 0.15 * rnd(o.seed, i as u64, 407), i as u32)).collect();
        grains.sort_by(|a, b| a.0.total_cmp(&b.0));
        let tw = o.wind.to_radians();
        Sand { photo, under, w, h, scr, wx0, wy0, ww, wh, vel, tc, grains, glow, dir: (tw.cos(), -tw.sin()), front, u, seed: o.seed, margin: None }
    }

    /// 余白を色 c で埋める（透明で書くとき。GDR-ANIM-024）
    pub fn with_margin(mut self, c: [f64; 3]) -> Self {
        self.margin = Some(c);
        self
    }

    /// 絵の座標 x（はみ出してよい）が、絵のどの列か（隣の絵は裏返す。行も同じ）
    fn fold(x: i64, n: usize) -> usize {
        let m = x.rem_euclid(2 * n as i64) as usize;
        if m < n { m } else { 2 * n - 1 - m }
    }

    /// 世界の画素の番号（絵の座標 (x, y)）
    fn wi(&self, x: i64, y: i64) -> usize {
        let (i, j) = ((x - self.wx0).clamp(0, self.ww as i64 - 1) as usize, (y - self.wy0).clamp(0, self.wh as i64 - 1) as usize);
        j * self.ww + i
    }

    /// 絵の座標 (x, y) の時刻 t の色（粒は除く）
    fn at(&self, x: i64, y: i64, t: f64) -> [f64; 3] {
        let wi = self.wi(x, y);
        // 縁からの距離（画素。正は崩れた側）
        let e = (t - self.tc[wi]) * self.front;
        let o = (Self::fold(y, self.h) * self.w + Self::fold(x, self.w)) * 3;
        let mut c = if e < 0.0 { [self.photo[o], self.photo[o + 1], self.photo[o + 2]] } else { [self.under[o], self.under[o + 1], self.under[o + 2]] };
        if let Some(gc) = self.glow {
            // 縁が光る（崩れた側 18・残る側 30 画素。ちらつく）。残る側は焦げる
            let (gi, go) = (GLOW_IN * self.u, GLOW_OUT * self.u);
            let g = if e >= 0.0 { (1.0 - e / gi).max(0.0) } else { 0.6 * (1.0 - -e / go).max(0.0) };
            if g > 0.0 {
                if e < 0.0 {
                    for v in c.iter_mut() {
                        *v *= 1.0 - 0.45 * g;
                    }
                }
                let fl = 0.85 + 0.15 * (23.0 * t).sin() * (7.0 * t).cos();
                for k in 0..3 {
                    c[k] += (gc[k] - c[k]) * g * g * fl * 0.85;
                }
            }
        }
        c
    }

    /// 時刻 t の絵（粒は除く）。流れの端数は隣の画素と混ぜる
    fn picture(&self, t: f64) -> Vec<f64> {
        let (camx, camy) = (self.vel.0 * t, self.vel.1 * t);
        let (cx, fx, cy, fy) = (camx.floor() as i64, camx - camx.floor(), camy.floor() as i64, camy - camy.floor());
        let mut out = Vec::with_capacity(self.w * self.h * 3);
        for y in 0..self.h as i64 {
            for x in 0..self.w as i64 {
                let p = self.at(cx + x, cy + y, t);
                if fx < 1e-9 && fy < 1e-9 {
                    out.extend(p);
                    continue;
                }
                let (q, r, s) = (self.at(cx + x + 1, cy + y, t), self.at(cx + x, cy + y + 1, t), self.at(cx + x + 1, cy + y + 1, t));
                out.extend((0..3).map(|k| (p[k] * (1.0 - fx) + q[k] * fx) * (1.0 - fy) + (r[k] * (1.0 - fx) + s[k] * fx) * fy));
            }
        }
        out
    }
}

impl Fx for Sand<'_> {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let pic = self.picture(t);
        match self.margin {
            None => buf.copy_from_slice(&self.scr.render(&pic)),
            Some(m) => super::render_margin(&self.scr, &pic, m, buf),
        }
        // 粒（元の試作の動き）: 風の向きへ加速しながら飛び、いったん上がってから落ち、揺れる。3 → 2 → 1 画素の四角。余白へも出る。流れと一緒に動く
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let (ox, oy) = (self.scr.ox as f64, self.scr.oy as f64);
        let u = self.u;
        let cam = (self.vel.0 * t, self.vel.1 * t);
        let lo = self.grains.partition_point(|g| g.0 < t - 3.8);
        let hi = self.grains.partition_point(|g| g.0 <= t);
        for &(t0, i) in &self.grains[lo..hi] {
            let i = i as usize;
            let r = |k: u64| rnd(self.seed, i as u64, k);
            let life = 2.0 + 1.8 * r(408);
            let e = t - t0;
            if e >= life {
                continue;
            }
            let (wx, wy) = ((i % self.ww) as i64 + self.wx0, (i / self.ww) as i64 + self.wy0);
            let ph = r(405) * TAU;
            let (sp, up) = ((60.0 + 160.0 * r(404)) * u, (30.0 + 90.0 * r(406)) * u);
            let run = sp * e * (0.6 + 0.4 * e);
            let x = wx as f64 + 0.5 - cam.0 + self.dir.0 * run + 18.0 * u * (ph + 2.5 * e).sin();
            let y = wy as f64 + 0.5 - cam.1 + self.dir.1 * run - up * e + 0.5 * 55.0 * u * e * e + 10.0 * u * (1.7 * ph + 3.1 * e).cos();
            let al = (1.0 - e / life).powf(0.8);
            let o = (Self::fold(wy, self.h) * self.w + Self::fold(wx, self.w)) * 3;
            let br = 1.0 + 0.25 * r(409);
            let mut col = [(self.photo[o] * br).min(255.0), (self.photo[o + 1] * br).min(255.0), (self.photo[o + 2] * br).min(255.0)];
            if let Some(gc) = self.glow {
                let k = (1.0 - e / COOL).max(0.0);
                for c in 0..3 {
                    col[c] += (gc[c] - col[c]) * k;
                }
            }
            let sz = if e < 0.35 * life { 3.0 } else if e < 0.7 * life { 2.0 } else { 1.0 } * u.max(0.5);
            draw::rect(buf, fw, fh, (ox + x, oy + y, sz / 2.0, sz / 2.0, 0.0, al), col);
        }
    }
    fn note(&self) -> String {
        format!("{}・粒 {}{}", if self.glow.is_some() { "砂になって描いた絵へ" } else { "砂になって消える" }, self.grains.len(), if self.vel != (0.0, 0.0) { "・絵が流れる" } else { "" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crumbles_from_point() {
        let (w, h) = (60, 40);
        let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
        let under = vec![10.0; w * h * 3];
        let scr = Screen::new(w, h, None);
        for len in [10.0, 30.0] {
            let o = Opts { len, ..Opts::default() };
            let s = Sand::new(&photo, under.clone(), w, h, scr, (15.0, 20.0), Some([255.0, 160.0, 64.0]), (180.0, 0.0), &o);
            let (n, total) = o.frames();
            let frame = |f: usize| {
                let mut b = vec![0u8; scr.fw * scr.fh * 3];
                s.draw(&mut b, f as f64 / 30.0);
                b
            };
            // 始めは写真・終わりは下のもの
            assert!(frame(0) == scr.render(&photo));
            assert!(frame(n - 1) == scr.render(&under));
            // どの画素も T − 4 秒までに崩れる・点の近くが先
            assert!(s.tc.iter().all(|&t| (HOLD0..=total - HOLD1 + 1e-9).contains(&t)));
            assert!(s.tc[20 * w + 15] < s.tc[39 * w + 59]);
            // 流れる: 始めは写真・終わりは下のもの（裏返しの絵がつながる）。画面に出る所はどれも T − 3 秒までに崩れる
            let v = Sand::new(&photo, under.clone(), w, h, scr, (15.0, 20.0), None, (135.0, 7.0), &o);
            let mut b = vec![0u8; scr.fw * scr.fh * 3];
            v.draw(&mut b, 0.0);
            assert!(b == scr.render(&photo));
            v.draw(&mut b, (n - 1) as f64 / 30.0);
            assert!(b == scr.render(&under));
            assert_eq!((Sand::fold(w as i64, w), Sand::fold(-1, w), Sand::fold(2 * w as i64, w)), (w - 1, 0, 0));
        }
    }

    #[test]
    fn alpha_matches() {
        // 透明（GDR-ANIM-024）: 下のものを黒・白にした 2 つの差から求めた透明のコマを、下のものに重ねると付けないときと合う
        let (w, h) = (64, 40);
        let photo: Vec<f64> = (0..w * h * 3).map(|i| ((i * 37) % 251) as f64).collect();
        let under: Vec<f64> = (0..w * h * 3).map(|i| ((i * 11) % 200 + 30) as f64).collect();
        let scr = Screen::new(w, h, Some((16, 9)));
        let o = Opts { len: 10.0, ..Opts::default() };
        let glow = Some([255.0, 150.0, 60.0]);
        // 流れると下のものも一緒に流れるので、比べやすいよう流れなしで（流れの端数の混ぜも下のものについて 1 次）
        let mk = |u: Vec<f64>| Sand::new(&photo, u, w, h, scr, (30.0, 20.0), glow, (180.0, 0.0), &o);
        let (fx, fb, fw) = (mk(under.clone()), mk(vec![0.0; w * h * 3]).with_margin([0.0; 3]), mk(vec![255.0; w * h * 3]).with_margin([255.0; 3]));
        let len = scr.fw * scr.fh * 3;
        for f in [0usize, 90, 150, 299] {
            let (mut a, mut b, mut c) = (vec![0u8; len], vec![0u8; len], vec![0u8; len]);
            fx.draw(&mut a, f as f64 / 30.0);
            fb.draw(&mut b, f as f64 / 30.0);
            fw.draw(&mut c, f as f64 / 30.0);
            let m = super::super::matte(&b, &c);
            let mut worst = 0;
            let mut opaque = 0;
            for y in 0..h {
                for x in 0..w {
                    let i = (y + scr.oy) * scr.fw + x + scr.ox;
                    let p = &m[i * 4..i * 4 + 4];
                    opaque += (p[3] == 255) as usize;
                    for k in 0..3 {
                        let v = (p[k] as f64 * p[3] as f64 / 255.0 + under[(y * w + x) * 3 + k] * (1.0 - p[3] as f64 / 255.0)).round() as i32;
                        worst = worst.max((v - a[i * 3 + k] as i32).abs());
                    }
                }
            }
            assert!(worst <= 3, "frame {f}: {worst}");
            // 始めは全部不透明（写真）・終わりは全部透明
            if f == 0 {
                assert_eq!(opaque, w * h);
            }
            if f == 299 {
                assert!(m.chunks(4).all(|p| p[3] == 0));
            }
        }
    }
}
