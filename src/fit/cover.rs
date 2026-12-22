//! 図形が覆う画素（行ごとの区間と割合・字の図形の輪郭）。`src/fit.rs` から移した（GDR-DEV-013）

use super::*;

impl Target {
    /// 図形が画素を覆う割合を、行ごとに返す（GDR-FIT-005）。画素を縦に SUB 本の線に分け、各線で覆う x の区間を正確に求める。
    /// f(y, 縁の左の始まり, 内側の始まり, 内側の終わり, 縁の右の終わり, 線ごとの区間)。
    /// 内側 [xi0, xi1) はすべての線が覆う（割合 1）。縁 [xa, xi0) と [xi1, xb) の割合は weight で求める
    #[inline]
    pub fn cover_rows<F: FnMut(usize, usize, usize, usize, usize, &[(f64, f64)])>(&self, g: &Geom, f: F) {
        if let Geom::Glyph { e, d } = g {
            self.cover_rows_digit(e, *d, f);
            return;
        }
        self.cover_rows_from(g, 0, f);
    }

    /// 的を、画面の行 top から始まる帯として、図形（字の図形を除く）の覆う割合を返す。f の y は帯の中の行。割合は画面全体の的と同じ
    #[inline]
    fn cover_rows_from<F: FnMut(usize, usize, usize, usize, usize, &[(f64, f64)])>(&self, g: &Geom, top: usize, mut f: F) {
        let prep = Prep::new(g);
        let b = g.bbox();
        let y0 = (b[1].floor() as i64).max(top as i64);
        let y1 = (b[3].ceil() as i64).min((top + self.h) as i64);
        let w = self.w as i64;
        let mut iv = [(0.0f64, 0.0f64); SUB];
        for y in y0..y1 {
            let mut n = 0;
            let (mut lo_min, mut lo_max, mut hi_min, mut hi_max) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
            for (s, yc) in SUB_Y.iter().enumerate() {
                let _ = s;
                if let Some(v) = prep.interval(y as f64 + yc) {
                    iv[n] = v;
                    n += 1;
                    lo_min = lo_min.min(v.0);
                    lo_max = lo_max.max(v.0);
                    hi_min = hi_min.min(v.1);
                    hi_max = hi_max.max(v.1);
                }
            }
            if n == 0 {
                continue;
            }
            let xa = (lo_min.floor() as i64).clamp(0, w);
            let xb = (hi_max.ceil() as i64).clamp(0, w);
            if xa >= xb {
                continue;
            }
            let (mut xi0, mut xi1) = if n == SUB { ((lo_max.ceil() as i64).clamp(xa, xb), (hi_min.floor() as i64).clamp(xa, xb)) } else { (xa, xa) };
            if xi1 < xi0 {
                xi1 = xi0;
            }
            if xi0 == xi1 {
                xi0 = xb;
                xi1 = xb;
            }
            f(y as usize - top, xa as usize, xi0 as usize, xi1 as usize, xb as usize, &iv[..n]);
        }
    }

    /// 数字の覆う割合（GDR-FIT-016）: 1 本の線に区間がいくつもある形。内側の速い道は使わず、全部の画素を weight で数える
    pub(super) fn cover_rows_digit<F: FnMut(usize, usize, usize, usize, usize, &[(f64, f64)])>(&self, e: &Ellipse, d: u8, f: F) {
        self.cover_rows_edges(&self.glyph_edges(e, d), f);
    }

    /// 字の図形の輪郭の辺の列（画面の座標。GDR-FIT-016）
    pub fn glyph_edges(&self, e: &Ellipse, d: u8) -> Vec<(f64, f64, f64, f64)> {
        let dg = self.digit.as_ref().expect("数字の字形の表がありません");
        crate::glyph::edges(&dg.glyphs.g[d as usize], e.x, e.y, e.ry, e.a)
    }

    /// 辺の列（非零の巻き数で囲む所）の覆う割合（字の図形と、形に 2×2 の行列を掛けた図形。GDR-ANIM-047）。
    /// 内側の速い道は使わず、全部の画素を weight で数える
    pub fn cover_rows_edges<F: FnMut(usize, usize, usize, usize, usize, &[(f64, f64)])>(&self, ed: &[(f64, f64, f64, f64)], mut f: F) {
        // 行の範囲は字の辺から取る（文字の格子の字は墨が枠から出ることがある。数字は外接の箱の中なので同じ。GDR-FIT-019）
        let (lo, hi) = ed.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.1).min(q.3), b.max(q.1).max(q.3)));
        if ed.is_empty() {
            return;
        }
        let y0 = (lo.floor() as i64).max(0);
        let y1 = (hi.ceil() as i64).min(self.h as i64);
        let w = self.w as i64;
        let (mut row, mut xs, mut iv) = (Vec::new(), Vec::new(), Vec::new());
        for y in y0..y1 {
            let (ya, yb) = (y as f64, y as f64 + 1.0);
            row.clear();
            row.extend(ed.iter().filter(|q| q.1.min(q.3) <= yb && q.1.max(q.3) >= ya));
            iv.clear();
            for yc in SUB_Y {
                crate::glyph::spans(&row, ya + yc, &mut xs, &mut iv);
            }
            if iv.is_empty() {
                continue;
            }
            let lo = iv.iter().map(|v| v.0).fold(f64::INFINITY, f64::min);
            let hi = iv.iter().map(|v| v.1).fold(f64::NEG_INFINITY, f64::max);
            let xa = (lo.floor() as i64).clamp(0, w);
            let xb = (hi.ceil() as i64).clamp(0, w);
            if xa >= xb {
                continue;
            }
            f(y as usize, xa as usize, xb as usize, xb as usize, xb as usize, &iv);
        }
    }

    /// 図形が覆う画素と割合（w > 0・描いてよい画素だけ）。f(添字（RGB の先頭）, w)
    pub fn cover<F: FnMut(usize, f64)>(&self, g: &Geom, f: F) {
        self.cover_rows(g, self.pixels(f));
    }

    /// 的を、画面の行 top から始まる帯として、図形（字の図形を除く）を不透明度 al で重ねる
    pub fn apply_strip(&self, cur: &mut [f64], top: usize, s: &Shape, al: f64) {
        self.cover_rows_from(
            &s.e,
            top,
            self.pixels(|i, w| {
                for q in 0..3 {
                    cur[i + q] += al * w * (s.color[q] - cur[i + q]);
                }
            }),
        );
    }

    /// 行ごとの区間を、描いてよい画素ごとの割合（w > 0）にほどく
    #[inline]
    fn pixels<F: FnMut(usize, f64)>(&self, mut f: F) -> impl FnMut(usize, usize, usize, usize, usize, &[(f64, f64)]) {
        move |y, xa, xi0, xi1, xb, iv| {
            let row = y * self.w;
            for x in xa..xb {
                let wt = if x >= xi0 && x < xi1 { 1.0 } else { weight(iv, x) };
                if wt > 0.0 && self.mask[row + x] {
                    f((row + x) * 3, wt);
                }
            }
        }
    }
}
