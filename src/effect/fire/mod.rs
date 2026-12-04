//! 崩す族の野火（GDR-ANIM-031）: 一度きり。写真に 1 点から火が付き、燃えやすさのむら・風・飛び火で不規則に燃え広がる。
//! 前線の先は焦げ、前線は燃え、後ろは炭になり、炭が崩れて下のもの（描いた絵か地）が現れる。炎の舌・煙・火の粉を重ねる。
//! 画素ごとに火が届く時刻を 1 度だけ決める（速さの場の最短の時間）ので、どのコマも時刻 t の式で単独に描ける。
//! 値は表から読む `--effect-fire-*`（部品クイズの `--parts-hype-*` と同じ形。GDR-ANIM-028）。

use super::video::Feed;
use super::{draw, rnd, Fx};
use crate::movie::Screen;
use crate::opts::{Set, Spec, Ty};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f64::consts::{PI, TAU};

/// 火の粉が前線から出るまでの遅れの上限（秒）
const SPARK_LAG: f64 = 0.3;
/// 冷めた炎の寄せる先（熾火の色）と寄せる量の上限（GDR-ANIM-033）
const COOL_TO: [f64; 3] = [180.0, 40.0, 15.0];
const COOL_MAX: f64 = 0.8;
/// 火の粉の割合（画素の。量 1 で）
const SPARK_RATE: f64 = 0.0015;
/// 炎の高さ（1280 の画面の画素。倍率 1 で）
const FLAME_H: f64 = 70.0;
fn hsv(h: f64, s: f64, v: f64) -> [f64; 3] {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let f = h6 - h6.floor();
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let c = match h6 as usize {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    };
    c.map(|x| x * 255.0)
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn mix(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

/// 場所で決まる値のノイズ（0〜1）。波の長さ l（画素）の格子の乱数をなめらかに補う
fn value_noise(x: f64, y: f64, l: f64, seed: u64, k: u64) -> f64 {
    let (fx, fy) = (x / l, y / l);
    let (ix, iy) = (fx.floor(), fy.floor());
    let (tx, ty) = (smooth(fx - ix), smooth(fy - iy));
    let at = |dx: f64, dy: f64| {
        let (a, b) = ((ix + dx) as i64, (iy + dy) as i64);
        rnd(seed, ((a as u64) << 32) ^ (b as u64 & 0xffff_ffff), k)
    };
    let top = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * tx;
    let bot = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * tx;
    top + (bot - top) * ty
}

/// 炎の舌の根元（絵の座標・時刻・乱数）
struct Site {
    x: f64,
    y: f64,
    t: f64,
    r: f64,
}

pub struct Wildfire<'a> {
    front: &'a Front,
    photo: &'a [f64],
    /// 下に現れるもの（描いた絵か地。photo と同じ大きさ）
    under: Vec<f64>,
    scr: Screen,
    p: Params,
    /// 炎の 3 色（段の組。GDR-ANIM-033）
    pal: Pal,
    /// 画素ごとに色を変えるか（rainbow・cool・tint）
    varied: bool,
    /// 突風の位相（段で共通）
    gust_phase: f64,
    /// 風の向き（単位の向き。画面の座標）
    wd: (f64, f64),
    u: f64,
    seed: u64,
    /// 煙・火の粉（始まる時刻の順）
    puffs: Vec<Site>,
    sparks: Vec<Site>,
    /// 灰（始まる時刻の順。GDR-ANIM-034）
    ashes: Vec<Site>,
    /// 余白をこの色で埋める（透明で書くとき）
    margin: Option<[f64; 3]>,
    /// 前の段に重ねたとき、炎・煙・火の粉が火の時刻からこの長さ（秒）で現れる
    fade_in: Option<f64>,
}

impl<'a> Wildfire<'a> {
    /// photo・under は front と同じ w×h。flame は natural の炎の色（段の `--effect-color`）・wind は風の向き（度）・amount は火の粉の量
    pub fn new(front: &'a Front, photo: &'a [f64], under: Vec<f64>, scr: Screen, p: &Params, flame: [f64; 3], wind: f64, amount: f64, seed: u64) -> Wildfire<'a> {
        let (w, h) = (front.w, front.h);
        let u = w.max(h) as f64 / 1280.0;
        let th = wind.to_radians();
        let pal = p.colors(flame);
        let varied = pal.rainbow || p.cool > 0.0 || p.tint > 0.0;
        // 突風の位相: 段で共通（段 k の種は --seed + k）
        let gust_phase = TAU * rnd(seed.wrapping_sub(p.index as u64), 0, 671);
        // 間隔 step 画素ごとに 1 つ（升の中でずらす）。時刻は根元の画素の時刻
        let sites = |step: f64, k: u64| -> Vec<Site> {
            let step = (step * u).max(1.0);
            let (mx, my) = ((w as f64 / step).ceil() as usize, (h as f64 / step).ceil() as usize);
            let mut v = Vec::with_capacity(mx * my);
            for j in 0..my {
                for i in 0..mx {
                    let id = (j * mx + i) as u64;
                    let x = ((i as f64 + rnd(seed, id, k)) * step).min(w as f64 - 0.5);
                    let y = ((j as f64 + rnd(seed, id, k + 1)) * step).min(h as f64 - 0.5);
                    v.push(Site { x, y, t: front.time_at(x, y), r: rnd(seed, id, k + 2) });
                }
            }
            v
        };
        // 煙: 燃え終わる少し前から上がる（量は 1 升に floor(smoke) か + 1 つ）
        let mut puffs = Vec::new();
        if p.smoke > 0.0 {
            for (n, s) in sites(24.0, 611).into_iter().enumerate() {
                let m = p.smoke.floor() as usize + (rnd(seed, n as u64, 614) < p.smoke.fract()) as usize;
                for q in 0..m {
                    let r = rnd(seed, (n * 4 + q) as u64, 615);
                    puffs.push(Site { x: s.x, y: s.y, t: s.t + p.burn * (0.6 + 0.4 * r), r: rnd(seed, (n * 4 + q) as u64, 616) });
                }
            }
        }
        // 火の粉: 画素の 0.15% × 量。前線から 0〜0.3 秒で離れる
        let keep = (SPARK_RATE * p.sparks * amount).min(1.0);
        let mut sparks: Vec<Site> = if keep > 0.0 {
            (0..w * h)
                .filter(|&i| rnd(seed, i as u64, 621) < keep)
                .map(|i| Site { x: (i % w) as f64 + 0.5, y: (i / w) as f64 + 0.5, t: front.tc[i] + SPARK_LAG * rnd(seed, i as u64, 622), r: rnd(seed, i as u64, 623) })
                .collect()
        } else {
            Vec::new()
        };
        // 灰: 煙と同じ作りで升 30 画素。炭になって char の半分が過ぎた時刻に離れる
        let mut ashes = Vec::new();
        if p.ash > 0.0 {
            for (n, s) in sites(30.0, 631).into_iter().enumerate() {
                let m = p.ash.floor() as usize + (rnd(seed, n as u64, 634) < p.ash.fract()) as usize;
                for q in 0..m {
                    ashes.push(Site { x: s.x, y: s.y, t: s.t + p.burn + 0.5 * p.char_, r: rnd(seed, (n * 4 + q) as u64, 636) });
                }
            }
        }
        for v in [&mut puffs, &mut sparks, &mut ashes] {
            v.sort_by(|a, b| a.t.total_cmp(&b.t));
        }
        Wildfire { front, photo, under, scr, p: p.clone(), pal, varied, gust_phase, wd: (th.cos(), -th.sin()), u, seed, puffs, sparks, ashes, margin: None, fade_in: None }
    }

    /// 余白を色 c で埋める（透明で書くとき。GDR-ANIM-024）
    pub fn with_margin(mut self, c: [f64; 3]) -> Self {
        self.margin = Some(c);
        self
    }

    /// 炎・煙・火の粉の濃さの倍率（前の段に重ねたとき、火から fade_in 秒で 0 → 1）
    fn presence(&self, t: f64) -> f64 {
        match self.fade_in {
            Some(d) if d > 0.0 => smooth((t - self.p.hold) / d),
            _ => 1.0,
        }
    }

    /// 画素 i（絵の座標 x, y）の炎の 3 色（芯・炎・終わり）: 段の組 → rainbow → cool → tint（GDR-ANIM-033）
    /// tu は tint が読む下の層の絵（GDR-ANIM-036。重ねる前の層のその時刻のコマ）
    fn pal_at(&self, tu: &[f64], i: usize, x: f64, y: f64, t: f64) -> [[f64; 3]; 3] {
        let pl = &self.pal;
        if !self.varied {
            return [pl.core, pl.flame, pl.deep];
        }
        let p = &self.p;
        let mut c = [pl.core, pl.flame, pl.deep];
        if pl.rainbow {
            let (w, h) = (self.front.w as f64, self.front.h as f64);
            let f = hsv(0.6 * x / w + 0.4 * y / h + 0.12 * t, 0.85, 1.0);
            c[1] = f;
            c[2] = f.map(|v| v * 0.45);
        }
        if p.cool > 0.0 {
            let sp = p.spread_set.unwrap_or(1.0).max(1e-6);
            let k = p.cool * COOL_MAX * ((self.front.tc[i] - p.hold) / sp).clamp(0.0, 1.0);
            c = c.map(|v| mix(v, COOL_TO, k));
        }
        if p.tint > 0.0 {
            let o = i * 3;
            let u = [tu[o], tu[o + 1], tu[o + 2]];
            let l = u.iter().cloned().fold(0.0, f64::max);
            if l >= 1.0 {
                let amt = p.tint * (l / 128.0).min(1.0);
                c = c.map(|v| {
                    let m = v.iter().cloned().fold(0.0, f64::max);
                    mix(v, u.map(|q| q * m / l), amt)
                });
            }
        }
        c
    }

    /// ちらつき: 熱に掛ける 1 ± flicker（場所はゆっくり・時刻は速く変わる）
    fn flicker(&self, x: f64, y: f64, t: f64) -> f64 {
        if self.p.flicker <= 0.0 {
            return 1.0;
        }
        let n = value_noise(x + 1300.0 * t * self.u, y + 900.0 * t * self.u, 220.0 * self.u, self.seed, 681);
        1.0 + self.p.flicker * (2.0 * n - 1.0)
    }

    /// 画素 i（絵の座標 x, y）の時刻 t の色。under は下に現れるもの（photo と同じ大きさ）
    #[cfg(test)]
    fn at(&self, under: &[f64], i: usize, x: usize, y: usize, t: f64) -> [f64; 3] {
        self.at_with(self.photo, under, &self.under, i, x, y, t)
    }

    /// photo は燃やす側の絵・under は現れるもの・tu は tint が読む絵（動画の層ではその時刻のコマ。GDR-ANIM-036）
    fn at_with(&self, photo: &[f64], under: &[f64], tu: &[f64], i: usize, x: usize, y: usize, t: f64) -> [f64; 3] {
        let p = &self.p;
        let a = t - self.front.tc[i];
        let o = i * 3;
        let photo = [photo[o], photo[o + 1], photo[o + 2]];
        if a <= 0.0 {
            // 焦げ: 火が付いてから heat 秒かけて前線の先へ広がる
            let hw = p.heat.min(t - p.hold);
            if hw > 0.0 && -a < hw {
                let s = 1.0 - -a / hw;
                let r = p.scorch / 0.4;
                return mix(photo.map(|c| c * (1.0 - 0.3 * r * s)), p.scorch_color, p.scorch * s * s);
            }
            return photo;
        }
        let under = [under[o], under[o + 1], under[o + 2]];
        if a < p.burn {
            // 燃える: 芯 → 炎 → 終わりの色。ちらつく
            // 揺らめき: 上へ流れる 2 段のノイズ（0〜1）。熱い所は芯の色へ、冷めた所は終わりの色へ
            let (xs, ys) = (x as f64, y as f64);
            let rs = p.rise / 240.0;
            let n = 0.6 * value_noise(xs, ys + 90.0 * rs * t * self.u, 26.0 * self.u, self.seed, 651) + 0.4 * value_noise(xs, ys + 160.0 * rs * t * self.u, 9.0 * self.u, self.seed, 652);
            let f = a / p.burn;
            let heat = (1.0 - f).powf(1.5) * (0.2 + 1.3 * n) * self.flicker(xs, ys, t);
            let [core, flame, deep] = self.pal_at(tu, i, xs, ys, t);
            let c = if heat > 0.6 { mix(flame, core, ((heat - 0.6) / 0.5).min(1.0)) } else { mix(deep, flame, heat / 0.6) };
            // 燃え始めは、焦げきった色から 0.08 秒で移る
            let dark = 1.0 - 0.3 * (p.scorch / 0.4);
            let burnt = mix(photo.map(|v| v * dark), p.scorch_color, p.scorch);
            return mix(burnt, c, (a / 0.08).min(1.0));
        }
        // 2〜3 画素の塊（熾火・崩れのまだら）
        let blk = (((y as f64 / (2.5 * self.u.max(0.4))) as u64) << 20) ^ ((x as f64 / (2.5 * self.u.max(0.4))) as u64);
        let b = a - p.burn;
        let ch = p.char_color;
        let charred = if b < p.char_ {
            let r = rnd(self.seed, blk, 641);
            if r < 0.06 {
                let k = (1.0 - b / p.char_).powf(2.5) * (0.7 + 0.3 * (11.0 * t + 40.0 * r).sin());
                mix(ch, self.pal_at(tu, i, x as f64, y as f64, t)[1], k * 0.9)
            } else {
                ch
            }
        } else {
            ch
        };
        if b < p.char_ {
            return charred;
        }
        // 炭が崩れる: 塊ごとに時刻をずらして、まだらに下のものへ
        let c = b - p.char_;
        if c >= p.fade {
            return under;
        }
        let k = smooth((c / p.fade) * 1.6 - 0.6 * rnd(self.seed, blk, 642));
        mix(ch, under, k)
    }

    /// 時刻 t の絵（炎の舌まで。煙・火の粉は除く）。under を渡すと、持っている下の絵の代わりにそれが現れる（次の段を重ねたとき）
    fn picture(&self, t: f64, under: Option<&[f64]>) -> Vec<f64> {
        self.picture_with(t, None, under, None)
    }

    /// photo・tu を渡すと、持っている燃やす側の絵・tint が読む絵の代わりにそれを使う（動画の層。GDR-ANIM-036）
    fn picture_with(&self, t: f64, photo: Option<&[f64]>, under: Option<&[f64]>, tu: Option<&[f64]>) -> Vec<f64> {
        let (w, h) = (self.front.w, self.front.h);
        let tu = tu.unwrap_or(&self.under);
        let under = under.unwrap_or(tu);
        let photo = photo.unwrap_or(self.photo);
        let p = &self.p;
        let mut out = Vec::with_capacity(w * h * 3);
        // ① 熱を集める（升 8 画素の中の最大。GDR-ANIM-034）
        let around = p.glow > 0.0 || p.bloom > 0.0 || p.haze > 0.0;
        let gs = ((8.0 * self.u).round() as usize).max(1);
        let (gw, gh) = (w.div_ceil(gs), h.div_ceil(gs));
        let mut grid = if around { vec![0.0; gw * gh] } else { Vec::new() };
        let mut hot = false;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                out.extend(self.at_with(photo, under, tu, i, x, y, t));
                if around {
                    let a = t - self.front.tc[i];
                    if a > 0.0 && a < p.burn {
                        let hv = (1.0 - a / p.burn).powf(0.7) * self.flicker(x as f64, y as f64, t);
                        let g = &mut grid[(y / gs) * gw + x / gs];
                        *g = f64::max(*g, hv);
                        hot = true;
                    }
                }
            }
        }
        let heat = hot.then(|| Heat::new(grid, gw, gh, gs, (p.reach * self.u / gs as f64).round().max(1.0) as usize));
        if let Some(hf) = &heat {
            // ② 照り返し（燃えていない・焦げ・燃え始めの 0.08 秒）③ にじみ（燃えている画素のほか）
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    let hv = hf.at(x as f64, y as f64);
                    if hv <= 0.0 {
                        continue;
                    }
                    let a = t - self.front.tc[i];
                    let fl = self.pal_at(tu, i, x as f64, y as f64, t)[1];
                    let o = i * 3;
                    if p.glow > 0.0 && a < 0.08 {
                        let k = p.glow * 0.6 * hv * if a <= 0.0 { 1.0 } else { 1.0 - a / 0.08 };
                        for q in 0..3 {
                            out[o + q] = (out[o + q] + out[o + q] * fl[q] / 255.0 * k).min(255.0);
                        }
                    }
                    if p.bloom > 0.0 && (a <= 0.0 || a >= p.burn) {
                        let k = (p.bloom * 0.35 * hv).min(1.0);
                        for q in 0..3 {
                            out[o + q] += (fl[q] - out[o + q]) * k;
                        }
                    }
                }
            }
        }
        // ④ 炎の舌
        if p.flame > 0.0 {
            self.tongues(&mut out, t, tu);
        }
        // ⑤ 陽炎: 下の熱を上で拾い、行ごとに横へずらす
        if let Some(hf) = heat.as_ref().filter(|_| p.haze > 0.0) {
            let (u, off) = (self.u, 0.5 * p.reach * self.u);
            let mut row = vec![0.0; w * 3];
            for y in 0..h {
                row.copy_from_slice(&out[y * w * 3..(y + 1) * w * 3]);
                let ph = TAU * (y as f64 + p.haze_speed * u * t) / (p.haze_len * u);
                for x in 0..w {
                    let hv = hf.at(x as f64, y as f64 + off);
                    if hv <= 0.002 {
                        continue;
                    }
                    let n = value_noise(x as f64, y as f64, 64.0 * u, self.seed, 691);
                    let dx = p.haze * 3.0 * u * hv * (ph + TAU * n).sin();
                    let sx = (x as f64 + dx).clamp(0.0, (w - 1) as f64);
                    let (x0, f) = (sx.floor() as usize, sx - sx.floor());
                    let x1 = (x0 + 1).min(w - 1);
                    for q in 0..3 {
                        out[(y * w + x) * 3 + q] = row[x0 * 3 + q] + (row[x1 * 3 + q] - row[x0 * 3 + q]) * f;
                    }
                }
            }
        }
        out
    }

    /// 炎の舌: 燃えている画素から上（風の横の成分で傾ける）へ炎を伸ばす。高さは上へ流れる縦長のノイズで場所ごとにばらつき、
    /// 隙間のある舌になる。傾けた線ごとに下から上へたどり、最後に通った燃えている画素からの距離 d と、その画素の熱で決める。
    /// 半透明で重ねる（下のものについて 1 次。透明で書いても合う）
    fn tongues(&self, pic: &mut [f64], t: f64, tu: &[f64]) {
        let (w, h, u, p) = (self.front.w as i64, self.front.h as i64, self.u, &self.p);
        let m = self.presence(t);
        if m <= 0.0 {
            return;
        }
        let lean = 0.6 * self.wd.0 + p.gust_at(t, self.gust_phase).0;
        let hmax = p.flame * FLAME_H * u * 1.35;
        let shift = (lean * h as f64).round() as i64;
        let (x0, x1) = (shift.min(0) - 1, w + shift.max(0) + 1);
        for xl in x0..x1 {
            // 線の上の点: 下の端 y = h − 1 で x = xl、上へ 1 画素ごとに lean だけ横へ
            let (mut d, mut heat) = (f64::INFINITY, 0.0);
            for y in (0..h).rev() {
                let x = xl + (lean * (h - 1 - y) as f64).round() as i64;
                if x < 0 || x >= w {
                    // 絵の外を通る間も距離は延びる
                    d += 1.0;
                    continue;
                }
                let i = (y * w + x) as usize;
                let a = t - self.front.tc[i];
                if a > 0.0 && a < p.burn {
                    let f = a / p.burn;
                    let hv = (1.0 - f).powf(0.7) * (a / 0.08).min(1.0);
                    if hv >= heat * (1.0 - d / hmax).max(0.0) {
                        heat = hv;
                        d = 0.0;
                    }
                } else {
                    d += 1.0;
                }
                // 燃えている画素そのものは帯の揺らめき（at）を見せる
                if d == 0.0 || d >= hmax || heat <= 0.0 {
                    continue;
                }
                // 舌の高さ: 横に細かく・縦に長く・上へ流れるノイズ
                let (xs, ys) = (x as f64, y as f64);
                let n = value_noise(xs * (p.tongue_l / p.tongue_w), ys + p.rise * u * t, p.tongue_l * u, self.seed, 661);
                let fl = self.flicker(xs, ys, t);
                let hl = p.flame * FLAME_H * u * (0.2 + 1.15 * n.powf(1.5)) * heat * fl;
                if d >= hl {
                    continue;
                }
                let k = d / hl;
                let al = (1.0 - k).powf(0.6) * (1.0 - 0.5 * d / hmax) * heat.min(1.0) * 0.95 * m * fl.min(1.0);
                let [core, flame, deep] = self.pal_at(tu, i, xs, ys, t);
                let c = if k < 0.2 { mix(core, flame, k / 0.2) } else { mix(flame, deep, (k - 0.2) / 0.8) };
                let o = i * 3;
                for q in 0..3 {
                    pic[o + q] += (c[q] - pic[o + q]) * al;
                }
            }
        }
    }
}

