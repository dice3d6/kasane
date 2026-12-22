//! 層のカメラの動画（GDR-IO-007）。層を描き終えた後、各層の絵と範囲を奥から手前へ重ね、
//! 層の奥行き（depth）で横に流れ、全体がゆっくり寄る動画を作る。

use crate::movie::{Open, Sink, Screen};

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
    /// 範囲の外接の箱（x0, y0, x1, y1。絵の座標。動きの軸に使う。GDR-ANIM-001）
    pub bbox: [f64; 4],
    /// 首: 範囲のいちばん下（箱の高さの下 15%）の画素の重心（うなずきの軸。GDR-ANIM-001）
    pub neck: (f64, f64),
}

/// 層の変形（GDR-ANIM-001）。outer: 軸 (px, py) のまわりに、縦の倍率 sy を掛けてから角度 θ 回す。
/// inner: 高さ cy を軸に縦の倍率を掛ける（まばたき）。点は inner → outer の順に動く
#[derive(Clone, Copy, Default, Debug)]
pub struct Xf {
    pub outer: Option<(f64, f64, f64, f64)>,
    pub inner: Option<(f64, f64)>,
}

impl Xf {
    /// 出力の点 (x, y) に写る、層の点（逆の変換）
    pub fn inverse(&self, mut x: f64, mut y: f64) -> (f64, f64) {
        if let Some((px, py, th, sy)) = self.outer {
            let (dx, dy) = (x - px, y - py);
            let (c, s) = (th.cos(), th.sin());
            x = px + c * dx + s * dy;
            y = py + (-s * dx + c * dy) / sy;
        }
        if let Some((cy, sy)) = self.inner {
            y = cy + (y - cy) / sy;
        }
        (x, y)
    }
}

/// 層の絵と範囲から、合成の材料を作る。重み = 範囲を 1 画素ぶんぼかしたもの × 範囲（範囲の外は 0）
pub fn prepare(cur: &[f64], mask: &[bool], w: usize, h: usize, depth: f64) -> LayerImg {
    let wt = weights(mask, w, h);
    let pc = (0..w * h * 3).map(|i| cur[i] * wt[i / 3]).collect();
    let mut bbox = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (i, _) in mask.iter().enumerate().filter(|(_, m)| **m) {
        let (x, y) = ((i % w) as f64, (i / w) as f64);
        bbox = [bbox[0].min(x), bbox[1].min(y), bbox[2].max(x + 1.0), bbox[3].max(y + 1.0)];
    }
    if bbox[0] > bbox[2] {
        bbox = [0.0, 0.0, w as f64, h as f64];
    }
    let low = bbox[3] - 0.15 * (bbox[3] - bbox[1]);
    let (mut sx, mut n) = (0.0, 0.0);
    for (i, _) in mask.iter().enumerate().filter(|(_, m)| **m) {
        if ((i / w) as f64 + 0.5) >= low {
            sx += (i % w) as f64 + 0.5;
            n += 1.0;
        }
    }
    let neck = (if n > 0.0 { sx / n } else { (bbox[0] + bbox[2]) / 2.0 }, bbox[3]);
    LayerImg { pc, wt, depth, bbox, neck }
}

/// 範囲の縁の重み: 範囲を 3×3 でぼかしたもの × 範囲（範囲の外は 0。層の合成・透明付きの動画の縁。GDR-IO-007・028）
pub fn weights(mask: &[bool], w: usize, h: usize) -> Vec<f64> {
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
    wt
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
    compose_xf(layers, w, h, shifts, scales, &vec![Xf::default(); layers.len()])
}

