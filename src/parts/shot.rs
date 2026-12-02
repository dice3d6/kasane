//! 撃ち込む型（`--parts-ui shot`。GDR-FIT-016 の追記）: 箱も列も使わず、照準が次の部品の場所へ動き、
//! 合ったところで画面の下から部品を弾のように撃ち込む。はまった所に命中の印（× 形）が一瞬出る。
//! 始めは 1 発ずつ狙い、だんだん連射になる（間は一定の比で縮む。ストリーム UI と同じ決め方）。

use super::*;
use crate::opts::{Set, Spec, Ty};

pub const PREFIX: &str = "--parts-shot-";
pub const SPECS: &[Spec] = &[
    Spec { name: "lead", ty: Ty::Num(0.0, 10.0, 1.2), help: "照準が画面の真ん中から最初の場所へ動き、最初の 1 発を撃つまで（秒）" },
    Spec { name: "start", ty: Ty::Num(0.02, 3.0, 0.6), help: "始めの 1 発の間（秒）" },
    Spec { name: "ramp", ty: Ty::Num(1.0, 100000.0, 300.0), help: "連射になりきるまでの発の数（間は始めから一定の比で縮む）" },
    Spec { name: "build", ty: Ty::Num(2.0, 600.0, 40.0), help: "全部を撃ちきる長さ（秒）" },
    Spec { name: "aim", ty: Ty::Num(0.1, 1.0, 0.7), help: "1 発の間のうち、照準が次の場所へ動く割合（残りは止まって狙う）" },
    Spec { name: "fly", ty: Ty::Num(0.02, 2.0, 0.14), help: "弾が画面の下から場所に着くまで（秒）" },
    Spec { name: "crosshair", ty: Ty::Num(8.0, 200.0, 46.0), help: "照準の大きさ（外の輪の半径。画素）" },
    Spec { name: "crosshair-color", ty: Ty::Color("ffffff"), help: "照準の色" },
    Spec { name: "recoil", ty: Ty::Num(0.0, 100.0, 14.0), help: "撃った後に照準が跳ね上がる量（画素。0 でなし）" },
    Spec { name: "tracer", ty: Ty::Color("ffd54a"), help: "弾の筋の色" },
    Spec { name: "flash", ty: Ty::Num(0.0, 1.0, 0.8), help: "撃つ瞬間に画面の下が光る濃さ（0 でなし）" },
    Spec { name: "hit", ty: Ty::Num(0.0, 2.0, 0.2), help: "命中の印を出す長さ（秒。0 でなし）" },
    Spec { name: "hit-size", ty: Ty::Num(4.0, 100.0, 20.0), help: "命中の印の大きさ（画素）" },
    Spec { name: "hit-color", ty: Ty::Color("ffffff"), help: "命中の印の色" },
    Spec { name: "hold", ty: Ty::Num(0.0, 10.0, 1.0), help: "最後の 1 発がはまってから写真へ移り始めるまで（秒）" },
    Spec { name: "fade", ty: Ty::Num(0.0, 10.0, 2.4), help: "描いた絵から写真へ移る長さ（秒。0 で移らない）" },
    Spec { name: "end", ty: Ty::Num(0.0, 30.0, 4.0), help: "完成形で止める長さ（秒。完成形の文字があれば読み終えるまで延ばす）" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 時刻の計画（秒）
pub struct Plan {
    /// 撃つ時刻
    pub fire: Vec<f64>,
    pub fly: f64,
    /// 最後がはまる・写真へ移り始める・完成形の始まり・動画の長さ
    pub done: f64,
    pub photo0: f64,
    pub fin: f64,
    pub len: f64,
}

/// 計画を立てる
pub fn plan(n: usize, s: &Set, fin_need: f64) -> Plan {
    let (d0, ramp, build) = (s.num("start"), s.num("ramp"), s.num("build"));
    let d1 = super::stream::solve_end(n, d0, ramp, build);
    let mut fire = Vec::with_capacity(n);
    let mut t = s.num("lead");
    for i in 0..n {
        fire.push(t);
        t += super::stream::interval(i, d0, d1, ramp);
    }
    let fly = s.num("fly");
    let last = fire.last().copied().unwrap_or(0.0);
    let done = last + fly + s.num("hit");
    let photo0 = done + s.num("hold");
    let fin = photo0 + s.num("fade");
    let len = fin + s.num("end").max(fin_need);
    Plan { fire, fly, done, photo0, fin, len: (len * FPS).ceil() / FPS }
}

/// 太さ wd の線分（凸の四角形）
fn seg(a: (f64, f64), b: (f64, f64), wd: f64) -> [(f64, f64); 4] {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy).max(1e-9);
    let (nx, ny) = (-dy / l * wd / 2.0, dx / l * wd / 2.0);
    [(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)]
}

/// 輪（外 r1・内 r0。外は左回り・内は右回りの輪郭で、非零の巻き数で穴が空く）
fn ring(x: f64, y: f64, r0: f64, r1: f64) -> Outline {
    let k = 48;
    let c = |r: f64, rev: bool| -> Vec<(f64, f64)> {
        (0..k)
            .map(|i| {
                let i = if rev { k - i } else { i };
                let a = i as f64 / k as f64 * 2.0 * PI;
                (x + r * a.cos(), y + r * a.sin())
            })
            .collect()
    };
    Outline { convex: false, cs: vec![c(r1, false), c(r0, true)] }
}

/// 照準（輪・4 本の線・真ん中の点。影付き）
fn crosshair(buf: &mut [f64], dim: (usize, usize), x: f64, y: f64, r: f64, col: [f64; 3], a: f64) {
    let wd = (r * 0.09).max(2.0);
    for (dx, c, aa) in [(wd * 0.6, [0.0; 3], 0.55 * a), (0.0, col, a)] {
        let (x, y) = (x + dx, y + dx);
        fill_shape(buf, dim, &ring(x, y, r - wd / 2.0, r + wd / 2.0), c, aa, None, 1.0);
        for (ux, uy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            fill(buf, dim, &seg((x + ux * r * 0.45, y + uy * r * 0.45), (x + ux * r * 1.45, y + uy * r * 1.45), wd), c, aa, None, 1.0);
        }
        let d = wd * 0.9;
        fill(buf, dim, &[(x - d, y - d), (x + d, y - d), (x + d, y + d), (x - d, y + d)], c, aa, None, 1.0);
    }
}

/// 命中の印（× 形の 4 本。u: 出てからの割合 0〜1）
fn hitmarker(buf: &mut [f64], dim: (usize, usize), x: f64, y: f64, sz: f64, col: [f64; 3], u: f64) {
    let a = (1.0 - u).powf(1.5);
    let k = 1.0 + 0.35 * u;
    let wd = (sz * 0.16).max(2.0);
    for (dx, c, aa) in [(wd * 0.5, [0.0; 3], 0.6 * a), (0.0, col, a)] {
        for (ux, uy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            let (ux, uy) = (ux * std::f64::consts::FRAC_1_SQRT_2, uy * std::f64::consts::FRAC_1_SQRT_2);
            let (r0, r1) = (sz * 0.35 * k, sz * k);
            fill(buf, dim, &seg((x + dx + ux * r0, y + dx + uy * r0), (x + dx + ux * r1, y + dx + uy * r1), wd), c, aa, None, 1.0);
        }
    }
}

/// 撃ち込む動画のコマを書く。区切りの時刻の表を返す
pub fn write<S: Sink>(inp: &Input, s: &Set, open: impl Open<S>) -> Result<(S::Out, Vec<Scene>), String> {
    let dg = inp.digit.as_deref();
    let n = inp.shapes.len();
    let (sw, sh) = if inp.landscape { (H, W) } else { (W, H) };
    let dim = (sw, sh);
    let (w, h) = (inp.w as f64, inp.h as f64);
    // 絵の場所: 画面に収まる大きさで真ん中
    let sc = (sw as f64 / w).min(sh as f64 / h);
    let (pwi, phi) = ((w * sc).round() as usize, (h * sc).round() as usize);
    let (pw, ph) = (pwi as f64, phi as f64);
    let (ox, oy) = (((sw - pwi) / 2) as f64, ((sh - phi) / 2) as f64);
    let clip = (ox, oy, ox + pw, oy + ph);
    // 図形ごとの形（真ん中が原点・大きさ 1）・評価の座標での大きさ・向き
    let unit: Vec<(Outline, f64, f64)> = inp
        .shapes
        .iter()
        .map(|sh_| match (&sh_.e, dg) {
            (Geom::Digit { e, d }, Some(dg)) => (Outline { convex: false, cs: dg.glyphs.g[*d as usize].contours.clone() }, e.ry, e.a.sin().atan2(e.a.cos())),
            (g, _) => {
                let pts = polygon(g);
                let k = pts.len() as f64;
                let c = (pts.iter().map(|q| q.0).sum::<f64>() / k, pts.iter().map(|q| q.1).sum::<f64>() / k);
                let r = pts.iter().map(|q| (q.0 - c.0).hypot(q.1 - c.1)).fold(0.0, f64::max).max(1e-6);
                (Outline { convex: true, cs: vec![pts.iter().map(|q| ((q.0 - c.0) / r, (q.1 - c.1) / r)).collect()] }, r, 0.0)
            }
        })
        .collect();
    let place = |i: usize, x: f64, y: f64, a: f64, k: f64| -> Outline {
        let (si, co) = a.sin_cos();
        let o = &unit[i].0;
        Outline { convex: o.convex, cs: o.cs.iter().map(|c| c.iter().map(|q| (x + k * (q.0 * co - q.1 * si), y + k * (q.0 * si + q.1 * co))).collect()).collect() }
    };
    // 行き先（画面の座標）・向き・大きさ
    let dest: Vec<(f64, f64, f64, f64)> = inp
        .shapes
        .iter()
        .enumerate()
        .map(|(i, sh_)| {
            let (cx, cy) = match &sh_.e {
                Geom::Digit { e, .. } => (e.x, e.y),
                g => {
                    let pts = polygon(g);
                    let k = pts.len() as f64;
                    (pts.iter().map(|q| q.0).sum::<f64>() / k, pts.iter().map(|q| q.1).sum::<f64>() / k)
                }
            };
            (ox + cx * sc, oy + cy * sc, unit[i].2, unit[i].1 * sc)
        })
        .collect();
    let landed = |i: usize| place(i, dest[i].0, dest[i].1, dest[i].2, dest[i].3);
    let al = inp.alpha;
    let fin_need = inp.finale_text.as_ref().map_or(0.0, |f| f.need());
    let pl = plan(n, s, fin_need);
    let total = (pl.len * FPS).round() as usize;
    let (aim, cr, cc, recoil) = (s.num("aim"), s.num("crosshair"), s.color("crosshair-color"), s.num("recoil"));
    let (tracer, flash, hit, hs, hc) = (s.color("tracer"), s.num("flash"), s.num("hit"), s.num("hit-size"), s.color("hit-color"));
    // 銃口: 画面の下の真ん中（少し外）
    let muzzle = (sw as f64 / 2.0, sh as f64 + 30.0);
    let photo: Vec<f64> = crate::movie::resample(inp.photo, inp.w, inp.h, pwi, phi);
    // 完成形の文字（GDR-ANIM-030）
    let mut ftext: Vec<(Overlay, f64, f64, f64, &crate::finale::Row)> = Vec::new();
    if let Some(ft) = &inp.finale_text {
        let (fs, lay) = (ft.sizes(sw, sh), ft.layout(sw, sh));
        for (i, r) in ft.rows.iter().enumerate() {
            let (f, (y, hh)) = (fs[i], lay[i]);
            let oh = hh.ceil() as usize;
            let (x, by) = (sw as f64 / 2.0, hh / 2.0 + f * 0.35);
            let it = [
                Item::Text { x: x + f * 0.04, y: by + f * 0.04, size: f, weight: r.weight, rgb: [0, 0, 0], a: r.shadow, text: r.text.clone() },
                Item::Text { x, y: by, size: f, weight: r.weight, rgb: r.color.map(|v| v as u8), a: 1.0, text: r.text.clone() },
            ];
            ftext.push((quiz::render(&it, sw, oh)?, y, hh, pl.fin + ft.start(i), r));
        }
    }
    // 着いた図形を重ねておく絵（撃つ間が縮んでも飛ぶ時間は同じなので、着く順 = 置いた順）
    let mut canvas = vec![0.0; sw * sh * 3];
    for q in canvas.chunks_exact_mut(3) {
        q.copy_from_slice(&PAGE);
    }
    rect(&mut canvas, dim, clip.0, clip.1, clip.2, clip.3, inp.base, 1.0);
    let mut painted = 0usize;
    let mut mov = open(sw, sh, total).map_err(|e| format!("撃ち込む部品: {e}"))?;
    let mut bytes = vec![0u8; sw * sh * 3];
    let mut buf = vec![0.0; sw * sh * 3];
    let center = (sw as f64 / 2.0, sh as f64 / 2.0);
    let pos = |i: usize| (dest[i].0, dest[i].1);
    for f in 0..total {
        let t = f as f64 / FPS;
        while painted < n && pl.fire[painted] + pl.fly <= t {
            fill_shape(&mut canvas, dim, &landed(painted), inp.shapes[painted].color, al, Some(clip), 0.0);
            painted += 1;
        }
        buf.copy_from_slice(&canvas);
        // 写真へ移る
        let su = if s.num("fade") > 0.0 { ((t - pl.photo0) / s.num("fade")).clamp(0.0, 1.0) } else { 0.0 };
        if su > 0.0 {
            let e = ease(su);
            for y in 0..phi {
                for x in 0..pwi {
                    let o = ((oy as usize + y) * sw + ox as usize + x) * 3;
                    for c in 0..3 {
                        buf[o + c] = buf[o + c] * (1.0 - e) + photo[(y * pwi + x) * 3 + c] * e;
                    }
                }
            }
        }
        let k = pl.fire.partition_point(|&a| a <= t);
        // 飛んでいる弾: 銃口から一直線に。小さく出て、着くと部品の大きさ。後ろに筋
        let j0 = pl.fire.partition_point(|&a| a + pl.fly <= t).max(painted);
        for i in j0..k {
            let u = ((t - pl.fire[i]) / pl.fly).clamp(0.0, 1.0);
            let (dx, dy, da, dk) = dest[i];
            let (x, y) = (muzzle.0 + (dx - muzzle.0) * u, muzzle.1 + (dy - muzzle.1) * u);
            let tl = (u - 0.35).max(0.0);
            let tail = (muzzle.0 + (dx - muzzle.0) * tl, muzzle.1 + (dy - muzzle.1) * tl);
            fill(&mut buf, dim, &seg(tail, (x, y), 3.0), tracer, 0.85 * (1.0 - u * 0.5), None, 1.0);
            fill_shape(&mut buf, dim, &place(i, x, y, da, dk * (0.35 + 0.65 * u)), inp.shapes[i].color, 1.0 + (al - 1.0) * u, None, 1.0);
        }
        // 命中の印（着いてから hit 秒）
        if hit > 0.0 {
            let h0 = pl.fire.partition_point(|&a| a + pl.fly + hit <= t);
            let h1 = pl.fire.partition_point(|&a| a + pl.fly <= t);
            for i in h0..h1 {
                let u = (t - pl.fire[i] - pl.fly) / hit;
                hitmarker(&mut buf, dim, dest[i].0, dest[i].1, hs, hc, u.clamp(0.0, 1.0));
            }
        }
        // 撃つ瞬間の光（画面の下）
        if flash > 0.0 && k > 0 {
            let e = t - pl.fire[k - 1];
            if e < 0.06 {
                let a = flash * (1.0 - e / 0.06);
                let r = 90.0;
                let star: Vec<(f64, f64)> = (0..16).map(|q| {
                    let ang = q as f64 / 16.0 * 2.0 * PI;
                    let rr = if q % 2 == 0 { r } else { r * 0.45 };
                    (sw as f64 / 2.0 + rr * ang.cos(), sh as f64 + rr * ang.sin())
                }).collect();
                fill_shape(&mut buf, dim, &Outline { convex: false, cs: vec![star] }, tracer, a, None, 1.0);
            }
        }
        // 照準: 前の場所から次の場所へ（間の aim の割合で着いて、残りは止まって狙う）。撃った直後は跳ね上がる
        let fade_out = if k >= n { (1.0 - (t - pl.fire[n - 1]) / 0.3).clamp(0.0, 1.0) } else { 1.0 };
        if fade_out > 0.0 && n > 0 {
            let (from, t0) = if k == 0 { (center, 0.0) } else { (pos(k - 1), pl.fire[k - 1]) };
            let (to, t1) = if k < n { (pos(k), pl.fire[k]) } else { (pos(n - 1), t0 + 1.0) };
            let u = ease(((t - t0) / ((t1 - t0) * aim).max(1e-9)).clamp(0.0, 1.0));
            let mut c = (from.0 + (to.0 - from.0) * u, from.1 + (to.1 - from.1) * u);
            if k > 0 {
                c.1 -= recoil * (-(t - t0) / 0.05).exp();
            }
            crosshair(&mut buf, dim, c.0, c.1, cr, cc, fade_out);
        }
        // 完成形の文字（GDR-ANIM-030）
        if let Some(ft) = &inp.finale_text {
            for (o, y, hh, t0, r) in &ftext {
                let e = t - t0;
                if e < 0.0 {
                    continue;
                }
                let a = if ft.fade > 0.0 { (e / ft.fade).min(1.0) } else { 1.0 };
                if r.band > 0.0 {
                    rect(&mut buf, dim, 0.0, *y, sw as f64, y + hh, r.band_color, r.band * a);
                }
                let kk = 1.0 + r.pulse * (PI * ft.pulse_speed * e).sin().powi(2);
                blit_scaled(&mut buf, dim, o, sw, sw as f64 / 2.0, y + hh / 2.0, kk, a);
            }
        }
        for (o, v) in bytes.iter_mut().zip(&buf) {
            *o = v.round().clamp(0.0, 255.0) as u8;
        }
        mov.push(&bytes).map_err(|e| format!("撃ち込む部品: {e}"))?;
    }
    let out = mov.finish().map_err(|e| format!("撃ち込む部品: {e}"))?;
    let r = |x: f64| (x * 10.0).round() / 10.0;
    let mut table = vec![Scene { name: format!("照準を合わせて撃ち込む（{n} 発）: 最初の 1 発〜最後がはまる"), start: r(s.num("lead")), end: r(pl.done) }];
    if s.num("fade") > 0.0 {
        table.push(Scene { name: "写真へ移る".into(), start: r(pl.photo0), end: r(pl.fin) });
    }
    table.push(Scene { name: "完成形".into(), start: r(pl.fin), end: r(total as f64 / FPS) });
    Ok((out, table))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_fires_all_within_build() {
        let s = defaults();
        let p = plan(2000, &s, 0.0);
        assert!((p.fire[1999] - (s.num("lead") + s.num("build"))).abs() < 1e-3, "{}", p.fire[1999]);
        // だんだん速くなる
        assert!(p.fire[1] - p.fire[0] > p.fire[1999] - p.fire[1998]);
        assert!(p.len > p.fin && p.fin > p.photo0 && p.photo0 > p.done);
    }
}
