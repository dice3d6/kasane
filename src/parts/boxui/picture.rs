//! 箱 UI の 1 コマの絵の層（地・下地・図形・縁の光・描かない画素・寄り・絵の揺れ）。`src/parts/boxui.rs` から移した（GDR-DEV-016）

use super::*;

impl Prep<'_> {
    /// 絵: 地・下地・図形（はじける・はじけない・着いた図形と雪崩）・縁の光・描かない画素・寄り・絵の揺れ（`write` の 1 コマから出した。中身は同じ。GDR-DEV-011）
    pub(super) fn draw_picture(&self, inp: &Input, t: f64, tr: f64, gk: f64, shk: (f64, f64), buf: &mut [f64], bg: &mut Vec<f64>) {
        let n = self.n;
        let grp = &self.grp;
        let w = self.w;
        let h = self.h;
        let p = &self.p;
        let dim = self.dim;
        let sc = self.sc;
        let ox = self.ox;
        let oy = self.oy;
        let sw = self.sw;
        let clip = self.clip;
        let geo = &self.geo;
        let hyp = self.hyp;
        let cs = self.cs;
        let ce = self.ce;
        let pwi = self.pwi;
        let phi = self.phi;
        let photo = &self.photo;
        let hide = &self.hide;
        let al = self.al;
        let hy = self.hy;
        let land_r = &self.land_r;
        let col = |i: usize| inp.shapes[i].color;
        let to_screen = |i: usize, px: f64, py: f64, ang: f64, scale: f64| self.to_screen(i, px, py, ang, scale);
        let popk = |i: usize| self.popk(i, tr);
        // 絵: 下地と、着いた図形を描いた順に重ねる
        let ba = ((t - 0.2) / 0.7).clamp(0.0, 1.0);
        let su = ((t - p.t_sc) / SCATTER).clamp(0.0, 1.0);
        rect(buf, dim, clip.0, clip.1, clip.2, clip.3, inp.base, ba);
        // 開始時の下地（GDR-FIT-025）: 今の地と下地の絵を背景の濃さで混ぜる（図形はその上に重ねる）。描いてはいけない所もこの地に戻す
        // 残す形は描く場所の中をいつも下地の絵にし、余白だけを消す
        if let Some(g) = inp.ground.as_ref().filter(|g| g.keep) {
            g.paste_inside(buf, sw, clip);
        }
        if let Some(g) = inp.ground.as_ref().filter(|_| gk > 0.0) {
            for (o, x) in buf.iter_mut().zip(&g.px) {
                *o = x * gk + *o * (1.0 - gk);
            }
        }
        if inp.ground.is_some() {
            bg.clear();
            bg.extend_from_slice(buf);
        }
        if su > 0.0 && !inp.burst {
            // はじけない: 描き終えた絵と写真を 1 枚ずつとして混ぜる（図形は動かない。時刻は同じ。GDR-ANIM-022）
            for i in 0..n {
                let (c, _, _) = &geo[i];
                let pts = to_screen(i, ox + c.0 * sc, oy + c.1 * sc, 0.0, sc);
                fill_shape(buf, dim, &pts, col(i), al, Some(clip), 0.0);
            }
            for y in 0..phi {
                for x in 0..pwi {
                    let o = ((oy as usize + y) * sw + ox as usize + x) * 3;
                    for c in 0..3 {
                        buf[o + c] = buf[o + c] * (1.0 - su) + photo[(y * pwi + x) * 3 + c] * su;
                    }
                }
            }
        } else if su > 0.0 {
            // はじける: 下は下地から写真へ混ぜ、図形を外へずらしながら薄くする
            for y in 0..phi {
                for x in 0..pwi {
                    let o = ((oy as usize + y) * sw + ox as usize + x) * 3;
                    for c in 0..3 {
                        let b = if inp.ground.is_some() { bg[o + c] } else { inp.base[c] };
                        buf[o + c] = b * (1.0 - su) + photo[(y * pwi + x) * 3 + c] * su;
                    }
                }
            }
            if su < 1.0 {
                let e = su * su;
                let (ccx, ccy) = (w / 2.0, h / 2.0);
                for i in 0..n {
                    let (c, _, _) = &geo[i];
                    let (mut ddx, mut ddy) = (c.0 - ccx, c.1 - ccy);
                    let l = (ddx * ddx + ddy * ddy).sqrt().max(1e-6);
                    ddx /= l;
                    ddy /= l;
                    let dist = 0.6 * h * (0.4 + 0.6 * rnd(i, 7)) * e;
                    let ang = 0.6 * (rnd(i, 8) - 0.5) * 2.0 * e;
                    let pts = to_screen(i, ox + (c.0 + ddx * dist) * sc, oy + (c.1 + ddy * dist) * sc, ang, sc);
                    fill_shape(buf, dim, &pts, col(i), al * (1.0 - su), Some(clip), 0.0);
                }
            }
        } else {
            for i in 0..n {
                let (c, _, _) = &geo[i];
                if p.aval[i] {
                    // 雪崩: 少し大きく薄い状態から収まる（描いた順の位置で。GDR-ANIM-008）
                    if t >= p.launch[i] {
                        let u = ((t - p.launch[i]) / p.dur[i]).clamp(0.0, 1.0);
                        let e = ease_out(u);
                        let pts = to_screen(i, ox + c.0 * sc, oy + c.1 * sc, 0.0, sc * (1.25 - 0.25 * e) * popk(i));
                        fill_shape(buf, dim, &pts, col(i), al * e, Some(clip), 0.0);
                    }
                } else if t >= p.launch[i] + p.dur[i] {
                    let pts = to_screen(i, ox + c.0 * sc, oy + c.1 * sc, 0.0, sc * popk(i));
                    fill_shape(buf, dim, &pts, col(i), al, Some(clip), 0.0);
                }
            }
            // 着いた図形の縁の光: 全部の図形を描いた後にまとめて（後の図形に隠れない。GDR-ANIM-028）
            if let Some(h) = hy.filter(|h| h.glow > 0.0 && h.glow_time > 0.0) {
                for i in 0..n {
                    let e = tr - land_r[i];
                    if Hype::upto(grp[i], h.glow_to) && (0.0..h.glow_time).contains(&e) {
                        let (c, _, _) = &geo[i];
                        let pts = to_screen(i, ox + c.0 * sc, oy + c.1 * sc, 0.0, sc * popk(i));
                        fill_shape(buf, dim, &pts, h.glow_color, (0.35 * h.glow * (1.0 - e / h.glow_time)).min(1.0), Some(clip), 0.0);
                    }
                }
            }
        }
        // 範囲・透明の外は描かない（画面の地の色）
        if let Some(hd) = &hide {
            for (q, &hh) in hd.iter().enumerate() {
                if hh && su < 1.0 {
                    let o = ((oy as usize + q / pwi) * sw + ox as usize + q % pwi) * 3;
                    if inp.ground.is_some() {
                        buf[o..o + 3].copy_from_slice(&bg[o..o + 3]);
                    } else {
                        buf[o..o + 3].copy_from_slice(&PAGE);
                    }
                }
            }
        }
        // 正解前の寄り（絵の場所の中。GDR-ANIM-028）
        if let Some(h) = hyp.filter(|h| h.charge_zoom > 0.0) {
            let z = if tr < cs {
                1.0
            } else if tr < ce {
                1.0 + h.charge_zoom * ease((tr - cs) / (ce - cs).max(1e-6))
            } else if h.charge_zoom_back > 0.0 {
                1.0 + h.charge_zoom * (1.0 - ease((tr - ce) / h.charge_zoom_back))
            } else {
                1.0
            };
            zoom(buf, dim, clip, z);
        }
        // 揺れ（絵だけ。GDR-ANIM-028）
        if hy.is_some_and(|h| h.shake_picture) {
            shift(buf, dim, clip, shk.0, shk.1, PAGE);
        }
    }
}
