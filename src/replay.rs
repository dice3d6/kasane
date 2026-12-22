//! 描き終えた後に図形を当て直して、制作の過程の動画のコマを作る（GDR-IO-028）。
//! 探索は置いた図形・番号・ラウンドの境目だけを残し、ここが同じ順に当て直す。コマ k は、番号が ⌈N·(k/F)^p⌉ に届いた
//! ラウンドの終わりの絵（探索の途中で写していたころと同じ時点）。地の出し方（`flat`・`fade`）と、描く所の外の透明・紙の色もここで決める。
//! 層の動画（GDR-ANIM-058）も同じ部品で層ごとのコマを作る。

use crate::fit::{Shape, Target};
use crate::movie::{FPS, Open, Screen, Sink};
use crate::opts::{Set, Spec, Ty};

/// オプションの頭の名前
pub const PREFIX: &str = "--movie-";

/// オプションの表（GDR-IO-028・GDR-ANIM-058 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "base", ty: Ty::Choice(&["auto", "flat", "fade"], "auto"), help: "地の出し方（flat は地が最初から覆う・fade は図形の当たった所から見え、地は時刻に比例して濃くなる。auto は 1 枚で flat・層の動画で fade）" },
    Spec { name: "paint", ty: Ty::NumOr(1.0, 120.0, "1 枚 10・層ごと 6"), help: "描く長さ（秒。層の動画では 1 層の長さ。層の設定の paint= が勝つ）" },
    Spec { name: "hold", ty: Ty::NumOr(0.0, 60.0, "1 枚 1・層の動画 5"), help: "描き終えて止める長さ（秒）" },
    Spec { name: "pow", ty: Ty::Num(1.0, 5.0, 3.0), help: "コマの時点の指数（大きいほど序盤をゆっくり見せる）" },
    Spec { name: "paper", ty: Ty::Text("auto"), help: "描く所の外の色 rrggbb（.mp4 だけ。auto は flat の 1 枚で今までどおり・ほかは白）" },
    Spec { name: "gap", ty: Ty::Num(0.0, 30.0, 0.5), help: "層の動画で、層を描き終えてから次の層を描き始めるまで（秒）" },
    Spec { name: "effect-start", ty: Ty::Choice(&["done", "end"], "done"), help: "層の動画で、層の演出の始まり（done はその層を描き終えた時・end は全部の層を描き終えた時。層の設定の effect-start= が勝つ）" },
    Spec { name: "effect-fade", ty: Ty::Num(0.0, 30.0, 1.0), help: "層の動画で、演出の強さを 0 から 1 へ上げる長さ（秒。層の設定の effect-fade= が勝つ）" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 層の動画だけで使うキー
pub const LAYERED_KEYS: &[&str] = &["gap", "effect-start", "effect-fade"];

/// 地の出し方（GDR-IO-028）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    /// 地が最初から描く所を覆う
    Flat,
    /// 図形の当たった所から見え、地は時刻に比例して濃くなる
    Fade,
}

/// コマの時点の決まり: 描くコマの数 F（コマ 0 は別）・止めるコマの数・指数
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub frames: usize,
    pub hold: usize,
    pub pow: f64,
}

impl Pace {
    /// 秒から（コマの数は round(秒 × 30)。描くコマは少なくとも 1）
    pub fn new(paint: f64, hold: f64, pow: f64) -> Pace {
        Pace { frames: ((paint * FPS).round() as usize).max(1), hold: (hold * FPS).round() as usize, pow }
    }

    /// コマの数（コマ 0〜F と止めるコマ）
    pub fn total(&self) -> usize {
        self.frames + 1 + self.hold
    }
}

/// 置いた図形の記録: 当てた順の（番号・図形）と、ラウンドごとの最後の番号（探索の `Stats::rounds`）
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rec {
    pub shapes: Vec<(usize, Shape)>,
    pub rounds: Vec<usize>,
}

/// コマ k（0〜F）までに当てる図形の数。n は探索する図形の数（番号は 1〜n）。
/// コマ k は、番号が ⌈n·(k/F)^p⌉ 以上の最初のラウンドの終わりまで。そういうラウンドがなければ（止めどころで止めた）全部
pub fn counts(rec: &Rec, n: usize, pace: &Pace) -> Vec<usize> {
    let thr = crate::movie::thresholds(n, pace.frames, pace.pow);
    let all = rec.shapes.len();
    (0..=pace.frames)
        .map(|k| {
            if k == 0 {
                return 0;
            }
            match rec.rounds.iter().find(|&&r| r >= thr[k]) {
                Some(&last) => rec.shapes.partition_point(|(i, _)| *i <= last),
                None => all,
            }
        })
        .collect()
}

