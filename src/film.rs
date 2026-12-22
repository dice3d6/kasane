//! 層を奥から順に描く 1 本の動画（GDR-ANIM-058）。層ごとに図形を当て直し（`replay`）、奥から手前へ重ねる。
//! 層 i を描いている間、奥の層は描き終えた絵（と、始まっていればその演出）。演出は層の絵を動かすもの（sway・motion）と、
//! 層の上・次の層の下に置く粒や光（散る・降る・光る族）。どちらも `Act` で受け取り、ここは時刻の割り付けと重ね方だけを持つ。

use crate::fit::Target;
use crate::movie::{Open, Screen, Sink};
use crate::replay::{counts, rgba, Base, Pace, Rec, Replay};

/// 層の演出（GDR-ANIM-058）。t は演出の始まりからの秒、k は強さ（0〜1）
pub trait Act: Sync {
    /// 層の絵そのもの（w×h の RGB。描き終えた絵の代わり）。動かさない演出は None
    fn picture(&self, _t: f64, _k: f64) -> Option<Vec<f64>> {
        None
    }
    /// 層の上に置く粒や光（前に掛けた色 w×h×3 と不透明度 w×h）。置かない演出は None
    fn overlay(&self, _t: f64, _k: f64) -> Option<(Vec<f64>, Vec<f64>)> {
        None
    }
}

/// 層の絵を動かす演出（sway・motion）: 時刻と強さから層の絵を描く関数
pub struct Moves<P: Fn(f64, f64) -> Vec<f64> + Sync>(pub P);

impl<P: Fn(f64, f64) -> Vec<f64> + Sync> Act for Moves<P> {
    fn picture(&self, t: f64, k: f64) -> Option<Vec<f64>> {
        Some((self.0)(t, k))
    }
}

/// 粒や光（散る・降る・光る族）: w×h の画面に黒い地と白い地で描き、2 枚の差で透明を求める（GDR-ANIM-021）。強さは不透明度に掛ける
pub struct Particles {
    pub fx: Box<dyn crate::effect::Fx>,
    pub w: usize,
    pub h: usize,
}

impl Act for Particles {
    fn overlay(&self, t: f64, k: f64) -> Option<(Vec<f64>, Vec<f64>)> {
        let n = self.w * self.h;
        let mut black = vec![0u8; n * 3];
        let mut white = vec![255u8; n * 3];
        self.fx.draw(&mut black, t);
        self.fx.draw(&mut white, t);
        let m = crate::effect::matte(&black, &white);
        let mut col = vec![0.0; n * 3];
        let mut a = vec![0.0; n];
        for i in 0..n {
            let al = m[i * 4 + 3] as f64 / 255.0 * k;
            a[i] = al;
            for q in 0..3 {
                col[i * 3 + q] = m[i * 4 + q] as f64 * al;
            }
        }
        Some((col, a))
    }
}

/// 演出と、その始まりのコマ・強さを上げるコマの数
pub struct Fx<'a> {
    pub act: Box<dyn Act + 'a>,
    pub start: usize,
    pub fade: usize,
}

/// 層 1 つ
pub struct Layer<'a> {
    pub t: &'a Target,
    /// 図形を置く前の絵
    pub start: &'a [f64],
    pub rec: &'a Rec,
    /// 探索した図形の数（番号は 1〜n）
    pub n: usize,
    /// 描くコマの数 F（コマ 0 は別）
    pub frames: usize,
    pub fx: Option<Fx<'a>>,
}

/// 動画全体の書き方
#[derive(Clone, Copy, Debug)]
pub struct Cfg {
    pub base: Base,
    pub pow: f64,
    /// 層の間に止めるコマの数
    pub gap: usize,
    /// 全部を描き終えて止めるコマの数
    pub hold: usize,
    /// どの層も描かない所の色（`.mp4`）
    pub paper: [f64; 3],
    /// 透明付き（`.mov`）
    pub alpha: bool,
}

/// 時刻の割り付け: 層ごとの描き始めのコマと、コマの数。層 i はコマ s_i〜s_i + F_i（F_i + 1 コマ）で描き、
/// gap コマ止めて次の層へ。最後の層を描き終えたら hold コマ止める
pub fn plan(frames: &[usize], gap: usize, hold: usize) -> (Vec<usize>, usize) {
    let mut s = Vec::with_capacity(frames.len());
    let mut at = 0;
    for (i, &f) in frames.iter().enumerate() {
        s.push(at);
        at += f + 1;
        if i + 1 < frames.len() {
            at += gap;
        }
    }
    (s, at + hold)
}

/// 層 i を描き終えたコマ
pub fn done_at(starts: &[usize], frames: &[usize], i: usize) -> usize {
    starts[i] + frames[i]
}

/// 演出の強さ: 始まりの前は 0、始まりから fade コマで 1 へ（なめらかに）
pub fn strength(g: usize, start: usize, fade: usize) -> f64 {
    if g < start {
        return 0.0;
    }
    if fade == 0 {
        return 1.0;
    }
    let x = ((g - start) as f64 / fade as f64).min(1.0);
    x * x * (3.0 - 2.0 * x)
}

