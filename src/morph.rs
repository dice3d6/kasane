//! 2 枚の絵のモーフィング（GDR-ANIM-002）。A と B を同じ設定で描き、置いた順の図形どうしを組にして、
//! 位置・形・色を補間する。図形ごとに動く時刻をずらす（置いた順。大きな図形から先に動く）。

use crate::fit::{Shape, Target};
use crate::geom::{Ellipse, Geom};
use crate::movie::{Open, Sink, Screen};
use std::f64::consts::PI;

/// A で止める・変わる・B で止めるコマの数（30 コマで 1 秒）
pub const HOLD_A: usize = 30;
pub const MOVE: usize = 120;
pub const HOLD_B: usize = 30;
pub const FRAMES: usize = HOLD_A + MOVE + HOLD_B;
/// 時刻のずらし: 図形 i は、変わる区間のうち [STAGGER·i/n, STAGGER·i/n + (1 − STAGGER)] で動く
const STAGGER: f64 = 0.6;

fn ease(t: f64) -> f64 {
    0.5 - 0.5 * (PI * t.clamp(0.0, 1.0)).cos()
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// 向きの差を、180 度で同じ形になる楕円・長方形のいちばん短い回り方（−90〜90 度）にする
fn turn(a: f64, b: f64) -> f64 {
    let mut d = (b - a) % PI;
    if d > PI / 2.0 {
        d -= PI;
    } else if d < -PI / 2.0 {
        d += PI;
    }
    d
}

fn lerp_e(a: &Ellipse, b: &Ellipse, t: f64) -> Ellipse {
    Ellipse { x: lerp(a.x, b.x, t), y: lerp(a.y, b.y, t), rx: lerp(a.rx, b.rx, t), ry: lerp(a.ry, b.ry, t), a: a.a + turn(a.a, b.a) * t }
}

/// 2 つの図形の間（t = 0 で a、1 で b）。種類が違えば None
pub fn between(a: &Shape, b: &Shape, t: f64) -> Option<Shape> {
    let e = match (&a.e, &b.e) {
        (Geom::Ellipse(p), Geom::Ellipse(q)) => Geom::Ellipse(lerp_e(p, q, t)),
        (Geom::Rect(p), Geom::Rect(q)) => Geom::Rect(lerp_e(p, q, t)),
        (Geom::Glyph { e: p, d }, Geom::Glyph { e: q, d: dq }) if d == dq => Geom::Glyph { e: lerp_e(p, q, t), d: *d },
        (Geom::Tri(p), Geom::Tri(q)) => Geom::Tri([0, 1, 2].map(|i| (lerp(p[i].0, q[i].0, t), lerp(p[i].1, q[i].1, t)))),
        _ => return None,
    };
    Some(Shape { e, color: [0, 1, 2].map(|k| lerp(a.color[k], b.color[k], t)), delta: 0.0 })
}

/// 変わる区間の進み p（0〜1）での、図形 i（n 個のうち）の進み
fn local(p: f64, i: usize, n: usize) -> f64 {
    let s = STAGGER * i as f64 / n.max(1) as f64;
    ease((p - s) / (1.0 - STAGGER))
}

/// 進み p のコマを描く。余った図形（片方にしかない）は不透明度を 0 から・0 へ変える
pub fn frame(t: &Target, a: &[Shape], b: &[Shape], bg: ([f64; 3], [f64; 3]), p: f64) -> Vec<f64> {
    let g = ease(p);
    let bgc: [f64; 3] = [0, 1, 2].map(|k| lerp(bg.0[k], bg.1[k], g));
    let mut cur: Vec<f64> = (0..t.w * t.h * 3).map(|i| bgc[i % 3]).collect();
    let n = a.len().max(b.len());
    let al = t.params.alpha;
    for i in 0..n {
        let u = local(p, i, n);
        match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) => {
                if let Some(s) = between(x, y, u) {
                    t.apply_alpha(&mut cur, &s, al);
                }
            }
            (Some(x), None) if u < 1.0 => t.apply_alpha(&mut cur, x, al * (1.0 - u)),
            (None, Some(y)) if u > 0.0 => t.apply_alpha(&mut cur, y, al * u),
            _ => {}
        }
    }
    cur
}

