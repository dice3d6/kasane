//! 骨組みで層を動かす動画（GDR-ANIM-049）。骨のファイル `--rig` の関節と、動きのファイル `--rig-motion` の値から、
//! 層ごとの変形をコマごとに作り、層を奥から手前へ重ねる。`file` はファイルの読み方、`pose` は時刻の値と親子の計算。
//! 層の絵と画素の読み方は `camera` と同じもの（`LayerImg`・`read4`）を使い、変形は親子を掛け合わせられるよう別に持つ

mod file;
mod pose;
#[cfg(test)]
mod tests;

pub use file::{Motion, Rig, parse_motion, parse_rig};
pub use pose::Mat;

use crate::camera::{self, LayerImg};
use crate::movie::{FrameCfg, Open, Screen, Sink};
use crate::opts::{Set, Spec, Ty};

/// オプションの頭の名前
pub const PREFIX: &str = "--rig-";

/// オプションの表（GDR-ANIM-049）。`--rig-motion`・`--rig-out` は表の外（ファイルの名前）
pub const SPECS: &[Spec] = &[
    Spec { name: "source", ty: Ty::Choice(&["shapes", "pixels"], "shapes"), help: "動かす絵（shapes 描いた図形の絵・pixels 層の目標の絵。穴を埋めた後・input= があればその絵）" },
    Spec { name: "fps", ty: Ty::Num(1.0, 120.0, 30.0), help: "1 秒のコマの数（整数）" },
    Spec { name: "back", ty: Ty::Color("141414"), help: "どの層にも覆われない所の色" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 層 1 つと、それを付けた骨の番号（付けない層は動かない）
pub struct Part {
    pub img: LayerImg,
    pub bone: Option<usize>,
}

/// 層を奥から手前へ重ねる。world は骨ごとの変形（`Rig::world`）。動かない層は `camera::compose` と同じ値になる
fn compose(parts: &[Part], world: &[Mat], w: usize, h: usize, back: [f64; 3]) -> Vec<f64> {
    let mut out: Vec<f64> = (0..w * h * 3).map(|i| back[i % 3]).collect();
    for p in parts {
        let m = p.bone.map_or(Mat::ID, |b| world[b]);
        let inv = m.inverse();
        // 塗るのは、範囲の外接の箱を動かした先のまわりだけ
        let bb = p.img.bbox;
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for (x, y) in [(bb[0], bb[1]), (bb[2], bb[1]), (bb[0], bb[3]), (bb[2], bb[3])] {
            let (x, y) = m.apply(x, y);
            lo = [lo[0].min(x), lo[1].min(y)];
            hi = [hi[0].max(x), hi[1].max(y)];
        }
        let span = |a: f64, b: f64, n: usize| ((a.floor() - 2.0).clamp(0.0, n as f64) as usize, (b.ceil() + 2.0).clamp(0.0, n as f64) as usize);
        let ((x0, x1), (y0, y1)) = (span(lo[0], hi[0], w), span(lo[1], hi[1], h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (a, b) = inv.apply(x as f64 + 0.5, y as f64 + 0.5);
                // 絵の外を読むときは描かない（端の画素を引き延ばさない。`camera::compose_xf` と同じ）
                if a < -0.5 || b < -0.5 || a > w as f64 + 0.5 || b > h as f64 + 0.5 {
                    continue;
                }
                let (c, wt) = camera::read4(&p.img, w, h, a - 0.5, b - 0.5);
                if wt <= 0.0 {
                    continue;
                }
                let i = (y * w + x) * 3;
                for k in 0..3 {
                    out[i + k] = out[i + k] * (1.0 - wt) + c[k];
                }
            }
        }
    }
    out
}

/// 骨組みの動画のコマを書く。k は元の絵の画素から評価の画素への倍率（骨の座標と x・y に掛ける）。
/// コマは働き手で並列に描く（どのコマも前のコマを読まない。GDR-PERF-003）
pub fn write<S: Sink>(parts: &[Part], rig: &Rig, motion: &Motion, k: f64, set: &Set, scr: &Screen, fc: &FrameCfg, open: impl Open<S>) -> std::io::Result<S::Out> {
    let (w, h, fps, back) = (scr.w, scr.h, set.num("fps"), set.color("back"));
    let total = motion.frames(fps);
    let mut mov = open(scr.fw, scr.fh, total)?;
    let per_frame = (w * h * 3 * 8 + scr.fw * scr.fh * 3) as u64;
    let (nw, _) = crate::movie::frame_workers(fc, per_frame, total);
    let mut works: Vec<Vec<u8>> = vec![Vec::new(); nw];
    crate::movie::push_frames(&mut mov, total, &mut works, |b, f| {
        *b = scr.render(&compose(parts, &rig.world(motion, f as f64 / fps, k), w, h, back));
        Ok(())
    }, |b| b)
    .map_err(std::io::Error::other)?;
    mov.finish()
}
