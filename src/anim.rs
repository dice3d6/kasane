//! 層の動きの動画（GDR-ANIM-001）。層を描き終えた後、層を奥から手前へ重ね、
//! `move=blink` の層を縦につぶし（まばたき）、`move=nod` の層とその手前の層を首のまわりに動かす（うなずき）。

use crate::camera::{self, LayerImg, Xf};
use crate::movie::{MovWriter, Screen};
use std::io::Write;

/// 1 秒のコマの数と、動画の長さ（6 秒）
const FPS: f64 = 30.0;
pub const FRAMES: usize = 180;
/// まばたきの始まりの時刻と長さ（秒）・いちばん閉じたときの縦の倍率
const BLINKS: [f64; 2] = [1.0, 4.2];
const BLINK_LEN: f64 = 0.25;
const BLINK_MIN: f64 = 0.05;
/// うなずきの始まりと長さ（秒）
const NOD_AT: f64 = 2.0;
const NOD_LEN: f64 = 1.4;

/// 層の動き
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Move {
    #[default]
    None,
    Nod,
    Blink,
}

impl Move {
    pub fn parse(v: &str) -> Option<Move> {
        match v {
            "none" => Some(Move::None),
            "nod" => Some(Move::Nod),
            "blink" => Some(Move::Blink),
            _ => None,
        }
    }
}

/// 区間 [t0, t0 + len] で 0 → 1 → 0 となめらかに動く山（区間の外は 0）
fn bump(t: f64, t0: f64, len: f64) -> f64 {
    let s = (t - t0) / len;
    if !(0.0..=1.0).contains(&s) {
        return 0.0;
    }
    0.5 - 0.5 * (2.0 * std::f64::consts::PI * s).cos()
}

/// 時刻 t（秒）での、層ごとの変形。moves は層ごとの（動き・うなずきの角度（度））
pub fn transforms(layers: &[LayerImg], moves: &[(Move, f64)], t: f64) -> Vec<Xf> {
    let b = BLINKS.iter().map(|&t0| bump(t, t0, BLINK_LEN)).fold(0.0, f64::max);
    let n = bump(t, NOD_AT, NOD_LEN);
    let mut nod: Option<(f64, f64, f64, f64)> = None;
    let mut out = Vec::with_capacity(layers.len());
    for (ly, &(mv, angle)) in layers.iter().zip(moves) {
        let bb = ly.bbox;
        if mv == Move::Nod {
            // 軸: 首（範囲のいちばん下の部分の重心の横の位置・箱の下の辺）。角度の符号で向き（正は時計回り。左を向いた横顔は負で下を向く）
            nod = Some((ly.neck.0, ly.neck.1, angle.to_radians() * n, 1.0));
        }
        let mut xf = Xf::default();
        if let Some((px, py, th, sy)) = nod
            && (th != 0.0 || sy != 1.0)
        {
            xf.outer = Some((px, py, th, sy));
        }
        if mv == Move::Blink && b > 0.0 {
            xf.inner = Some(((bb[1] + bb[3]) / 2.0, 1.0 - (1.0 - BLINK_MIN) * b));
        }
        out.push(xf);
    }
    out
}

/// 動きの動画のコマを .mov に書く（カメラは止める）
pub fn write<W: Write>(layers: &[LayerImg], moves: &[(Move, f64)], w: usize, h: usize, scr: &Screen, out: W) -> std::io::Result<W> {
    let mut mov = MovWriter::new(out, scr.fw, scr.fh, FRAMES)?;
    let zero = vec![0.0; layers.len()];
    let one = vec![1.0; layers.len()];
    for f in 0..FRAMES {
        let xf = transforms(layers, moves, f as f64 / FPS);
        mov.push(&scr.render(&camera::compose_xf(layers, w, h, &zero, &one, &xf)))?;
    }
    mov.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn imgs() -> Vec<LayerImg> {
        let (w, h) = (40, 30);
        let c: Vec<f64> = (0..w * h * 3).map(|i| (i % 11) as f64 * 20.0).collect();
        let head: Vec<bool> = (0..w * h).map(|i| (10..30).contains(&(i % w)) && (5..25).contains(&(i / w))).collect();
        let eyes: Vec<bool> = (0..w * h).map(|i| (14..26).contains(&(i % w)) && (10..14).contains(&(i / w))).collect();
        vec![camera::prepare(&c, &vec![true; w * h], w, h, 0.0), camera::prepare(&c, &head, w, h, 0.0), camera::prepare(&c, &eyes, w, h, 0.0)]
    }

    #[test]
    fn moves_and_timing() {
        assert_eq!(Move::parse("blink"), Some(Move::Blink));
        assert_eq!(Move::parse("wink"), None);
        let ls = imgs();
        let mv = [(Move::None, 0.0), (Move::Nod, 6.0), (Move::Blink, 6.0)];
        // 動いていない時刻は、どの層も変形しない（最初と最後のコマも）
        for t in [0.0, 0.5, (FRAMES - 1) as f64 / FPS] {
            assert!(transforms(&ls, &mv, t).iter().all(|x| x.outer.is_none() && x.inner.is_none()), "{t}");
        }
        // まばたきの真ん中: 目の層だけがつぶれる
        let x = transforms(&ls, &mv, BLINKS[0] + BLINK_LEN / 2.0);
        assert!(x[0].inner.is_none() && x[1].inner.is_none());
        let (cy, sy) = x[2].inner.unwrap();
        assert!((cy - 12.0).abs() < 1e-9 && (sy - BLINK_MIN).abs() < 1e-9);
        // うなずきの真ん中: 頭の層とその手前の目の層が、首（頭の箱の下の辺の中央）のまわりに回る。奥の層は動かない
        let x = transforms(&ls, &mv, NOD_AT + NOD_LEN / 2.0);
        assert!(x[0].outer.is_none());
        for i in [1, 2] {
            let (px, py, th, sy) = x[i].outer.unwrap();
            assert!((px - 20.0).abs() < 1e-9 && (py - 25.0).abs() < 1e-9 && (th - 6f64.to_radians()).abs() < 1e-9 && sy == 1.0);
        }
    }

    #[test]
    fn writes_all_frames() {
        let ls = imgs();
        let scr = Screen::new(40, 30, None);
        let out = write(&ls, &[(Move::None, 0.0), (Move::Nod, 6.0), (Move::Blink, 6.0)], 40, 30, &scr, Vec::new()).unwrap();
        let mdat = u32::from_be_bytes(out[20..24].try_into().unwrap()) as usize;
        assert_eq!(mdat, 8 + FRAMES * scr.fw * scr.fh * 3);
    }
}