/// 火が付く瞬間の揺れ（GDR-ANIM-034）: 時刻 t に一番近い前の火 ti から 0.5 秒、減衰する揺れで絵をずらす（端は端の画素を延ばす）
fn shake(pic: &mut [f64], w: usize, h: usize, amp: f64, fires: &[f64], t: f64) {
    let Some(e) = fires.iter().map(|&ti| t - ti).filter(|&e| (0.0..0.5).contains(&e)).reduce(f64::min) else { return };
    let a = amp * (1.0 - e / 0.5).powi(2);
    let (dx, dy) = ((a * (TAU * 18.0 * e).sin()).round() as i64, (0.6 * a * (TAU * 13.0 * e).cos()).round() as i64);
    if dx == 0 && dy == 0 {
        return;
    }
    let src = pic.to_vec();
    for y in 0..h as i64 {
        let sy = (y - dy).clamp(0, h as i64 - 1) as usize;
        for x in 0..w as i64 {
            let sx = (x - dx).clamp(0, w as i64 - 1) as usize;
            let (o, so) = ((y as usize * w + x as usize) * 3, (sy * w + sx) * 3);
            pic[o..o + 3].copy_from_slice(&src[so..so + 3]);
        }
    }
}

impl Wildfire<'_> {
    /// 煙・火の粉を buf（画面）に重ねる
    fn draw_fx(&self, buf: &mut [u8], t: f64, tu: &[f64]) {
        let m = self.presence(t);
        if m <= 0.0 {
            return;
        }
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let (ox, oy) = (self.scr.ox as f64, self.scr.oy as f64);
        let (u, p) = (self.u, &self.p);
        // 炎の舌（半透明の重ね + 根元の弱い光の加算）: 根元から先へ細くなる。風の横の成分で傾く
        // 煙（半透明。炎の後に重ねる。透明で書いたときに暗い側にだけずれる順）: 上がり、風に流され、広がりながら消える
        // 火が付く瞬間の光（本火と飛び火。芯の色の円が広がって消える。GDR-ANIM-034）
        if p.ignite > 0.0 {
            for &(x, y, ti, main) in &self.front.ignitions {
                let e = t - ti;
                if !(0.0..p.ignite_len).contains(&e) {
                    continue;
                }
                let k = e / p.ignite_len;
                let sc = if main { 1.0 } else { 0.4 };
                let r = p.ignite_radius * u * (0.25 + 0.75 * k) * p.ignite * sc;
                let al = (0.7 * p.ignite).min(1.0) * (1.0 - k).powf(1.5) * sc * m;
                let c = self.pal_at(tu, ((y as usize).min(self.front.h - 1)) * self.front.w + (x as usize).min(self.front.w - 1), x, y, ti)[0];
                draw::disc(buf, fw, fh, ox + x, oy + y, r, 1.0, c, al, false);
            }
        }
        let sl = p.smoke_life;
        // 突風の横の流れ（傾き 1 あたり煙 75・火の粉 83 画素毎秒。積分の差で、生まれてからの分）
        let gbig = |t0: f64| p.gust_at(t0, self.gust_phase).1;
        let gnow = gbig(t);
        let lo = self.puffs.partition_point(|s| s.t < t - sl);
        let hi = self.puffs.partition_point(|s| s.t <= t);
        for s in &self.puffs[lo..hi] {
            let e = t - s.t;
            let k = e / sl;
            let gx = if p.gust > 0.0 { 75.0 * (gnow - gbig(s.t)) } else { 0.0 };
            let x = s.x + (self.wd.0 * 45.0 * e + 14.0 * (2.0 * e + 7.0 * s.r).sin() + gx) * u;
            let y = s.y - (55.0 + 25.0 * s.r) * e * u + self.wd.1 * 20.0 * e * u;
            let r = (12.0 + 34.0 * k) * (0.7 + 0.6 * s.r) * u;
            let al = 0.22 * smooth(e / 0.4) * (1.0 - k).powf(1.3) * m;
            draw::disc(buf, fw, fh, ox + x, oy + y, r, 1.0, p.smoke_color, al, false);
        }
        // 灰（通常の重ね）: 炭から離れ、ゆっくり上がって揺れ・回りながら消える
        let al_ = p.ash_life;
        let lo = self.ashes.partition_point(|s| s.t < t - al_);
        let hi = self.ashes.partition_point(|s| s.t <= t);
        for s in &self.ashes[lo..hi] {
            let e = t - s.t;
            let k = e / al_;
            let ph = TAU * s.r;
            let gx = if p.gust > 0.0 { 75.0 * (gnow - gbig(s.t)) } else { 0.0 };
            let x = s.x + (self.wd.0 * 35.0 * e + 10.0 * (ph + 2.2 * e).sin() + gx) * u;
            let y = s.y - p.ash_rise * (0.75 + 0.5 * s.r) * e * u + self.wd.1 * 15.0 * e * u;
            let sz = 0.5 * p.ash_size * (0.7 + 0.6 * s.r) * u.max(0.5);
            let al = 0.85 * smooth(e / 0.3) * (1.0 - k).powf(1.2) * m;
            draw::rect(buf, fw, fh, (ox + x, oy + y, sz, 0.6 * sz, 90.0 * (ph + 1.7 * e), al), p.ash_color);
        }
        // 火の粉（加算）: 上がって揺れながら冷める
        let lo = self.sparks.partition_point(|s| s.t < t - p.spark_life);
        let hi = self.sparks.partition_point(|s| s.t <= t);
        for s in &self.sparks[lo..hi] {
            let e = t - s.t;
            let life = 0.5 * p.spark_life + 0.5 * p.spark_life * s.r;
            if e >= life {
                continue;
            }
            let k = e / life;
            let ph = TAU * s.r;
            let gx = if p.gust > 0.0 { 83.0 * (gnow - gbig(s.t)) } else { 0.0 };
            let x = s.x + (self.wd.0 * 50.0 * e + 16.0 * (ph + 3.0 * e).sin() + gx) * u;
            let y = s.y - (80.0 + 120.0 * s.r) * e * u * (1.0 - 0.3 * k) + self.wd.1 * 30.0 * e * u;
            let [core, flame, deep] = if self.varied { self.pal_at(tu, ((s.y as usize).min(self.front.h - 1)) * self.front.w + (s.x as usize).min(self.front.w - 1), s.x, s.y, s.t) } else { [self.pal.core, self.pal.flame, self.pal.deep] };
            let col = if k < 0.4 { mix(core, flame, k / 0.4) } else { mix(flame, deep, (k - 0.4) / 0.6) };
            let al = (1.0 - k).powf(0.7) * (0.75 + 0.25 * (17.0 * e + 30.0 * s.r).sin()) * m;
            let sz = (if k < 0.5 { 1.6 } else { 1.1 }) * u.max(0.5);
            draw::rect(buf, fw, fh, (ox + x, oy + y, sz, sz, 45.0 * (ph / PI), al), col);
            // 光る点に見えるよう同じ色を少し足す
            draw::disc(buf, fw, fh, ox + x, oy + y, 2.2 * sz, 1.0, col, 0.25 * al, true);
        }
    }
}

