//! エフェクトの動画の書き出し（コマを描く・暗くする・ループ・透明の値を黒と白から求める・余白）。`src/effect/mod.rs` から移した（GDR-DEV-014）

use super::*;
use crate::movie::{Open, Sink};

/// コマ f を描く
pub fn frame(base: &[u8], fx: &dyn Fx, f: usize) -> Vec<u8> {
    let mut buf = base.to_vec();
    fx.draw(&mut buf, f as f64 / FPS);
    buf
}

/// ループの動画を透明で書く（`sway`・`motion`。GDR-ANIM-057）: コマは今のまま描き、絵の画素に重み wt（iw×ih。描く所の縁）を
/// 不透明度として付ける。絵の外（余白・そろえた余り）は透明
pub fn write_masked<S: Sink>(base: &[u8], pl: &Place, fx: &dyn Fx, o: &Opts, threads: usize, wt: &[f64], open: impl Open<S>) -> std::io::Result<S::Out> {
    let (n, _) = o.frames();
    let mut mov = open(pl.fw, pl.fh, n)?;
    let chunk = threads.max(1) * 2;
    let mut f = 0;
    while f < n {
        let ids: Vec<usize> = (f..(f + chunk).min(n)).collect();
        let imgs: Vec<Vec<u8>> = std::thread::scope(|sc| {
            let hs: Vec<_> = ids.iter().map(|&k| sc.spawn(move || masked(&frame(base, fx, k), pl, wt))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for im in &imgs {
            mov.push(im)?;
        }
        f += ids.len();
    }
    mov.finish()
}

/// 画面の RGB に、絵の画素の重みを不透明度として付けた RGBA（重み 0 と絵の外は色も 0）
pub fn masked(rgb: &[u8], pl: &Place, wt: &[f64]) -> Vec<u8> {
    let (ox, oy) = (pl.ox as usize, pl.oy as usize);
    let mut out = vec![0u8; pl.fw * pl.fh * 4];
    for y in 0..pl.ih {
        for x in 0..pl.iw {
            let a = (wt[y * pl.iw + x].clamp(0.0, 1.0) * 255.0).round() as u8;
            let (sx, sy) = (x + ox, y + oy);
            if a == 0 || sx >= pl.fw || sy >= pl.fh {
                continue;
            }
            let (i, o) = ((sy * pl.fw + sx) * 3, (sy * pl.fw + sx) * 4);
            out[o..o + 3].copy_from_slice(&rgb[i..i + 3]);
            out[o + 3] = a;
        }
    }
    out
}

/// 背景を暗くする（GDR-ANIM-018）
pub fn dim(base: &mut [u8], v: f64) {
    if v > 0.0 {
        let k = 1.0 - v.clamp(0.0, 1.0);
        for p in base.iter_mut() {
            *p = (*p as f64 * k).round() as u8;
        }
    }
}

/// ループの動画を書く（コマはスレッドに分けて描く）
pub fn write<S: Sink>(base: &[u8], pl: &Place, fx: &dyn Fx, o: &Opts, threads: usize, open: impl Open<S>) -> std::io::Result<S::Out> {
    let (n, _) = o.frames();
    let mut mov = open(pl.fw, pl.fh, n)?;
    let chunk = threads.max(1) * 2;
    let mut f = 0;
    while f < n {
        let ids: Vec<usize> = (f..(f + chunk).min(n)).collect();
        let ts = |a: usize| (a..(a + chunk).min(n)).map(|k| k as f64 / FPS).collect::<Vec<_>>();
        if f == 0 {
            fx.prepare(&ts(0))?;
        }
        // 描く間に次の組を前もって読む（動画の層。GDR-ANIM-036）
        let (imgs, ready): (Vec<Vec<u8>>, std::io::Result<()>) = std::thread::scope(|sc| {
            let hs: Vec<_> = ids.iter().map(|&k| sc.spawn(move || frame(base, fx, k))).collect();
            let next = f + ids.len();
            let pre = sc.spawn(move || if next < n { fx.prepare(&ts(next)) } else { Ok(()) });
            (hs.into_iter().map(|h| h.join().unwrap()).collect(), pre.join().unwrap())
        });
        ready?;
        for im in &imgs {
            mov.push(im)?;
        }
        f += ids.len();
    }
    mov.finish()
}

/// 透明のコマ（GDR-ANIM-021）: 黒の地に描いた black と白の地に描いた white から RGBA（透明を掛けない色）を求める。
/// 不透明さ A = 1 − min(白 − 黒) / 255・色 = 黒 ÷ A。半透明で重ねる描き方なら、写真 p に「色·A + p·(1 − A)」で重ねると元に戻る
pub fn matte(black: &[u8], white: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(black.len() / 3 * 4);
    for (b, w) in black.chunks(3).zip(white.chunks(3)) {
        let d = (0..3).map(|k| w[k] as i32 - b[k] as i32).min().unwrap().clamp(0, 255);
        let a = 255 - d;
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        for &v in b {
            out.push(((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8);
        }
        out.push(a as u8);
    }
    out
}

/// 透明のコマ f を描く（地は暗くする割合 dim のぶんだけ黒い膜。GDR-ANIM-021）
pub fn frame_alpha(fx: &dyn Fx, len: usize, dim: f64, f: usize) -> Vec<u8> {
    let mut white = vec![255u8; len];
    self::dim(&mut white, dim);
    let black = frame(&vec![0u8; len], fx, f);
    let white = frame(&white, fx, f);
    matte(&black, &white)
}

/// ループの動画を透明で書く（写真は入れない。GDR-ANIM-021）
pub fn write_alpha<S: Sink>(pl: &Place, fx: &dyn Fx, o: &Opts, threads: usize, open: impl Open<S>) -> std::io::Result<S::Out> {
    let (n, _) = o.frames();
    let len = pl.fw * pl.fh * 3;
    let mut mov = open(pl.fw, pl.fh, n)?;
    let chunk = threads.max(1) * 2;
    let mut f = 0;
    while f < n {
        let ids: Vec<usize> = (f..(f + chunk).min(n)).collect();
        let imgs: Vec<Vec<u8>> = std::thread::scope(|sc| {
            let hs: Vec<_> = ids.iter().map(|&k| sc.spawn(move || frame_alpha(fx, len, o.dim, k))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for im in &imgs {
            mov.push(im)?;
        }
        f += ids.len();
    }
    mov.finish()
}

/// 画面のコマ: 絵（w×h）を (ox, oy) に置き、余白を色 m で埋める（透明で書くとき。余白をぼかした絵にしない。GDR-ANIM-024）
pub fn render_margin(scr: &crate::movie::Screen, pic: &[f64], m: [f64; 3], buf: &mut [u8]) {
    let (fw, ox, oy, w, h) = (scr.fw, scr.ox, scr.oy, scr.w, scr.h);
    let to = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    for (i, p) in buf.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let (x, y) = (i % fw, i / fw);
        let c = if x >= ox && x < ox + w && y >= oy && y < oy + h {
            let o = ((y - oy) * w + x - ox) * 3;
            [pic[o], pic[o + 1], pic[o + 2]]
        } else {
            m
        };
        p.copy_from_slice(&c.map(to));
    }
}

/// 透明の動画を、下のものを黒にした fx_black と白にした fx_white の 2 つから書く（砂。GDR-ANIM-024）
pub fn write_matte<S: Sink>(pl: &Place, fx_black: &dyn Fx, fx_white: &dyn Fx, o: &Opts, threads: usize, open: impl Open<S>) -> std::io::Result<S::Out> {
    let (n, _) = o.frames();
    let len = pl.fw * pl.fh * 3;
    let mut mov = open(pl.fw, pl.fh, n)?;
    let chunk = threads.max(1) * 2;
    let mut f = 0;
    while f < n {
        let ids: Vec<usize> = (f..(f + chunk).min(n)).collect();
        let ts = |a: usize| (a..(a + chunk).min(n)).map(|k| k as f64 / FPS).collect::<Vec<_>>();
        let prep = |a: usize| -> std::io::Result<()> {
            fx_black.prepare(&ts(a))?;
            fx_white.prepare(&ts(a))
        };
        if f == 0 {
            prep(0)?;
        }
        let (imgs, ready): (Vec<Vec<u8>>, std::io::Result<()>) = std::thread::scope(|sc| {
            let hs: Vec<_> = ids.iter().map(|&k| sc.spawn(move || matte(&frame(&vec![0u8; len], fx_black, k), &frame(&vec![0u8; len], fx_white, k)))).collect();
            let next = f + ids.len();
            let pre = sc.spawn(move || if next < n { prep(next) } else { Ok(()) });
            (hs.into_iter().map(|h| h.join().unwrap()).collect(), pre.join().unwrap())
        });
        ready?;
        for im in &imgs {
            mov.push(im)?;
        }
        f += ids.len();
    }
    mov.finish()
}
