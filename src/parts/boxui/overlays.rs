//! 箱 UI の 1 コマに重ねる物（題・集中線・大きな文字・完成形・完成形の文字・閃光・画面の揺れ）。`src/parts/boxui.rs` から移した（GDR-DEV-016）

use super::*;

impl Prep<'_> {
    /// 重ねる物: 題・集中線・大きな文字・完成形・完成形の文字・閃光・画面の揺れ（`write` の 1 コマから出した。中身は同じ。GDR-DEV-011）
    pub(super) fn draw_overlays(&self, inp: &Input, t: f64, tr: f64, shk: (f64, f64), buf: &mut [f64]) {
        let w = self.w;
        let h = self.h;
        let p = &self.p;
        let dim = self.dim;
        let pw = self.pw;
        let ph = self.ph;
        let ox = self.ox;
        let oy = self.oy;
        let by0 = self.by0;
        let by1 = self.by1;
        let tx = self.tx;
        let txw = self.txw;
        let sw = self.sw;
        let sh = self.sh;
        let bigs = &self.bigs;
        let titles = &self.titles;
        let hyp = self.hyp;
        let cs = self.cs;
        let ce = self.ce;
        let ftext = &self.ftext;
        let fin_src = &self.fin_src;
        let finale = &self.finale;
        let t_full = self.t_full;
        let hy = self.hy;
        // 題: 0.3〜0.8 秒で現れ、しめの間の 0.5 秒前から消える（GDR-ANIM-015）
        if !titles.is_empty() {
            let fa = ((t - 0.3) / 0.5).clamp(0.0, 1.0).min(((p.t_gap - t) / 0.5).clamp(0.0, 1.0));
            if fa > 0.0 {
                for (o, x, y, tw2) in titles.iter() {
                    blit(buf, dim, o, *tw2, *x as f64, *y as f64, fa);
                }
            }
        }
        // 正解前の集中線（画面の外から絵の真ん中へ。GDR-ANIM-028）
        if let Some(h) = hyp.filter(|h| h.charge > 0.0 && h.charge_lines > 0)
            && tr >= cs
            && tr < ce + 0.15
        {
            let la = (0.35 * h.charge).min(1.0) * ((tr - cs) / 0.3).clamp(0.0, 1.0) * ((ce + 0.15 - tr) / 0.15).clamp(0.0, 1.0);
            let (pcx, pcy) = (ox + pw / 2.0, oy + ph / 2.0);
            let (rout, rin0) = ((sw as f64).hypot(sh as f64), 0.5 * pw.hypot(ph) / 2.0);
            for j in 0..h.charge_lines {
                let a = 2.0 * PI * (j as f64 + 0.5 * rnd(j, 31)) / h.charge_lines as f64 + 2.0 * PI * h.charge_spin * (tr - cs);
                let rin = rin0 * (1.0 + 0.5 * rnd(j, 32));
                let (ca, sa) = (a.cos(), a.sin());
                let wd = h.charge_width * (0.6 + 0.8 * rnd(j, 33)) * 2.0;
                let tri = [(pcx + ca * rin, pcy + sa * rin), (pcx + ca * rout - sa * wd, pcy + sa * rout + ca * wd), (pcx + ca * rout + sa * wd, pcy + sa * rout - ca * wd)];
                fill(buf, dim, &tri, h.charge_color, la, None, 1.0);
            }
        }
        // 大きな文字（しめの間・完成形）
        let spans = [(p.t_gap, p.t_sc + 0.5), (p.t_sc + SCATTER * 0.6, p.end + inp.extra + 1.0)];
        for (k, &(a0, a1)) in spans.iter().enumerate() {
            if let Some(Some(o)) = bigs.get(k)
                && t >= a0
                && t <= a1
            {
                let fa = ((t - a0) / 0.25).min((a1 - t) / 0.25).clamp(0.0, 1.0);
                let y0 = (((by0 + by1) / 2.0) as usize - BH / 2) as f64;
                match hyp.filter(|h| k == 0 && h.charge_pulses > 0 && h.charge_pulse_size > 0.0) {
                    // しめの間の文字が脈打つ（GDR-ANIM-028）
                    Some(h) => {
                        let u = ((tr - cs) / (ce - cs).max(1e-6)).clamp(0.0, 1.0);
                        let kk = 1.0 + h.charge_pulse_size * (PI * h.charge_pulses as f64 * u).sin().powi(2);
                        blit_scaled(buf, dim, o, txw, tx + txw as f64 / 2.0, y0 + BH as f64 / 2.0, kk, fa);
                    }
                    None => blit(buf, dim, o, txw, tx, y0, fa),
                }
            }
        }
        // 完成形: 写真が絵の場所から画面いっぱいへ広がり、背景はぼかした写真へ移る（GDR-ANIM-011）
        if let Some((bg, (fx, fy, fw, fh))) = &finale
            && t > t_full
        {
            let u = ease(((t - t_full) / ZOOM).clamp(0.0, 1.0));
            let (rx, ry) = (ox + (fx - ox) * u, oy + (fy - oy) * u);
            let (rw, rh) = (pw + (fw - pw) * u, ph + (fh - ph) * u);
            for y in 0..sh {
                for x in 0..sw {
                    let o = (y * sw + x) * 3;
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    if px >= rx && px < rx + rw && py >= ry && py < ry + rh {
                        let mut c = crate::raster::bilinear(inp.photo, inp.w, inp.h, (px - rx) / rw * w - 0.5, (py - ry) / rh * h - 0.5);
                        // 元の解像度の絵へ、広がる進み具合で移る（u = 0 は今と同じ。レビュー A-1）
                        if let Some((rp, tw, th, _)) = &fin_src {
                            let d = crate::raster::bilinear(rp, *tw, *th, (px - rx) / rw * *tw as f64 - 0.5, (py - ry) / rh * *th as f64 - 0.5);
                            for k in 0..3 {
                                c[k] = c[k] * (1.0 - u) + d[k] * u;
                            }
                        }
                        buf[o..o + 3].copy_from_slice(&c);
                    } else {
                        for k in 0..3 {
                            buf[o + k] = buf[o + k] * (1.0 - u) + bg[o + k] * u;
                        }
                    }
                }
            }
        }
        // 完成形に重ねる文字（GDR-ANIM-030）: 段ごとに帯と文字。現れてから脈打つ
        if let Some(ft) = &inp.finale_text {
            for (o, y, hh, t0, r) in ftext.iter() {
                let e = tr - t0;
                if e < 0.0 {
                    continue;
                }
                let a = if ft.fade > 0.0 { (e / ft.fade).min(1.0) } else { 1.0 };
                if r.band > 0.0 {
                    rect(buf, dim, 0.0, *y, sw as f64, y + hh, r.band_color, r.band * a);
                }
                let k = 1.0 + r.pulse * (PI * ft.pulse_speed * e).sin().powi(2);
                blit_scaled(buf, dim, o, sw, sw as f64 / 2.0, y + hh / 2.0, k, a);
            }
        }
        // 答えの閃光（GDR-ANIM-028）
        if let Some(h) = hyp.filter(|h| h.flash > 0.0 && h.flash_time > 0.0)
            && (0.0..h.flash_time).contains(&(tr - ce))
        {
            rect(buf, dim, 0.0, 0.0, sw as f64, sh as f64, h.flash_color, (0.45 * h.flash).min(1.0) * (1.0 - (tr - ce) / h.flash_time));
        }
        // 揺れ（画面全体。GDR-ANIM-028）
        if hy.is_some_and(|h| !h.shake_picture) {
            shift(buf, dim, (0.0, 0.0, sw as f64, sh as f64), shk.0, shk.1, PAGE);
        }
    }
}