impl Fx for Wildfire<'_> {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let mut pic = self.picture(t, None);
        if self.p.ignite_shake > 0.0 {
            shake(&mut pic, self.front.w, self.front.h, self.p.ignite_shake * self.u, &[self.p.hold], t);
        }
        match self.margin {
            None => buf.copy_from_slice(&self.scr.render(&pic)),
            Some(m) => super::render_margin(&self.scr, &pic, m, buf),
        }
        self.draw_fx(buf, t, &self.under);
    }
    fn note(&self) -> String {
        format!(
            "{}・炎 {}・飛び火 {}・煙 {}・火の粉 {}・灰 {}",
            match (self.margin.is_some(), self.p.paper) {
                (true, true) => "紙が燃える（透明）",
                (true, false) => "野火で燃える",
                (false, true) => "紙が燃える",
                _ => "野火",
            },
            self.p.palette(),
            self.front.spots,
            self.puffs.len(),
            self.sparks.len(),
            self.ashes.len()
        )
    }
}

/// 段ごとに燃え継ぐ（GDR-ANIM-032）: 段 k を、その段の終わり（燃え尽きて煙も消える）まで描き、次の段へ。
/// 次の段の火が前の段の終わりより早いとき（`--effect-fire-overlap`）は、前の段の下に現れるものを、次の段のその時刻の絵にする
/// （前の段が燃え尽きた所から、燃え始めた次の段が見える）。重ねた段の炎・煙・火の粉は fadein 秒で現れる
pub struct Stages<'a> {
    stages: Vec<Wildfire<'a>>,
    /// 段ごとの終わりの時刻（秒）
    ends: Vec<f64>,
    /// 動画の層（層 k は段 k の燃やす側・層 k + 1 はその下。GDR-ANIM-036）
    feed: Option<&'a Feed>,
}

