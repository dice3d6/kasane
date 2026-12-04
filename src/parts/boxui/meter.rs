//! 箱 UI の 1 コマの完成度のメーター（数字の列はコマをまたぐ状態 MeterState を持つ）。`src/parts/boxui.rs` から移した（GDR-DEV-016）

use super::*;

impl Prep<'_> {
    /// 完成度のメーター（数字の列は ms にコマをまたぐ状態を持つ）（`write` の 1 コマから出した。中身は同じ。GDR-DEV-011）
    pub(super) fn draw_meter(&self, inp: &Input, t: f64, tr: f64, ms: &mut MeterState, buf: &mut [f64]) {
        let n = self.n;
        let p = &self.p;
        let slow_mo = &self.slow_mo;
        let dim = self.dim;
        let meter_box = self.meter_box;
        let meter_over = self.meter_over;
        let hyp = self.hyp;
        let glyphs = &self.glyphs;
        let mcol = &self.mcol;
        let mark_gl = &self.mark_gl;
        let areas = &self.areas;
        let area_all = self.area_all;
        let meter_end = self.meter_end;
        let lead = self.lead;
        let mark_idx = &self.mark_idx;
        let MeterState { mut shown, mut budget, mut hold_until, mut trail, mut first_vis } = *ms;
        // 完成度のメーター（GDR-ANIM-028）
        if let (Some(h), Some((mx0, my0, mx1, my1))) = (hyp.filter(|h| h.meter), meter_box) {
            let ma = ((tr - 0.3) / 0.5).clamp(0.0, 1.0).min(((meter_end + 0.3 - tr) / 0.3).clamp(0.0, 1.0));
            if ma > 0.0 {
                let landed: Vec<usize> = (0..n).filter(|&i| t >= p.launch[i] + p.dur[i]).collect();
                let frac = landed.iter().map(|&i| areas[i]).sum::<f64>() / area_all;
                if meter_over {
                    rect(buf, dim, mx0, my0, mx1, my1, [0.0; 3], 0.45 * ma);
                }
                let pad = if meter_over { 8.0 } else { 0.0 };
                let (bx_0, bx_1, by_1) = (mx0 + pad, mx1 - pad, my1 - pad.min(4.0));
                rect(buf, dim, bx_0, by_1 - h.meter_bar, bx_1, by_1, [70.0, 72.0, 80.0], ma);
                rect(buf, dim, bx_0, by_1 - h.meter_bar, bx_0 + (bx_1 - bx_0) * frac.min(1.0), by_1, h.meter_color, ma);
                if let (Some(gl), Some(dg)) = (&glyphs, inp.digit.as_ref().filter(|d| h.meter_digits != Some(false) && !d.glyphs.cell)) {
                    // 数字を並べる（GDR-FIT-016）: 着いた数字を右から詰め、あふれたら左から消す（折り返さない）
                    let tgt = landed.len();
                    if tgt < shown || slow_mo.is_some() {
                        // 動画全体をスローにするときは、メーターは着いた数どおり
                        shown = tgt;
                    } else if tr < hold_until {
                    } else if let Some((e, scroll)) = trail {
                        // 印の桁が左の端で全部切れるまで、1 桁ずつゆっくり流す
                        if first_vis >= e || scroll <= 0.0 {
                            trail = None;
                        } else {
                            budget += 1.0 / FPS;
                            while budget >= scroll && shown < tgt {
                                shown += 1;
                                budget -= scroll;
                            }
                        }
                    } else {
                        let zone = mark_idx.iter().find(|z| z.e > shown).copied().filter(|z| z.step > 0.0);
                        match zone {
                            Some(z) if shown >= z.a => {
                                budget += 1.0 / FPS;
                                while budget >= z.step && shown < tgt.min(z.e) {
                                    shown += 1;
                                    budget -= z.step;
                                }
                                if shown == z.e {
                                    hold_until = tr + z.hold;
                                    budget = 0.0;
                                    trail = Some((z.e, z.scroll));
                                }
                            }
                            z => {
                                let cap = z.map_or(usize::MAX, |z| z.a);
                                shown = tgt.min(cap).min(shown + (h.meter_catch / FPS).ceil() as usize);
                            }
                        }
                    }
                    let mut s = String::new();
                    if dg.order.is_free() {
                        let mut by_t = landed.clone();
                        by_t.sort_by(|&a, &b| (p.launch[a] + p.dur[a]).total_cmp(&(p.launch[b] + p.dur[b])).then(a.cmp(&b)));
                        by_t.truncate(shown);
                        for i in by_t {
                            if let Geom::Glyph { d, .. } = inp.shapes[i].e {
                                s.push((b'0' + d) as char);
                            }
                        }
                    } else {
                        for k in 0..shown {
                            s.push((b'0' + dg.order.seq[k % dg.order.seq.len()]) as char);
                            if k == 0 && dg.meter().point {
                                s.push('.');
                            }
                        }
                    }
                    let room = bx_1 - bx_0;
                    let mut cut = s.len().saturating_sub(400);
                    while cut < s.len() && gl.width(&s[cut..]) > room {
                        cut += 1;
                    }
                    // 左の端に見える最初の文字の、列の添字（円周率は「3.」の小数点の分を引く）
                    first_vis = if dg.meter().point && !dg.order.seq.is_empty() && cut >= 2 { cut - 1 } else { cut };
                    let ty = (by_1 - h.meter_bar - 2.0 - gl.h as f64).max(my0);
                    // 1 文字ずつ: 列の中の位置から小数の桁の番号（円周率は「3.」の後が 1 桁目、ほかは頭が 1 桁目）を出し、印の桁は色を変える
                    let mut x = bx_1 - gl.width(&s[cut..]);
                    for (j, c) in s.char_indices().skip_while(|&(j, _)| j < cut) {
                        // 列の添字（頭の字が整数の部分なら「3.」の小数点の分を引き、頭の字は印にしない）
                        let li = if lead { j.checked_sub(1) } else { Some(j) };
                        let mc = if c == '.' { None } else { li.and_then(|k| mcol.get(&k)) };
                        let g = match mc {
                            Some(mc) => mark_gl.iter().find(|q| q.0 == *mc).map_or(gl, |q| &q.1),
                            None => gl,
                        };
                        let one = c.to_string();
                        g.draw(buf, dim, &one, x, ty, ma);
                        x += gl.width(&one);
                    }
                } else if let Some(gl) = &glyphs {
                    let pct = (frac * 100.0).floor().min(100.0) as usize;
                    let ty = (by_1 - h.meter_bar - 2.0 - gl.h as f64).max(my0);
                    if !h.meter_pct.is_empty() {
                        gl.draw(buf, dim, &meter_text(&h.meter_pct, pct, landed.len(), n), bx_0, ty, ma);
                    }
                    if !h.meter_cnt.is_empty() {
                        let s = meter_text(&h.meter_cnt, pct, landed.len(), n);
                        gl.draw(buf, dim, &s, bx_1 - gl.width(&s), ty, ma);
                    }
                }
            }
        }
        *ms = MeterState { shown, budget, hold_until, trail, first_vis };
    }
}