/// モーフィングの動画のコマを .mov に書く（コマはスレッドに分けて描く）
pub fn write<S: Sink>(t: &Target, a: &[Shape], b: &[Shape], bg: ([f64; 3], [f64; 3]), scr: &Screen, threads: usize, open: impl Open<S>) -> std::io::Result<S::Out> {
    let mut mov = open(scr.fw, scr.fh, FRAMES)?;
    let first = scr.render(&frame(t, a, b, bg, 0.0));
    for _ in 0..HOLD_A {
        mov.push(&first)?;
    }
    let chunk = threads.max(1) * 2;
    let mut f = 0;
    while f < MOVE {
        let ids: Vec<usize> = (f..(f + chunk).min(MOVE)).collect();
        let imgs: Vec<Vec<u8>> = std::thread::scope(|sc| {
            let hs: Vec<_> = ids.iter().map(|&k| sc.spawn(move || scr.render(&frame(t, a, b, bg, (k + 1) as f64 / MOVE as f64)))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for im in &imgs {
            mov.push(im)?;
        }
        f += ids.len();
    }
    let last = scr.render(&frame(t, a, b, bg, 1.0));
    for _ in 0..HOLD_B {
        mov.push(&last)?;
    }
    mov.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fit::Params;

    fn sh(x: f64, a: f64, c: f64) -> Shape {
        Shape { e: Geom::Ellipse(Ellipse { x, y: 10.0, rx: 5.0, ry: 2.0, a }), color: [c; 3], delta: 0.0 }
    }

    fn target() -> Target {
        Target { w: 30, h: 20, px: vec![0.0; 30 * 20 * 3], mask: vec![true; 600], params: Params::default(), palette: Vec::new(), digit: None }
    }

    #[test]
    fn ends_are_a_and_b() {
        let t = target();
        let a = vec![sh(8.0, 0.1, 200.0), sh(12.0, 0.5, 50.0), sh(20.0, 1.0, 90.0)];
        let b = vec![sh(22.0, 3.0, 10.0), sh(5.0, 0.2, 240.0)];
        let bg = ([10.0; 3], [100.0; 3]);
        // p = 0 は A そのもの、p = 1 は B そのもの（A だけの図形は消える）
        let draw = |ss: &[Shape], c: f64| {
            let mut cur = vec![c; 30 * 20 * 3];
            for s in ss {
                t.apply_alpha(&mut cur, s, t.params.alpha);
            }
            cur
        };
        let close = |x: &[f64], y: &[f64]| x.iter().zip(y).all(|(p, q)| (p - q).abs() < 1e-9);
        assert!(close(&frame(&t, &a, &b, bg, 0.0), &draw(&a, 10.0)));
        assert!(close(&frame(&t, &a, &b, bg, 1.0), &draw(&b, 100.0)));
    }

    #[test]
    fn interpolation() {
        // 向きは短い回り方（170 度と 10 度の間は 20 度）
        let m = between(&sh(0.0, 170f64.to_radians(), 0.0), &sh(10.0, 10f64.to_radians(), 100.0), 0.5).unwrap();
        let Geom::Ellipse(e) = m.e else { panic!() };
        assert!((e.x - 5.0).abs() < 1e-9 && (m.color[0] - 50.0).abs() < 1e-9);
        assert!(((e.a.to_degrees() - 180.0).abs() < 1e-6), "{}", e.a.to_degrees());
        // 三角形は頂点どうし。種類が違えば None
        let ta = Shape { e: Geom::Tri([(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)]), color: [0.0; 3], delta: 0.0 };
        let tb = Shape { e: Geom::Tri([(2.0, 2.0), (8.0, 2.0), (2.0, 10.0)]), color: [0.0; 3], delta: 0.0 };
        let Geom::Tri(p) = between(&ta, &tb, 0.5).unwrap().e else { panic!() };
        assert_eq!(p, [(1.0, 1.0), (6.0, 1.0), (1.0, 7.0)]);
        assert!(between(&ta, &sh(0.0, 0.0, 0.0), 0.5).is_none());
        // 時刻のずらし: 初めの図形が先に動き、最後の図形は終わりに動き終わる
        assert!(local(0.3, 0, 100) > local(0.3, 99, 100));
        assert_eq!(local(0.0, 0, 100), 0.0);
        assert_eq!(local(1.0, 99, 100), 1.0);
    }

    #[test]
    fn writes_all_frames() {
        let t = target();
        let a = vec![sh(8.0, 0.1, 200.0)];
        let scr = Screen::new(30, 20, None);
        let out = write(&t, &a, &a, ([0.0; 3], [9.0; 3]), &scr, 3, crate::movie::mem).unwrap();
        let mdat = u32::from_be_bytes(out[20..24].try_into().unwrap()) as usize;
        assert_eq!(mdat, 8 + FRAMES * scr.fw * scr.fh * 3);
    }
}