/// 図形を順に当て直す途中の絵。fade のときは、図形だけの色（前に掛けた形）P と覆った割合 c も持つ
pub struct Replay<'a> {
    t: &'a Target,
    shapes: &'a [(usize, Shape)],
    /// 図形を置く前の絵
    start: &'a [f64],
    /// 今の絵（探索の絵と同じ）
    pub cur: Vec<f64>,
    cov: Option<(Vec<f64>, Vec<f64>)>,
    done: usize,
}

impl<'a> Replay<'a> {
    pub fn new(t: &'a Target, start: &'a [f64], shapes: &'a [(usize, Shape)], base: Base) -> Replay<'a> {
        let cov = (base == Base::Fade).then(|| (vec![0.0; t.w * t.h * 3], vec![0.0; t.w * t.h]));
        Replay { t, shapes, start, cur: start.to_vec(), cov, done: 0 }
    }

    /// 図形を count 枚目まで当てる（戻らない）
    pub fn advance(&mut self, count: usize) {
        let al = self.t.params.alpha;
        while self.done < count.min(self.shapes.len()) {
            let s = &self.shapes[self.done].1;
            self.t.apply(&mut self.cur, s);
            if let Some((p, c)) = self.cov.as_mut() {
                self.t.cover(&s.e, |i, w| {
                    let a = al * w;
                    for q in 0..3 {
                        p[i + q] += a * (s.color[q] - p[i + q]);
                    }
                    c[i / 3] += a * (1.0 - c[i / 3]);
                });
            }
            self.done += 1;
        }
    }

    /// 層の色（前に掛けた形）と不透明度（描く所の重みを掛ける前）。r は地の濃さ（fade のとき。1 で今の絵そのもの）
    pub fn layer(&self, r: f64) -> (Vec<f64>, Vec<f64>) {
        match &self.cov {
            Some((p, c)) if r < 1.0 => {
                let n = self.t.w * self.t.h;
                let mut col = vec![0.0; n * 3];
                let mut a = vec![0.0; n];
                for i in 0..n {
                    let rest = r * (1.0 - c[i]);
                    a[i] = c[i] + rest;
                    for q in 0..3 {
                        col[i * 3 + q] = p[i * 3 + q] + rest * self.start[i * 3 + q];
                    }
                }
                (col, a)
            }
            _ => (self.cur.clone(), vec![1.0; self.t.w * self.t.h]),
        }
    }
}

/// 層の色と不透明度に、描く所の重みを掛ける
pub fn weighted(col: &[f64], a: &[f64], wt: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let a: Vec<f64> = a.iter().zip(wt).map(|(a, w)| a * w).collect();
    let col = col.iter().enumerate().map(|(j, v)| v * wt[j / 3]).collect();
    (col, a)
}

/// 紙（描く所の外の色）の上に、前に掛けた色 col・不透明度 a の層を重ねた絵
pub fn over_paper(col: &[f64], a: &[f64], paper: [f64; 3]) -> Vec<f64> {
    let mut out = vec![0.0; col.len()];
    for i in 0..a.len() {
        for q in 0..3 {
            out[i * 3 + q] = paper[q] * (1.0 - a[i]) + col[i * 3 + q];
        }
    }
    out
}

/// 透明付きの画面のコマ（RGBA・straight）。絵の外（余白・そろえた余り）は透明。色は前に掛けた形 col を不透明度で割る
pub fn rgba(scr: &Screen, col: &[f64], a: &[f64]) -> Vec<u8> {
    let (fw, fh) = (scr.fw, scr.fh);
    let mut out = vec![0u8; fw * fh * 4];
    for y in 0..scr.h {
        for x in 0..scr.w {
            let i = y * scr.w + x;
            let al = a[i].clamp(0.0, 1.0);
            let ab = (al * 255.0).round() as u8;
            if ab == 0 {
                continue;
            }
            let o = ((y + scr.oy) * fw + x + scr.ox) * 4;
            for q in 0..3 {
                out[o + q] = (col[i * 3 + q] / al).round().clamp(0.0, 255.0) as u8;
            }
            out[o + 3] = ab;
        }
    }
    out
}

/// 1 枚の制作の過程の動画の書き方
#[derive(Clone, Copy, Debug)]
pub struct Single {
    pub pace: Pace,
    pub base: Base,
    /// 描く所の外の色（None は auto: flat なら今の絵のまま・fade なら白）
    pub paper: Option<[f64; 3]>,
    /// 透明付き（`.mov`）
    pub alpha: bool,
}

/// 1 枚の制作の過程の動画を書く（GDR-IO-028）。t の範囲（描く所）の外は、透明・紙の色・今の絵のまま
pub fn write_single<S: Sink>(t: &Target, start: &[f64], rec: &Rec, n: usize, cfg: &Single, scr: &Screen, open: impl Open<S>) -> std::io::Result<S::Out> {
    let cnt = counts(rec, n, &cfg.pace);
    let wt = crate::camera::weights(&t.mask, t.w, t.h);
    let mut rp = Replay::new(t, start, &rec.shapes, cfg.base);
    let mut mov = open(scr.fw, scr.fh, cfg.pace.total())?;
    let f = cfg.pace.frames;
    let mut last = Vec::new();
    for (k, &c) in cnt.iter().enumerate() {
        // 図形が増えないコマは同じ絵（fade は地の濃さがコマごとに変わる）
        if k > 0 && cfg.base == Base::Flat && c == cnt[k - 1] {
            mov.push(&last)?;
            continue;
        }
        rp.advance(c);
        let r = if cfg.base == Base::Fade { k as f64 / f as f64 } else { 1.0 };
        last = if !cfg.alpha && cfg.base == Base::Flat && cfg.paper.is_none() {
            scr.render(&rp.cur)
        } else {
            let (col, a) = rp.layer(r);
            let (col, a) = weighted(&col, &a, &wt);
            if cfg.alpha { rgba(scr, &col, &a) } else { scr.render(&over_paper(&col, &a, cfg.paper.unwrap_or([255.0; 3]))) }
        };
        mov.push(&last)?;
    }
    for _ in 0..cfg.pace.hold {
        mov.push(&last)?;
    }
    mov.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fit::Params;
    use crate::geom::{Ellipse, Geom};

    fn target(w: usize, h: usize, mask: Vec<bool>) -> Target {
        Target { w, h, px: vec![0.0; w * h * 3], mask, params: Params { alpha: 0.6, ..Params::default() }, palette: Vec::new(), digit: None }
    }

    fn el(x: f64, y: f64, r: f64, c: [f64; 3]) -> Shape {
        Shape { e: Geom::Ellipse(Ellipse { x, y, rx: r, ry: r, a: 0.0 }), color: c, delta: -1.0 }
    }

    #[test]
    fn counts_follow_round_ends() {
        // 番号 1〜10。ラウンドは 1〜4・5〜8・9〜10。置いた図形は 1・3・6・9
        let rec = Rec { shapes: [1, 3, 6, 9].iter().map(|&i| (i, el(1.0, 1.0, 1.0, [0.0; 3]))).collect(), rounds: vec![4, 8, 10] };
        let pace = Pace { frames: 4, hold: 0, pow: 1.0 };
        // しきい: ⌈10·k/4⌉ = 0・3・5・8・10
        assert_eq!(counts(&rec, 10, &pace), vec![0, 2, 3, 3, 4]);
        // 止めどころで止めた（ラウンドが 4 まで）: 届かないコマは全部
        let stop = Rec { rounds: vec![4], ..rec.clone() };
        assert_eq!(counts(&stop, 10, &pace), vec![0, 2, 4, 4, 4]);
    }

    #[test]
    fn pace_matches_old_movie() {
        let p = Pace::new(10.0, 1.0, 3.0);
        // 探索の途中で写していたころの 300 コマ（コマ 0 を除く）と完成の 30 コマ
        assert_eq!((p.frames, p.hold, p.total()), (300, 30, 331));
    }

    #[test]
    fn fade_ends_at_flat_and_grows() {
        let (w, h) = (12, 10);
        let t = target(w, h, vec![true; w * h]);
        let start: Vec<f64> = (0..w * h * 3).map(|i| [90.0, 120.0, 60.0][i % 3]).collect();
        let sh: Vec<(usize, Shape)> = vec![(1, el(4.0, 4.0, 3.0, [250.0, 10.0, 10.0])), (2, el(7.0, 5.0, 2.5, [10.0, 200.0, 40.0]))];
        let mut rp = Replay::new(&t, &start, &sh, Base::Fade);
        let (_, a0) = rp.layer(0.0);
        assert!(a0.iter().all(|&a| a == 0.0));
        rp.advance(1);
        let (_, a1) = rp.layer(0.3);
        rp.advance(2);
        let (col, a2) = rp.layer(0.6);
        assert!(a1.iter().zip(&a2).all(|(x, y)| y + 1e-12 >= *x));
        // r = 1 に近いと今の絵に近づき、r = 1 は今の絵そのもの
        let (c9, _) = rp.layer(1.0 - 1e-12);
        assert!(c9.iter().zip(&rp.cur).all(|(x, y)| (x - y).abs() < 1e-6));
        let (c1, a) = rp.layer(1.0);
        assert_eq!((c1, a.iter().all(|&v| v == 1.0)), (rp.cur.clone(), true));
        // 前に掛けた色は不透明度を超えない（straight にして 255 を超えない）
        assert!(a2.iter().enumerate().all(|(i, &al)| (0..3).all(|q| col[i * 3 + q] <= al * 255.0 + 1e-9)));
    }

    #[test]
    fn replay_matches_search() {
        // 探索の絵と、記録から当て直した絵が同じ
        let (w, h) = (24, 18);
        let px: Vec<f64> = (0..w * h * 3).map(|i| ((i * 37) % 255) as f64).collect();
        let t = Target { px, ..target(w, h, vec![true; w * h]) };
        let start = vec![128.0; w * h * 3];
        let mut cur = start.clone();
        let plan = crate::fit::Plan { shapes: 30, searches: 20, threads: 1, seed: 7, max_r0: 8.0, pow: 1.0, batch: 4, reseed: None };
        let mut rec = Rec::default();
        let st = t
            .run(&mut cur, &plan, |n, b, _| {
                if let Some(b) = b {
                    rec.shapes.push((n, *b));
                }
                Ok(())
            })
            .unwrap();
        rec.rounds = st.rounds.clone();
        let mut rp = Replay::new(&t, &start, &rec.shapes, Base::Flat);
        rp.advance(usize::MAX);
        assert_eq!(rp.cur, cur);
        assert_eq!(*rec.rounds.last().unwrap(), 30);
    }

    #[test]
    fn writes_every_frame() {
        // 8×2 の絵、図形 2 つ。コマは 331 で、どれも 8×2×3 バイト。コマ 0 は下地、最後は描き終えた絵
        let (w, h) = (8, 2);
        let t = target(w, h, vec![true; w * h]);
        let start = vec![0.0; w * h * 3];
        let rec = Rec { shapes: vec![(3, el(2.0, 1.0, 3.0, [200.0; 3])), (7, el(6.0, 1.0, 3.0, [100.0; 3]))], rounds: vec![4, 8, 10] };
        let cfg = Single { pace: Pace::new(10.0, 1.0, 3.0), base: Base::Flat, paper: None, alpha: false };
        let out = write_single(&t, &start, &rec, 10, &cfg, &Screen::new(w, h, None), crate::movie::mem).unwrap();
        let frame_bytes = w * h * 3;
        // ftyp（20）+ mdat の頭（8）+ コマ + moov
        let mdat = u32::from_be_bytes(out[20..24].try_into().unwrap()) as usize;
        assert_eq!(&out[24..28], b"mdat");
        assert_eq!(mdat, 8 + 331 * frame_bytes);
        assert_eq!(&out[28..28 + frame_bytes], &vec![0u8; frame_bytes][..]);
        let mut rp = Replay::new(&t, &start, &rec.shapes, Base::Flat);
        rp.advance(2);
        let last = 28 + 330 * frame_bytes;
        assert_eq!(&out[last..last + frame_bytes], &crate::movie::frame(&rp.cur, w, h).0[..]);
    }

    #[test]
    fn rgba_outside_is_clear() {
        let scr = Screen::new(5, 3, None);
        let col = vec![100.0; 15 * 3];
        let mut a = vec![1.0; 15];
        a[0] = 0.0;
        a[1] = 0.5;
        let col: Vec<f64> = col.iter().enumerate().map(|(j, v)| v * a[j / 3]).collect();
        let f = rgba(&scr, &col, &a);
        assert_eq!(f.len(), scr.fw * scr.fh * 4);
        assert_eq!(&f[0..8], &[0, 0, 0, 0, 100, 100, 100, 128]);
        // そろえた余りの列（x = 5〜7）は透明
        assert_eq!(&f[5 * 4..8 * 4], &[0; 12]);
    }
}