/// 前に掛けた色 c・不透明度 a の上に、層（前に掛けた色 col・不透明度 la）を重ねる
fn over(c: &mut [f64], a: &mut [f64], col: &[f64], la: &[f64]) {
    for i in 0..a.len() {
        let k = 1.0 - la[i];
        a[i] = a[i] * k + la[i];
        for q in 0..3 {
            c[i * 3 + q] = c[i * 3 + q] * k + col[i * 3 + q];
        }
    }
}

/// 層の色と不透明度に、描く所の重みを掛ける
fn weighted(col: &[f64], a: &[f64], wt: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let a: Vec<f64> = a.iter().zip(wt).map(|(a, w)| a * w).collect();
    let col = col.iter().enumerate().map(|(j, v)| v * wt[j / 3]).collect();
    (col, a)
}

/// 層の動画を書く（GDR-ANIM-058）
pub fn write<S: Sink>(layers: &[Layer], cfg: &Cfg, scr: &Screen, open: impl Open<S>) -> std::io::Result<S::Out> {
    let frames: Vec<usize> = layers.iter().map(|l| l.frames).collect();
    let (starts, total) = plan(&frames, cfg.gap, cfg.hold);
    let (w, h) = (scr.w, scr.h);
    let cnts: Vec<Vec<usize>> = layers.iter().map(|l| counts(l.rec, l.n, &Pace { frames: l.frames, hold: 0, pow: cfg.pow })).collect();
    let wts: Vec<Vec<f64>> = layers.iter().map(|l| crate::camera::weights(&l.t.mask, w, h)).collect();
    let mut rps: Vec<Replay> = layers.iter().map(|l| Replay::new(l.t, l.start, &l.rec.shapes, cfg.base)).collect();
    // 描き終えて動かない層の、重みを掛けた色と不透明度
    let mut done: Vec<Option<(Vec<f64>, Vec<f64>)>> = vec![None; layers.len()];
    let mut mov = open(scr.fw, scr.fh, total)?;
    for g in 0..total {
        let mut c = vec![0.0; w * h * 3];
        let mut a = vec![0.0; w * h];
        for (j, ly) in layers.iter().enumerate() {
            if g < starts[j] {
                continue;
            }
            let k = (g - starts[j]).min(ly.frames);
            let fx = ly.fx.as_ref().map(|f| (f, strength(g, f.start, f.fade), (g.saturating_sub(f.start)) as f64 / crate::replay::FPS));
            let moving = fx.as_ref().and_then(|(f, s, t)| if *s > 0.0 { f.act.picture(*t, *s) } else { None });
            if let Some(pic) = moving {
                let (col, la) = weighted(&pic, &vec![1.0; w * h], &wts[j]);
                over(&mut c, &mut a, &col, &la);
            } else if k == ly.frames {
                let d = done[j].get_or_insert_with(|| {
                    rps[j].advance(usize::MAX);
                    let (col, la) = rps[j].layer(1.0);
                    weighted(&col, &la, &wts[j])
                });
                over(&mut c, &mut a, &d.0, &d.1);
            } else {
                rps[j].advance(cnts[j][k]);
                let r = if cfg.base == Base::Fade { k as f64 / ly.frames as f64 } else { 1.0 };
                let (col, la) = rps[j].layer(r);
                let (col, la) = weighted(&col, &la, &wts[j]);
                over(&mut c, &mut a, &col, &la);
            }
            if let Some((f, s, t)) = fx
                && s > 0.0
                && let Some((col, la)) = f.act.overlay(t, s)
            {
                over(&mut c, &mut a, &col, &la);
            }
        }
        let img = if cfg.alpha {
            rgba(scr, &c, &a)
        } else {
            let out: Vec<f64> = (0..w * h * 3).map(|i| cfg.paper[i % 3] * (1.0 - a[i / 3]) + c[i]).collect();
            scr.render(&out)
        };
        mov.push(&img)?;
    }
    mov.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fit::{Params, Shape};
    use crate::geom::{Ellipse, Geom};

    fn target(w: usize, h: usize, mask: Vec<bool>) -> Target {
        Target { w, h, px: Vec::new(), mask, params: Params { alpha: 0.7, ..Params::default() }, palette: Vec::new(), digit: None }
    }

    fn el(x: f64, y: f64, r: f64, c: [f64; 3]) -> Shape {
        Shape { e: Geom::Ellipse(Ellipse { x, y, rx: r, ry: r, a: 0.0 }), color: c, delta: -1.0 }
    }

    #[test]
    fn plan_lengths() {
        // 3 層・6 秒（180 コマ）・gap 15・hold 150 → (181 + 15) × 2 + 181 + 150
        let (s, total) = plan(&[180, 180, 180], 15, 150);
        assert_eq!(s, vec![0, 196, 392]);
        assert_eq!(total, 392 + 181 + 150);
        assert_eq!(done_at(&s, &[180, 180, 180], 1), 376);
        assert_eq!(plan(&[10], 99, 0), (vec![0], 11));
    }

    #[test]
    fn strength_rises() {
        assert_eq!((strength(4, 5, 10), strength(5, 5, 10), strength(15, 5, 10), strength(99, 5, 10)), (0.0, 0.0, 1.0, 1.0));
        assert!((strength(10, 5, 10) - 0.5).abs() < 1e-12);
        assert_eq!(strength(5, 5, 0), 1.0);
    }

    struct Push(Vec<Vec<u8>>);
    impl Sink for Push {
        type Out = Vec<Vec<u8>>;
        fn push(&mut self, rgb: &[u8]) -> std::io::Result<()> {
            self.0.push(rgb.to_vec());
            Ok(())
        }
        fn finish(self) -> std::io::Result<Vec<Vec<u8>>> {
            Ok(self.0)
        }
    }

    /// 奥の層は全面、手前の層は左半分。手前を描いている間、奥は描き終えた絵。最後のコマは層の合成（camera::compose）と同じ
    #[test]
    fn layers_in_order_and_end_matches_camera() {
        let (w, h) = (16, 8);
        let back = target(w, h, vec![true; w * h]);
        let front = target(w, h, (0..w * h).map(|i| i % w < 8).collect());
        let s0: Vec<f64> = (0..w * h * 3).map(|i| [60.0, 80.0, 100.0][i % 3]).collect();
        let s1: Vec<f64> = (0..w * h * 3).map(|i| [200.0, 180.0, 40.0][i % 3]).collect();
        let r0 = Rec { shapes: vec![(1, el(5.0, 4.0, 3.0, [250.0, 0.0, 0.0])), (2, el(11.0, 4.0, 3.0, [0.0, 250.0, 0.0]))], rounds: vec![1, 2] };
        let r1 = Rec { shapes: vec![(1, el(3.0, 3.0, 2.5, [0.0, 0.0, 250.0]))], rounds: vec![1] };
        let ls = [Layer { t: &back, start: &s0, rec: &r0, n: 2, frames: 4, fx: None }, Layer { t: &front, start: &s1, rec: &r1, n: 1, frames: 4, fx: None }];
        let cfg = Cfg { base: Base::Fade, pow: 1.0, gap: 2, hold: 3, paper: [255.0; 3], alpha: false };
        let scr = Screen::new(w, h, None);
        let out = write(&ls, &cfg, &scr, |_, _, _| Ok(Push(Vec::new()))).unwrap();
        let (st, total) = plan(&[4, 4], 2, 3);
        assert_eq!(out.len(), total);
        // コマ 0 は紙だけ（fade で何も見えない）
        assert!(out[0].iter().all(|&v| v == 255));
        // 手前の層の描き始め（fade のコマ 0）は、奥の層の描き終えた絵と同じ
        assert_eq!(out[st[1]], out[st[1] - 1]);
        // 最後のコマ = 層の合成（ずらしなし・倍率 1）。どこも覆われている
        let mut cur = Vec::new();
        for (t, s, r) in [(&back, &s0, &r0), (&front, &s1, &r1)] {
            let mut rp = Replay::new(t, s, &r.shapes, Base::Flat);
            rp.advance(usize::MAX);
            cur.push(crate::camera::prepare(&rp.cur, &t.mask, w, h, 0.0));
        }
        let comp = crate::camera::compose(&cur, w, h, &[0.0, 0.0], &[1.0, 1.0]);
        assert_eq!(out[total - 1], scr.render(&comp));
    }

    struct Tint;
    impl Act for Tint {
        fn overlay(&self, _t: f64, k: f64) -> Option<(Vec<f64>, Vec<f64>)> {
            Some((vec![255.0 * k * 0.5; 16 * 8 * 3], vec![k * 0.5; 16 * 8]))
        }
    }

    /// 演出は始まる前は何もせず、手前の層に隠れる
    #[test]
    fn overlay_waits_and_hides_behind_front() {
        let (w, h) = (16, 8);
        let back = target(w, h, vec![true; w * h]);
        let front = target(w, h, (0..w * h).map(|i| i % w < 8).collect());
        let s0 = vec![0.0; w * h * 3];
        let s1 = vec![100.0; w * h * 3];
        let r = Rec::default();
        let (st, total) = plan(&[2, 2], 0, 2);
        let fx = Fx { act: Box::new(Tint), start: done_at(&st, &[2, 2], 0), fade: 0 };
        let ls = [Layer { t: &back, start: &s0, rec: &r, n: 1, frames: 2, fx: Some(fx) }, Layer { t: &front, start: &s1, rec: &r, n: 1, frames: 2, fx: None }];
        let cfg = Cfg { base: Base::Flat, pow: 1.0, gap: 0, hold: 2, paper: [0.0; 3], alpha: false };
        let scr = Screen::new(w, h, None);
        let out = write(&ls, &cfg, &scr, |_, _, _| Ok(Push(Vec::new()))).unwrap();
        // 始まる前（コマ 1）は奥の層の色 0、始まったら右半分が 128
        assert_eq!(out[1][(w - 1) * 3], 0);
        assert_eq!(out[total - 1][(w - 1) * 3], 128);
        // 手前の層（左半分・不透明）の下に隠れる
        assert_eq!(out[total - 1][3], 100);
    }
}
