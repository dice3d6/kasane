//! 骨組みで層を動かす動画（GDR-ANIM-049）。骨のファイル `--rig` の関節と、動きのファイル `--rig-motion` の値から、
//! 層ごとの変形をコマごとに作り、層を奥から手前へ重ねる。`file` はファイルの読み方、`pose` は時刻の値と親子の計算、
//! `bend` は線の骨の曲げ（GDR-ANIM-050）。
//! 層の絵と画素の読み方は `camera` と同じもの（`LayerImg`・`read4`）を使い、変形は親子を掛け合わせられるよう別に持つ

mod bend;
mod file;
mod pose;
#[cfg(test)]
mod tests;

pub use file::{At, Motion, Rig, parse_motion, parse_rig};
use bend::{Bend, Sheet};
use pose::Mat;

use crate::camera::{self, LayerImg};
use crate::movie::{FrameCfg, Open, Screen, Sink};
use crate::opts::{Set, Spec, Ty};

/// オプションの頭の名前
pub const PREFIX: &str = "--rig-";

/// オプションの表（GDR-ANIM-049）。`--rig-motion`・`--rig-out` は表の外（ファイルの名前）
pub const SPECS: &[Spec] = &[
    Spec { name: "source", ty: Ty::Choice(&["shapes", "pixels"], "shapes"), help: "動かす絵（shapes 描いた図形の絵・pixels 層の目標の絵。穴を埋めた後・input= があればその絵）" },
    Spec { name: "fps", ty: Ty::Num(1.0, 120.0, 30.0), help: "1 秒のコマの数（整数）" },
    Spec { name: "mesh", ty: Ty::Num(0.001, 0.1, 0.005), help: "線の骨の層をゆがめる網目の間隔（絵の長い辺に対する割合）" },
    Spec { name: "mesh-min", ty: Ty::Num(1.0, 100.0, 4.0), help: "網目の間隔の下限（評価の画素）" },
    Spec { name: "line-step", ty: Ty::Num(1.0, 256.0, 16.0), help: "線の骨の 1 区間を分ける数（整数）" },
    Spec { name: "blend", ty: Ty::Num(0.0005, 0.5, 0.011), help: "曲がる所を混ぜる幅（絵の長い辺に対する割合。大きいほどなだらか）" },
    Spec { name: "blend-max", ty: Ty::Num(1.0, 1000.0, 32.0), help: "網目の頂点 1 つが付く、線の骨の点の数の上限（整数）" },
    Spec { name: "soft", ty: Ty::Num(file::SOFT.0, file::SOFT.1, 1.0), help: "骨に soft= を書かないときの曲がり方（1 区間いっぱいでなめらか・小さいほど関節で折れる）" },
    Spec { name: "back", ty: Ty::Color("141414"), help: "どの層にも覆われない所の色" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 層 1 つと、付けた骨の番号（付けない層は動かない）・線の骨に付けた層の曲げの材料
pub struct Part {
    img: LayerImg,
    bone: Option<usize>,
    bend: Option<Bend>,
}

impl Part {
    /// at は `Rig::attach` の値。k は元の絵の画素から評価の画素への倍率
    pub fn new(img: LayerImg, at: Option<At>, rig: &Rig, size: (usize, usize), k: f64, set: &Set) -> Part {
        let bend = at.filter(|a| rig.bones[a.0].is_line()).map(|(b, range)| Bend::new(&rig.bones[b], range, &img, size, k, set));
        Part { img, bone: at.map(|a| a.0), bend }
    }
}

/// 層を丸ごと動かして重ねる（点の骨）。動かない層は `camera::compose` と同じ値になる
fn draw_rigid(img: &LayerImg, m: Mat, (w, h): (usize, usize), out: &mut [f64]) {
    let inv = m.inverse();
    // 塗るのは、範囲の外接の箱を動かした先のまわりだけ
    let bb = img.bbox;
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
            let (c, wt) = camera::read4(img, w, h, a - 0.5, b - 0.5);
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

/// 骨ごとの、裏返った三角形がいちばん多かったコマ（数・コマの番号）
type Folds = Vec<(usize, usize)>;

/// コマを描く働き手の持ち物
#[derive(Default)]
struct Work {
    rgb: Vec<u8>,
    sheet: Sheet,
    folds: Folds,
}

/// 時刻 t の絵: 層を奥から手前へ重ねる。骨ごとの裏返った三角形の数も返す
fn compose(parts: &[Part], rig: &Rig, m: &Motion, t: f64, k: f64, size: (usize, usize), back: [f64; 3], sheet: &mut Sheet) -> (Vec<f64>, Vec<usize>) {
    let (world, joints) = (rig.world(m, t, k), rig.joints(m, t));
    let mut out: Vec<f64> = (0..size.0 * size.1 * 3).map(|i| back[i % 3]).collect();
    let mut folded = vec![0; rig.bones.len()];
    for p in parts {
        match (p.bone, &p.bend) {
            // どの関節も曲げないときは、根元に付いて動くだけ
            (Some(b), Some(bend)) if joints[b].iter().any(|a| *a != 0.0) => folded[b] += bend.draw(&p.img, &joints[b], world[b], size, sheet, &mut out),
            (b, _) => draw_rigid(&p.img, b.map_or(Mat::ID, |b| world[b]), size, &mut out),
        }
    }
    (out, folded)
}

/// 骨組みの動画のコマを書く。k は元の絵の画素から評価の画素への倍率（骨の座標と x・y に掛ける）。
/// コマは働き手で並列に描く（どのコマも前のコマを読まない。GDR-PERF-003）。返すのは出口の結果と、曲げすぎの知らせ
pub fn write<S: Sink>(parts: &[Part], rig: &Rig, motion: &Motion, k: f64, set: &Set, scr: &Screen, fc: &FrameCfg, open: impl Open<S>) -> std::io::Result<(S::Out, Vec<String>)> {
    let (size, fps, back) = ((scr.w, scr.h), set.num("fps"), set.color("back"));
    let total = motion.frames(fps);
    let mut mov = open(scr.fw, scr.fh, total)?;
    // 1 コマの領域: 重ねた絵・曲げた層を塗る面（色と重み）・画面の RGB
    let per_frame = (scr.w * scr.h * 7 * 8 + scr.fw * scr.fh * 3) as u64;
    let (nw, _) = crate::movie::frame_workers(fc, per_frame, total);
    let mut works: Vec<Work> = (0..nw).map(|_| Work { folds: vec![(0, 0); rig.bones.len()], ..Work::default() }).collect();
    crate::movie::push_frames(&mut mov, total, &mut works, |wk, f| {
        let (cur, folded) = compose(parts, rig, motion, f as f64 / fps, k, size, back, &mut wk.sheet);
        wk.rgb = scr.render(&cur);
        for (best, n) in wk.folds.iter_mut().zip(folded).filter(|(b, n)| *n > b.0) {
            *best = (n, f);
        }
        Ok(())
    }, |wk| &wk.rgb)
    .map_err(std::io::Error::other)?;
    // 働き手の分け方によらないよう、数の多いほう・同じなら早いコマを取る
    let notes = rig.bones.iter().enumerate().filter_map(|(b, bone)| {
        let (n, f) = works.iter().map(|w| w.folds[b]).max_by_key(|&(n, f)| (n, std::cmp::Reverse(f)))?;
        (n > 0).then(|| format!("骨 {}: 曲げすぎて裏返った三角形があり、塗らずに飛ばしました（いちばん多いのは {:.2} 秒で {n} 個。角度を小さくする・骨の soft を大きくする・層を分けて bone={}:区間 で受け持つ所を決める）", bone.name, f as f64 / fps, bone.name))
    }).collect();
    Ok((mov.finish()?, notes))
}
