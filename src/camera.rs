//! 層のカメラの動画（GDR-IO-007）。層を描き終えた後、各層の絵と範囲を奥から手前へ重ね、
//! 層の奥行き（depth）で横に流れ、全体がゆっくり寄る動画を作る。

use crate::movie::{MovWriter, Screen};
use std::io::Write;

/// カメラの動きのコマの数（8 秒）と、最後に止めるコマ
pub const FRAMES: usize = 240;
pub const HOLD: usize = 15;
/// 横の流れの大きさ（depth 1 の層が、絵の幅に対して ±D 動く）と、寄りの大きさ
pub const SHIFT: f64 = 0.02;
pub const ZOOM: f64 = 0.08;
/// どの層にも覆われない画素の色
const DARK: [f64; 3] = [20.0, 20.0, 20.0];

/// 合成の材料の層: 重みを掛けた色と重み（範囲の内側だけで縁を下げる）
pub struct LayerImg {
    pc: Vec<f64>,
    wt: Vec<f64>,
    pub depth: f64,
}

/// 層の絵と範囲から、合成の材料を作る。重み = 範囲を 1 画素ぶんぼかしたもの × 範囲（範囲の外は 0）
pub fn prepare(cur: &[f64], mask: &[bool], w: usize, h: usize, depth: f64) -> LayerImg {
    let mut wt = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            if !mask[y * w + x] {
                continue;
            }
            let (mut s, mut n) = (0.0, 0.0);
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                    if xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h {
                        s += if mask[yy as usize * w + xx as usize] { 1.0 } else { 0.0 };
                        n += 1.0;
                    }
                }
            }
            wt[y * w + x] = s / n;
        }
    }
    let pc = (0..w * h * 3).map(|i| cur[i] * wt[i / 3]).collect();
    LayerImg { pc, wt, depth }
}

/// 時刻 f（0〜FRAMES−1）の、depth 1 あたりの横のずらし（絵の幅に対する割合）と、全体の倍率
pub fn motion(f: usize) -> (f64, f64) {
    let t = f as f64 / (FRAMES - 1) as f64;
    let e = 0.5 - 0.5 * (std::f64::consts::PI * t).cos();
    // 倍率の基準: 絵の幅の半分 × (1 − 1/倍率) が、ずらしの最大（D × 幅）より大きいこと → 1/(1 − 2D)。余裕を見て 2.5D
    (SHIFT * (2.0 * e - 1.0), (1.0 / (1.0 - 2.5 * SHIFT)) * (1.0 + ZOOM * e))
}

