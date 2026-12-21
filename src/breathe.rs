//! 息をする静止画 `--breathe`（GDR-ANIM-054）。乱数の種だけを変えて描いた同じ絵を輪にして回す。描き直しは入口（`cli`）が行い、
//! ここは値の表・種を替える境目・見せるコマの数・輪の回数と、絵を順に書く所だけを持つ。

use crate::movie::{Open, Sink};
use crate::opts::{Set, Spec, Ty};
use crate::rng;

/// オプションの頭の名前
pub const PREFIX: &str = "--breathe-";

/// `-n` も作風の枚数も無いときの図形の数（枚数が多いと種を変えても同じ絵に見える）
pub const DEFAULT_SHAPES: usize = 2500;

/// 動画のコマ毎秒（`movie` の出口と同じ）
const FPS: f64 = 30.0;

/// オプションの表（GDR-ANIM-054 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "count", ty: Ty::Num(2.0, 60.0, 8.0), help: "輪にする絵の枚数" },
    Spec { name: "rate", ty: Ty::Num(1.0, 30.0, 7.5), help: "1 秒に見せる枚数（30 ÷ 整数 に寄せる）" },
    Spec { name: "len", ty: Ty::Num(0.5, 600.0, 6.0), help: "動画の長さ（秒。輪がちょうど何回かになるように寄せる）" },
    Spec { name: "keep", ty: Ty::Num(0.0, 0.95, 0.25), help: "全部の枚で同じにする図形の割合（先に置いた順。0 で全部が揺れる）" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 1 枚を見せるコマの数（1 秒に rate 枚。30 ÷ 整数 のいちばん近い値に寄せる）
pub fn hold(rate: f64) -> usize {
    // 近さは 1 秒の枚数で比べる（コマの数で四捨五入すると、速いほうに寄りすぎる）
    let n = (FPS / rate).floor().max(1.0);
    if (FPS / n - rate).abs() <= (FPS / (n + 1.0) - rate).abs() { n as usize } else { n as usize + 1 }
}

/// 輪を回す回数（len 秒にいちばん近い整数。少なくとも 1）
pub fn loops(len: f64, count: usize, hold: usize) -> usize {
    ((len * FPS / (count * hold) as f64).round() as usize).max(1)
}

/// 種を替える境目の番号: keep × n 以下でいちばん大きい batch の倍数。ラウンドの途中で替えると、重なりで捨てる候補が変わって、
/// 境目より前の図形まで変わる
pub fn boundary(n: usize, keep: f64, batch: usize) -> usize {
    let b = batch.max(1);
    (keep * n as f64 + 1e-9) as usize / b * b
}

/// i 枚目（1 から）の、境目より後の探索の種
pub fn seed_of(seed: u64, i: usize) -> u64 {
    rng::mix(rng::mix(seed) ^ i as u64)
}

/// 絵（画面のコマの RGB）を順に hold コマずつ、loops 回くり返して書く
pub fn write<S: Sink>(imgs: &[Vec<u8>], hold: usize, loops: usize, fw: usize, fh: usize, open: impl Open<S>) -> std::io::Result<S::Out> {
    let mut mov = open(fw, fh, imgs.len() * hold * loops)?;
    for _ in 0..loops {
        for im in imgs {
            for _ in 0..hold {
                mov.push(im)?;
            }
        }
    }
    mov.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_rate_loops_and_boundary() {
        assert_eq!([7.5, 8.0, 7.0, 30.0, 25.0, 20.0, 1.0].map(hold), [4, 4, 4, 1, 1, 2, 30]);
        assert_eq!((loops(6.0, 8, 4), loops(0.5, 60, 30), loops(6.4, 8, 4)), (6, 1, 6));
        // 2500 × 0.25 = 625 は 16 個のラウンドの途中なので、624 に下げる
        assert_eq!((boundary(2500, 0.25, 16), boundary(2500, 0.0, 16), boundary(100, 0.5, 1), boundary(30, 0.1, 16)), (624, 0, 50, 0));
        assert_eq!((1..60).map(|i| seed_of(0, i)).collect::<std::collections::HashSet<_>>().len(), 59);
    }

    #[test]
    fn writes_a_whole_number_of_loops() {
        let imgs = vec![vec![1u8; 8 * 2 * 3], vec![2u8; 8 * 2 * 3]];
        let v = write(&imgs, 2, 3, 8, 2, crate::movie::mem).unwrap();
        let one = write(&imgs, 2, 1, 8, 2, crate::movie::mem).unwrap();
        assert!(v.len() >= one.len() + 8 * 48);
    }
}