/// compose に、層ごとの変形（GDR-ANIM-001）を足したもの。変形のない層は compose と同じ値を読む
pub fn compose_xf(layers: &[LayerImg], w: usize, h: usize, shifts: &[f64], scales: &[f64], xfs: &[Xf]) -> Vec<f64> {
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    let mut out: Vec<f64> = (0..w * h * 3).map(|i| DARK[i % 3]).collect();
    for (li, ly) in layers.iter().enumerate() {
        let (sh, sc) = (shifts[li], scales[li]);
        for y in 0..h {
            let v = cy + (y as f64 + 0.5 - cy) / sc - 0.5;
            for x in 0..w {
                let u = cx + (x as f64 + 0.5 - cx) / sc - sh - 0.5;
                let (u, v) = match xfs[li] {
                    Xf { outer: None, inner: None } => (u, v),
                    xf => {
                        let (a, b) = xf.inverse(u + 0.5, v + 0.5);
                        // 絵の外を読むときは描かない（端の画素を引き延ばさない）
                        if a < -0.5 || b < -0.5 || a > w as f64 + 0.5 || b > h as f64 + 0.5 {
                            continue;
                        }
                        (a - 0.5, b - 0.5)
                    }
                };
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

/// カメラのコマ f（どのコマも前のコマを読まない）
fn camera_frame(layers: &[LayerImg], w: usize, h: usize, scr: &Screen, f: usize) -> Vec<u8> {
    let (s1, scale) = motion(f);
    let shifts: Vec<f64> = layers.iter().map(|l| l.depth * s1 * w as f64).collect();
    let scales = vec![scale; layers.len()];
    scr.render(&compose(layers, w, h, &shifts, &scales))
}

/// カメラの動画のコマを .mov に書く。コマは働き手で並列に描く（GDR-PERF-003）
pub fn write<S: Sink>(layers: &[LayerImg], w: usize, h: usize, scr: &Screen, fc: &crate::movie::FrameCfg, open: impl Open<S>) -> std::io::Result<S::Out> {
    let mut mov = open(scr.fw, scr.fh, FRAMES + HOLD)?;
    // 1 コマの領域: 重ねた絵（f64）とその重み・画面の RGB
    let per_frame = (w * h * 4 * 8 + scr.fw * scr.fh * 3) as u64;
    let (nw, _) = crate::movie::frame_workers(fc, per_frame, FRAMES);
    let mut works: Vec<Vec<u8>> = vec![Vec::new(); nw];
    crate::movie::push_frames(&mut mov, FRAMES, &mut works, |b, f| {
        *b = camera_frame(layers, w, h, scr, f);
        Ok(())
    }, |b| b)
    .map_err(std::io::Error::other)?;
    let last = camera_frame(layers, w, h, scr, FRAMES - 1);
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
    fn transform_inverse() {
        // 回して縦につぶした点を逆の変換で戻すと元の点になる
        let xf = Xf { outer: Some((20.0, 25.0, 0.3, 0.9)), inner: Some((12.0, 0.4)) };
        let (x0, y0) = (17.0, 11.0);
        let y1 = 12.0 + (y0 - 12.0) * 0.4;
        let (dx, dy) = (x0 - 20.0, (y1 - 25.0) * 0.9);
        let (c, s) = (0.3f64.cos(), 0.3f64.sin());
        let (x2, y2) = (20.0 + c * dx - s * dy, 25.0 + s * dx + c * dy);
        let (a, b) = xf.inverse(x2, y2);
        assert!((a - x0).abs() < 1e-9 && (b - y0).abs() < 1e-9);
        // 変形のない compose_xf は compose と同じ
        let (ls, _, _, _) = layers();
        assert_eq!(compose(&ls, 40, 30, &[1.5, 3.0], &[1.1, 1.1]), compose_xf(&ls, 40, 30, &[1.5, 3.0], &[1.1, 1.1], &[Xf::default(); 2]));
        assert_eq!(ls[1].bbox, [10.0, 8.0, 25.0, 20.0]);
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
        let fc = |t| crate::movie::FrameCfg { threads: t, memory: 1 << 30 };
        let out = write(&ls, 40, 30, &scr, &fc(3), crate::movie::mem).unwrap();
        // 並列に描いても 1 本と同じ（GDR-PERF-003）
        assert_eq!(out, write(&ls, 40, 30, &scr, &fc(1), crate::movie::mem).unwrap());
        let mdat = u32::from_be_bytes(out[20..24].try_into().unwrap()) as usize;
        assert_eq!(mdat, 8 + (FRAMES + HOLD) * scr.fw * scr.fh * 3);
    }
}