/// 層を奥から手前へ重ねる。層ごとの横のずらし（画素）と倍率を受け取る（双一次で読む）
pub fn compose(layers: &[LayerImg], w: usize, h: usize, shifts: &[f64], scales: &[f64]) -> Vec<f64> {
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    let mut out: Vec<f64> = (0..w * h * 3).map(|i| DARK[i % 3]).collect();
    for (li, ly) in layers.iter().enumerate() {
        let (sh, sc) = (shifts[li], scales[li]);
        for y in 0..h {
            let v = cy + (y as f64 + 0.5 - cy) / sc - 0.5;
            for x in 0..w {
                let u = cx + (x as f64 + 0.5 - cx) / sc - sh - 0.5;
                let (c, wt) = read4(ly, w, h, u, v);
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

/// 重みを掛けた色と重みを双一次で読む（端は切り詰め）
fn read4(ly: &LayerImg, w: usize, h: usize, u: f64, v: f64) -> ([f64; 3], f64) {
    let u = u.clamp(0.0, (w - 1) as f64);
    let v = v.clamp(0.0, (h - 1) as f64);
    let (x0, y0) = (u.floor() as usize, v.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (u - x0 as f64, v - y0 as f64);
    let ws = [((x0, y0), (1.0 - fx) * (1.0 - fy)), ((x1, y0), fx * (1.0 - fy)), ((x0, y1), (1.0 - fx) * fy), ((x1, y1), fx * fy)];
    let (mut c, mut wt) = ([0.0; 3], 0.0);
    for ((x, y), a) in ws {
        if a == 0.0 {
            continue;
        }
        let i = y * w + x;
        for k in 0..3 {
            c[k] += ly.pc[i * 3 + k] * a;
        }
        wt += ly.wt[i] * a;
    }
    (c, wt)
}

/// カメラの動画のコマを .mov に書く
pub fn write<W: Write>(layers: &[LayerImg], w: usize, h: usize, scr: &Screen, out: W) -> std::io::Result<W> {
    let mut mov = MovWriter::new(out, scr.fw, scr.fh, FRAMES + HOLD)?;
    let mut last = Vec::new();
    for f in 0..FRAMES {
        let (s1, scale) = motion(f);
        let shifts: Vec<f64> = layers.iter().map(|l| l.depth * s1 * w as f64).collect();
        let scales = vec![scale; layers.len()];
        last = scr.render(&compose(layers, w, h, &shifts, &scales));
        mov.push(&last)?;
    }
    for _ in 0..HOLD {
        mov.push(&last)?;
    }
    mov.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layers() -> (Vec<LayerImg>, Vec<f64>, Vec<f64>, Vec<bool>) {
        let (w, h) = (40, 30);
        let back: Vec<f64> = (0..w * h * 3).map(|i| (i % 7) as f64 * 10.0).collect();
        let front: Vec<f64> = (0..w * h * 3).map(|i| 200.0 + (i % 5) as f64).collect();
        let m: Vec<bool> = (0..w * h).map(|i| (10..25).contains(&(i % w)) && (8..20).contains(&(i / w))).collect();
        let ls = vec![prepare(&back, &vec![true; w * h], w, h, 0.1), prepare(&front, &m, w, h, 1.0)];
        (ls, back, front, m)
    }

    #[test]
    fn identity_composite() {
        // ずらし 0・倍率 1: 範囲の内側（縁から 1 画素より内）は手前、範囲の外は奥とビットまで一致
        let (ls, back, front, m) = layers();
        let (w, h) = (40, 30);
        let out = compose(&ls, w, h, &[0.0, 0.0], &[1.0, 1.0]);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let deep = (-1i64..=1).all(|dy| (-1i64..=1).all(|dx| {
                    let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                    xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h && m[yy as usize * w + xx as usize]
                }));
                for k in 0..3 {
                    if !m[i] {
                        assert_eq!(out[i * 3 + k], back[i * 3 + k], "{x} {y}");
                    } else if deep {
                        assert_eq!(out[i * 3 + k], front[i * 3 + k], "{x} {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn reads_stay_inside_the_picture() {
        // どのコマでも、depth 1 の層の読む座標が絵の中に収まる（端が見えない）
        let (w, h) = (800.0, 450.0);
        let (cx, cy) = (w / 2.0, h / 2.0);
        for f in 0..FRAMES {
            let (s1, sc) = motion(f);
            for depth in [0.0, 0.5, 1.0] {
                let sh = depth * s1 * w;
                for x in [0.0, w - 1.0] {
                    let u = cx + (x + 0.5 - cx) / sc - sh - 0.5;
                    assert!(u >= 0.0 && u <= w - 1.0, "f {f} depth {depth} u {u}");
                }
                for y in [0.0, h - 1.0] {
                    let v = cy + (y + 0.5 - cy) / sc - 0.5;
                    assert!(v >= 0.0 && v <= h - 1.0);
                }
            }
        }
    }

    #[test]
    fn writes_all_frames() {
        let (ls, _, _, _) = layers();
        let scr = Screen::new(40, 30, Some((1, 1)));
        let out = write(&ls, 40, 30, &scr, Vec::new()).unwrap();
        let mdat = u32::from_be_bytes(out[20..24].try_into().unwrap()) as usize;
        assert_eq!(mdat, 8 + (FRAMES + HOLD) * scr.fw * scr.fh * 3);
    }
}