impl<'a> Stages<'a> {
    pub fn new(mut stages: Vec<Wildfire<'a>>, ends: Vec<f64>, fadein: f64) -> Stages<'a> {
        for k in 1..stages.len() {
            if stages[k].p.hold < ends[k - 1] {
                stages[k].fade_in = Some(fadein);
            }
        }
        Stages { stages, ends, feed: None }
    }

    /// 動画の層を使う（動画の層はコマごとの絵になる。GDR-ANIM-036）
    pub fn with_feed(mut self, feed: &'a Feed) -> Self {
        self.feed = Some(feed);
        self
    }

    /// 層 k の時刻 t のコマ（動画の層のとき）
    fn layer(&self, k: usize, t: f64) -> Option<Vec<f64>> {
        self.feed.and_then(|f| f.video_at(k, t))
    }

    /// 段 k から奥の段を重ねた時刻 t の絵（次の段に火が付いていれば、それを下に現れるものにする）
    fn picture(&self, k: usize, t: f64) -> Vec<f64> {
        let next = (k + 1 < self.stages.len() && t >= self.stages[k + 1].p.hold).then(|| self.picture(k + 1, t));
        let (photo, tu) = (self.layer(k, t), self.layer(k + 1, t));
        self.stages[k].picture_with(t, photo.as_deref(), next.as_deref(), tu.as_deref())
    }
}

impl Fx for Stages<'_> {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let k = self.ends.iter().position(|&e| t < e).unwrap_or(self.stages.len() - 1);
        let top = &self.stages[k];
        let video = self.feed.is_some_and(|f| f.has_video());
        if !video && (k + 1 == self.stages.len() || t < self.stages[k + 1].p.hold) && top.p.ignite_shake <= 0.0 {
            top.draw(buf, t);
            return;
        }
        let mut pic = self.picture(k, t);
        if top.p.ignite_shake > 0.0 {
            let fires: Vec<f64> = self.stages.iter().map(|s| s.p.hold).collect();
            shake(&mut pic, top.front.w, top.front.h, top.p.ignite_shake * top.u, &fires, t);
        }
        match top.margin {
            None => buf.copy_from_slice(&top.scr.render(&pic)),
            Some(m) => super::render_margin(&top.scr, &pic, m, buf),
        }
        // 煙・火の粉は奥の段から
        for (j, s) in self.stages.iter().enumerate().skip(k).rev().filter(|(_, s)| t >= s.p.hold) {
            let tu = self.layer(j + 1, t);
            s.draw_fx(buf, t, tu.as_deref().unwrap_or(&s.under));
        }
    }
    fn prepare(&self, ts: &[f64]) -> std::io::Result<()> {
        match self.feed {
            Some(f) => f.prepare(ts).map_err(std::io::Error::other),
            None => Ok(()),
        }
    }
    fn note(&self) -> String {
        self.stages.iter().enumerate().map(|(k, s)| format!("段 {}: {}", k + 1, s.note())).collect::<Vec<_>>().join(" ／ ")
    }
}

mod params;
mod front;
pub use params::*;
pub use front::*;

#[cfg(test)]
mod tests;
