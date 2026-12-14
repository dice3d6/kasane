//! 評価と色（置いたときの誤差の変化と最小二乗の色・置く・誤差の大きさ）。`src/fit.rs` から移した（GDR-DEV-013）

use super::*;

impl Target {
    /// 図形の色と Δ を、覆われた割合で重みを付けた 7 つの和から式で求める（GDR-FIT-005 §4.1）。
    /// 桁落ちを減らすため、t と c から 128 を引いてから和を取る（Δ は平行移動で変わらない）
    pub fn eval(&self, cur: &[f64], e: Geom) -> Shape {
        self.eval_with(cur, e, None)
    }

    /// 色を与えたときは、その色で Δ を求める（書き出す桁に丸めた色。GDR-FIT-005 の B-1）
    pub(super) fn eval_with(&self, cur: &[f64], e: Geom, fixed: Option<[f64; 3]>) -> Shape {
        self.eval_cov(cur, e, fixed).0
    }

    /// `eval_with` と、覆う割合の 2 乗の和（0 なら描いてよい画素を 1 つも覆わない。GDR-FIT-026 のレビュー A-1）
    pub(super) fn eval_cov(&self, cur: &[f64], e: Geom, fixed: Option<[f64; 3]>) -> (Shape, f64) {
        const O: f64 = 128.0;
        let al = self.params.alpha;
        // Σw·t・Σw·c・Σw·t·c・Σw·c²・Σw²·c・Σw²·c²（色ごと）と Σw²
        let (mut swt, mut swc, mut swtc, mut swcc, mut sw2c, mut sw2cc) = ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3]);
        let mut sw2 = 0.0;
        self.cover_rows(&e, |y, xa, xi0, xi1, xb, iv| {
            let row = y * self.w;
            // 内側（割合 1）は局所の変数で速く足す
            let (mut a, mut b, mut ab, mut bb) = ([0.0f64; 3], [0.0f64; 3], [0.0f64; 3], [0.0f64; 3]);
            let mut cnt = 0usize;
            {
                let (m, tp, cp) = (&self.mask[row + xi0..row + xi1], &self.px[(row + xi0) * 3..(row + xi1) * 3], &cur[(row + xi0) * 3..(row + xi1) * 3]);
                for (j, &ok) in m.iter().enumerate() {
                    if !ok {
                        continue;
                    }
                    for k in 0..3 {
                        let t = tp[j * 3 + k] - O;
                        let c = cp[j * 3 + k] - O;
                        a[k] += t;
                        b[k] += c;
                        ab[k] += t * c;
                        bb[k] += c * c;
                    }
                    cnt += 1;
                }
            }
            for k in 0..3 {
                swt[k] += a[k];
                swc[k] += b[k];
                swtc[k] += ab[k];
                swcc[k] += bb[k];
                sw2c[k] += b[k];
                sw2cc[k] += bb[k];
            }
            sw2 += cnt as f64;
            // 縁は割合で重みを付ける
            for x in (xa..xi0).chain(xi1..xb) {
                let i = row + x;
                if !self.mask[i] {
                    continue;
                }
                let w = weight(iv, x);
                if w <= 0.0 {
                    continue;
                }
                let w2 = w * w;
                for k in 0..3 {
                    let t = self.px[i * 3 + k] - O;
                    let c = cur[i * 3 + k] - O;
                    swt[k] += w * t;
                    swc[k] += w * c;
                    swtc[k] += w * t * c;
                    swcc[k] += w * c * c;
                    sw2c[k] += w2 * c;
                    sw2cc[k] += w2 * c * c;
                }
                sw2 += w2;
            }
        });
        if sw2 == 0.0 {
            return (Shape { e, color: [0.0; 3], delta: 0.0 }, 0.0);
        }
        // 色: 与えた色 / パレットの中で切り詰めない最適な色にいちばん近い色（Δ が最小。GDR-FIT-007）/ 最適な色
        let free: [f64; 3] = [0, 1, 2].map(|k| (swt[k] - swc[k] + al * sw2c[k]) / (al * sw2) + O);
        let chosen = match fixed {
            Some(f) => f,
            None if !self.palette.is_empty() => crate::palette::nearest(&self.palette, &free),
            None => free.map(|v| v.clamp(0.0, 255.0)),
        };
        let mut color = [0.0; 3];
        let mut d = 0.0;
        for k in 0..3 {
            let swa = swt[k] - swc[k];
            let col = chosen[k];
            color[k] = col;
            let cc = col - O;
            let swac = swtc[k] - swcc[k];
            d += 2.0 * al * (swac - cc * swa) + al * al * (sw2cc[k] - 2.0 * cc * sw2c[k] + cc * cc * sw2);
        }
        (Shape { e, color, delta: d }, sw2)
    }

    /// 数字の格子の字（GDR-FIT-018）: 中心 (x, y)・大きさ s・まっすぐの字 d の色と Δ（書き出す桁に丸めた色）。
    /// 形は 0.1 単位にそろえてあること。`digit_geom` の下限・上限は通さない（字がマスからはみ出さない）
    pub fn digit_fixed(&self, cur: &[f64], x: f64, y: f64, s: f64, d: u8) -> Shape {
        let dg = self.digit.as_ref().expect("数字の字形の表がありません");
        let e = Geom::Glyph { e: Ellipse { x, y, rx: s * dg.glyphs.g[d as usize].hw, ry: s, a: 0.0 }, d };
        let free = self.eval(cur, e);
        self.eval_with(cur, e, Some(free.color.map(|c| c.round().clamp(0.0, 255.0))))
    }

    /// 文のブロックの字（GDR-FIT-027）: 中心 (x, y)・大きさ s・まっすぐの字 d を、色の決め方 color で。
    /// 描いてよい画素を 1 つも覆わなければ None。形は 0.1 単位にそろえてあること
    pub fn block_glyph(&self, cur: &[f64], x: f64, y: f64, s: f64, d: u8, color: crate::digit::TextColor) -> Option<Shape> {
        let dg = self.digit.as_ref().expect("数字の字形の表がありません");
        let e = Geom::Glyph { e: Ellipse { x, y, rx: s * dg.glyphs.g[d as usize].hw, ry: s, a: 0.0 }, d };
        let (free, sw2) = self.eval_cov(cur, e, None);
        if sw2 == 0.0 {
            return None;
        }
        let c = match color {
            crate::digit::TextColor::Fit => free.color,
            crate::digit::TextColor::Rgb(c) => c,
            crate::digit::TextColor::Contrast { k, pivot } => {
                // 字が覆う所の今の絵の平均 b を基準に、見える色 v を明暗の反対へ寄せ、不透明度で割り戻す（レビュー A-5）
                let (mut b, mut wsum) = ([0.0f64; 3], 0.0);
                self.cover(&e, |i, w| {
                    for q in 0..3 {
                        b[q] += w * cur[i + q];
                    }
                    wsum += w;
                });
                let b = b.map(|v| v / wsum.max(1e-9));
                contrast_color(b, k, pivot, self.params.alpha)
            }
        };
        let c = if self.palette.is_empty() { c } else { crate::palette::nearest(&self.palette, &c) };
        Some(self.eval_with(cur, e, Some(c.map(|v| v.round().clamp(0.0, 255.0)))))
    }

    pub fn apply(&self, cur: &mut [f64], s: &Shape) {
        self.apply_alpha(cur, s, self.params.alpha);
    }

    /// 不透明度を与えて重ねる（クイズの飛び散る演出。探索では使わない）
    pub fn apply_alpha(&self, cur: &mut [f64], s: &Shape, al: f64) {
        let mut v = Vec::new();
        self.cover(&s.e, |i, w| v.push((i, w)));
        for (i, w) in v {
            for q in 0..3 {
                cur[i + q] += al * w * (s.color[q] - cur[i + q]);
            }
        }
    }

    /// 辺の列で囲む所を、色 color・透明度 al で重ねる（GDR-ANIM-047）
    pub fn apply_edges_alpha(&self, cur: &mut [f64], ed: &[(f64, f64, f64, f64)], color: [f64; 3], al: f64) {
        self.cover_rows_edges(ed, |y, xa, _, _, xb, iv| {
            let row = y * self.w;
            for x in xa..xb {
                let w = super::weight(iv, x);
                if w > 0.0 && self.mask[row + x] {
                    let i = (row + x) * 3;
                    for q in 0..3 {
                        cur[i + q] += al * w * (color[q] - cur[i + q]);
                    }
                }
            }
        });
    }

    /// 描いてよい画素の差（3 色）の最大
    pub fn max_diff(&self, cur: &[f64]) -> f64 {
        (0..self.w * self.h).filter(|&i| self.mask[i]).flat_map(|i| (0..3).map(move |k| i * 3 + k)).map(|j| (cur[j] - self.px[j]).abs()).fold(0.0, f64::max)
    }

    /// 描いてよい画素での RMSE
    pub fn rmse(&self, cur: &[f64]) -> f64 {
        let (mut e2, mut n) = (0.0, 0.0);
        for i in 0..self.w * self.h {
            if self.mask[i] {
                for q in 0..3 {
                    let d = cur[i * 3 + q] - self.px[i * 3 + q];
                    e2 += d * d;
                }
                n += 3.0;
            }
        }
        if n == 0.0 { 0.0 } else { (e2 / n).sqrt() }
    }
}

/// 明暗の差を付ける色（GDR-FIT-027）: 下の色 b の明るさが pivot 以上なら見える色を b·(1 − k) へ、未満なら b + (255 − b)·k へ寄せ、
/// 不透明度 al で重ねたときにその色に見える色 b + (v − b) ÷ al を 0〜255 に切る
pub fn contrast_color(b: [f64; 3], k: f64, pivot: f64, al: f64) -> [f64; 3] {
    let lum = 0.299 * b[0] + 0.587 * b[1] + 0.114 * b[2];
    b.map(|c| {
        let v = if lum >= pivot { c * (1.0 - k) } else { c + (255.0 - c) * k };
        (c + (v - c) / al.max(1e-6)).clamp(0.0, 255.0)
    })
}
