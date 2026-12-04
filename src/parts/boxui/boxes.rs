//! 箱 UI の 1 コマの箱の層（箱・ラベル・札と箱の縁の光）と、箱から飛ぶ図形。`src/parts/boxui.rs` から移した（GDR-DEV-016）

use super::*;

impl Prep<'_> {
    /// 箱（横に滑って入れ替わる）・ラベル・段の区切り・箱の中の部品・札と箱の縁の光（`write` の 1 コマから出した。中身は同じ。GDR-DEV-011）
    pub(super) fn draw_boxes(&self, inp: &Input, t: f64, tr: f64, buf: &mut [f64]) {
        let p = &self.p;
        let dim = self.dim;
        let ly = self.ly;
        let bx0 = self.bx0;
        let by0 = self.by0;
        let bx1 = self.bx1;
        let by1 = self.by1;
        let tx = self.tx;
        let txw = self.txw;
        let sw = self.sw;
        let sh = self.sh;
        let th = self.th;
        let geo = &self.geo;
        let boxc = &self.boxc;
        let cell = &self.cell;
        let fitk = &self.fitk;
        let labels = &self.labels;
        let av_labels = &self.av_labels;
        let hyp = self.hyp;
        let ranks = &self.ranks;
        let rank_ev = &self.rank_ev;
        let col = |i: usize| inp.shapes[i].color;
        let in_box = |g: usize| self.p.in_box(g);
        let to_screen = |i: usize, px: f64, py: f64, ang: f64, scale: f64| self.to_screen(i, px, py, ang, scale);
        // 箱（横に滑って入れ替わる）とラベル
        for g in 0..G {
            if p.members[g].is_empty() || p.box_in[g].is_nan() {
                continue;
            }
            // 縦長は右から入って左へ、横長は下から入って上へ抜ける（GDR-ANIM-010）
            let span = if inp.landscape { sh } else { sw } as f64;
            let d = if t < p.box_in[g] {
                continue;
            } else if t < p.box_in[g] + SLIDE {
                span * (1.0 - ease_out((t - p.box_in[g]) / SLIDE))
            } else if t < p.box_out[g] {
                0.0
            } else if t < p.box_out[g] + SLIDE {
                -span * ease((t - p.box_out[g]) / SLIDE)
            } else {
                continue;
            };
            let (dx, dy) = if inp.landscape { (0.0, d) } else { (d, 0.0) };
            let bcol = BOXES[boxc[g]].1;
            rect(buf, dim, bx0 + dx, by0 + dy, bx1 + dx, by1 + dy, bcol, 1.0);
            // ラベル: 雪崩の間は、後ろの箱の席の文言を区間を等分して順に（GDR-ANIM-008）
            // ラベル: まとめた箱は、始まった雪崩のうち最後の段の席（入りのときは最初の段の席。GDR-ANIM-008）
            let lab = match &p.av {
                Some(av) if av.g == g => {
                    let j = av.tiers.iter().rposition(|&(_, ws)| t >= ws).unwrap_or(0);
                    av_labels.get(j).and_then(|o| o.as_ref())
                }
                _ => labels.get(g).and_then(|o| o.as_ref()),
            };
            if let Some(lab) = lab {
                rect(buf, dim, bx0 + dx, ly + dy, bx1 + dx, ly + LH as f64 + dy, bcol, 1.0);
                blit(buf, dim, lab, txw, tx + dx, (ly as usize) as f64 + dy, 1.0);
            }
            // 段の区切りの細い線（まとめた箱）
            if let Some(av) = p.av.as_ref().filter(|av| av.g == g) {
                for j in 1..av.tiers.len() {
                    let y = by0 + dy + 8.0 + th * j as f64 / av.tiers.len() as f64;
                    rect(buf, dim, bx0 + dx + 8.0, y - 0.75, bx1 + dx - 8.0, y + 0.75, if lum(bcol) > 128.0 { [120.0; 3] } else { [150.0; 3] }, 0.6);
                }
            }
            for &i in &in_box(g) {
                if t >= p.launch[i] {
                    continue;
                }
                let pop = 1.0 + 0.3 * (1.0 - ((p.launch[i] - t) / 0.4).clamp(0.0, 1.0));
                let (cx, cy) = (bx0 + cell[i].0 + dx, by0 + cell[i].1 + dy);
                // 箱の色に近い部品には、明るさの逆のふちを付ける
                if cdist(col(i), bcol) < 120.0 {
                    let k = 1.0 + 2.0 / (geo[i].2 * fitk[i] * pop).max(1.0);
                    let edge = if lum(col(i)) < 128.0 { [245.0, 245.0, 245.0] } else { [20.0, 20.0, 24.0] };
                    fill_shape(buf, dim, &to_screen(i, cx, cy, 0.0, fitk[i] * pop * k), edge, 1.0, None, 1.0);
                }
                fill_shape(buf, dim, &to_screen(i, cx, cy, 0.0, fitk[i] * pop), col(i), 1.0, None, 1.0);
            }
            // ランクの札と箱の縁の光（GDR-ANIM-028）
            if let Some(h) = hyp {
                for &(_, gg, ev) in rank_ev.iter().filter(|e| e.0 == g) {
                    let e = tr - ev;
                    if e < 0.0 {
                        continue;
                    }
                    let k = seat(gg);
                    let ea = (0.8 * h.rank_edge * (1.0 - e / (h.rank_time + 0.6))).clamp(0.0, 1.0);
                    if ea > 0.0 {
                        let th = 5.0;
                        let (x0, y0, x1, y1) = (bx0 + dx - th, by0 + dy - th, bx1 + dx + th, by1 + dy + th);
                        let rb = Hype::upto(gg, h.rainbow_to);
                        let side = |j: usize| if rb { rainbow(tr * h.rainbow_speed + j as f64 * 0.25) } else { h.rank_edge_color };
                        rect(buf, dim, x0, y0, x1, y0 + th, side(0), ea);
                        rect(buf, dim, x1 - th, y0, x1, y1, side(1), ea);
                        rect(buf, dim, x0, y1 - th, x1, y1, side(2), ea);
                        rect(buf, dim, x0, y0, x0 + th, y1, side(3), ea);
                    }
                    if let Some(Some((o, ow))) = ranks.get(k) {
                        let u = if h.rank_time > 0.0 { (e / h.rank_time).min(1.0) } else { 1.0 };
                        let ra = (1.0 - (e - h.rank_time) / 0.4).clamp(0.0, 1.0);
                        if ra > 0.0 {
                            blit_scaled(buf, dim, o, *ow, (bx0 + bx1) / 2.0 + dx, (by0 + by1) / 2.0 + dy, 1.0 - 0.5 * ease_out(u), ra);
                        }
                    }
                }
            }
        }
    }

    /// 飛んでいる図形（描いた順）（`write` の 1 コマから出した。中身は同じ。GDR-DEV-011）
    pub(super) fn draw_flying(&self, inp: &Input, t: f64, buf: &mut [f64]) {
        let n = self.n;
        let grp = &self.grp;
        let p = &self.p;
        let dim = self.dim;
        let sc = self.sc;
        let ox = self.ox;
        let oy = self.oy;
        let bx0 = self.bx0;
        let by0 = self.by0;
        let clip = self.clip;
        let geo = &self.geo;
        let cell = &self.cell;
        let fitk = &self.fitk;
        let al = self.al;
        let hy = self.hy;
        let col = |i: usize| inp.shapes[i].color;
        let to_screen = |i: usize, px: f64, py: f64, ang: f64, scale: f64| self.to_screen(i, px, py, ang, scale);
        // 飛んでいる図形（描いた順）。箱と飛び始めは不透明、着くにつれて作風の不透明度へ
        for i in 0..n {
            if p.aval[i] || t < p.launch[i] || t >= p.launch[i] + p.dur[i] {
                continue;
            }
            let (c, _, _) = &geo[i];
            // 逆向きは、ゆっくり離れて加速して箱に飛び込む（逆の時刻で見て。GDR-ANIM-014）
            let u = (t - p.launch[i]) / p.dur[i];
            let mut e = if inp.reverse { 1.0 - (1.0 - u) * (1.0 - u) } else { ease(u) };
            // 着く直前の溜め: 早めに直前の姿まで来て止まり、元の時刻にはまる（GDR-ANIM-028）
            let mut sc_end = sc;
            if let Some(h) = hy.filter(|h| h.hold > 0.0 && Hype::upto(grp[i], h.hold_to)) {
                let hd = h.hold.min(h.hold_max * p.dur[i]);
                if hd > 0.0 {
                    let uu = ((t - p.launch[i]) / (p.dur[i] - hd)).min(1.0);
                    e = ease(uu) * (1.0 - h.hold_near);
                    // 直前の姿（e = 1 − hold-near）で大きさがちょうど sc × hold-scale になるように
                    sc_end = fitk[i] + (sc * h.hold_scale - fitk[i]) / (1.0 - h.hold_near).max(1e-6);
                }
            }
            let (sx, sy) = (bx0 + cell[i].0, by0 + cell[i].1);
            let (ex, ey) = (ox + c.0 * sc, oy + c.1 * sc);
            let (mx, mut my) = ((sx + ex) / 2.0 + (rnd(i, 1) - 0.5) * 200.0, sy.min(ey) - 100.0 - rnd(i, 2) * 120.0);
            if inp.landscape {
                // 横長は画面の上の外を通らないように（レビュー A-3）
                my = my.max(10.0);
            }
            let u = 1.0 - e;
            let (px, py) = (u * u * sx + 2.0 * u * e * mx + e * e * ex, u * u * sy + 2.0 * u * e * my + e * e * ey);
            let scale = fitk[i] + (sc_end - fitk[i]) * e;
            let ang = (1.0 - e) * (rnd(i, 3) - 0.5) * 2.0 * PI;
            fill_shape(buf, dim, &to_screen(i, px, py, ang, scale), col(i), 1.0 + (al - 1.0) * e, Some(clip), 1.0 - e);
        }
    }
}
