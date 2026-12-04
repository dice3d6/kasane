//! 台本の印とスロー（3 つの UI が共有する。印の範囲・箱の区間・時刻の伸ばし）。`src/parts.rs` から移した（GDR-DEV-011）

use super::*;

/// 印の範囲を列の添字（円周率は「3」が 0・小数の k 桁目が k。ほかは k 桁目が k − 1）の [始め, 終わり) にする
pub(super) fn mark_index(mark: &[(usize, usize)], lead: bool) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = mark.iter().map(|&(a, b)| if lead { (a, b + 1) } else { (a.saturating_sub(1), b) }).collect();
    v.sort();
    v
}

/// 台本の効果を解いた 1 つ（GDR-ANIM-040）: 列の添字の [a, e) と効果（auto は UI が自分の近道のオプションの値に読み替える）
#[derive(Clone, Debug)]
pub struct Mark {
    pub a: usize,
    pub e: usize,
    pub fx: crate::scenario::Fx,
    /// 印のオプション（近道）の 2 つ目からの範囲（箱 UI の meter の型は、近道の範囲を全部遅らせる。今と同じ）
    pub short: bool,
}

/// UI の近道の印（None = auto・空 = off・小数の桁の番号の範囲）と台本から、効果の区間を行の順に並べる（GDR-ANIM-040）。
/// 近道の範囲は列の番号の行にし、1 つ目は色と時間の効果（auto）、2 つ目からは色だけ（今と同じ）。近道の行を先に置き、台本の行を後につなぐ。
/// 台本を書かず近道が auto なら、src の既定の台本（円周率ならファインマン・ポイント）を読む。台本は src が何かを知らず、列の要素のラベルだけを見る
pub fn marks(inp: &Input, short: Option<&[(usize, usize)]>) -> Result<(Vec<Mark>, Vec<String>), String> {
    use crate::scenario::{Fx, Line, V, Where};
    let dg = inp.digit.as_deref();
    let lead = dg.is_some_and(|d| d.meter().lead);
    let mut lines: Vec<Line> = Vec::new();
    let mut n_short = 0;
    if let Some(v) = short {
        for (k, (a, e)) in mark_index(v, lead).into_iter().enumerate() {
            let all = Fx { color: Some(V::Auto), slow: Some(V::Auto), hold: Some(V::Auto), ease: Some(V::Auto), scroll: Some(V::Auto) };
            let fx = if k == 0 { all } else { Fx { color: Some(V::Auto), ..Fx::default() } };
            lines.push(Line { origin: "印のオプション".into(), at: Where::N(a + 1, Some(e)), fx, user: false });
            n_short += 1;
        }
    }
    match &inp.script {
        Some(l) => lines.extend(l.iter().cloned()),
        None if short.is_none() => {
            if let Some(name) = dg.and_then(|d| d.default_script()) {
                lines.extend(crate::scenario::load(name)?);
            }
        }
        None => {}
    }
    if lines.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let n = inp.shapes.len();
    // 列の要素のラベル（置いた順の図形。字でない図形は区切り）。並びのない列（自由）にはない
    let labels: Option<Vec<Option<String>>> = dg.filter(|d| !d.order.is_free()).map(|d| {
        inp.shapes
            .iter()
            .map(|s| match s.e {
                Geom::Glyph { d: k, .. } => d.label(k),
                _ => None,
            })
            .collect()
    });
    let mut notes = Vec::new();
    let hits = crate::scenario::resolve(&lines, labels.as_deref(), n, &mut notes)?;
    let mut out = Vec::new();
    for h in hits {
        for (a, e) in h.ranges {
            out.push(Mark { a, e, fx: lines[h.line].fx.clone(), short: h.line > 0 && h.line < n_short });
        }
    }
    Ok((out, notes))
}

/// 台本の値（auto はこの UI の近道のオプションの値・省いたキーは None）
pub(crate) fn val(x: Option<crate::scenario::V<f64>>, d: f64) -> Option<f64> {
    x.map(|v| match v {
        crate::scenario::V::Auto => d,
        crate::scenario::V::Val(x) => x,
    })
}

/// 箱 UI の印の区間（GDR-ANIM-040）: 列の添字の [a, e)・1 桁の間・止める長さ・流し去る 1 桁の間
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BoxZone {
    pub(super) a: usize,
    pub(super) e: usize,
    pub(super) step: f64,
    pub(super) hold: f64,
    pub(super) scroll: f64,
}

/// 時間の効果のある区間（auto はメーターの印のオプションの値・省いたキーは 0）。all なら近道の範囲（色だけ）も遅らせる（meter の型）
pub(super) fn box_zones(marks: &[Mark], h: &Hype, all: bool) -> Vec<BoxZone> {
    marks
        .iter()
        .filter(|m| m.fx.slow.is_some() || all && m.short)
        .map(|m| {
            let step = if m.short { h.meter_mark_step } else { val(m.fx.slow, h.meter_mark_step).unwrap_or(0.0) };
            let (hold, scroll) = if m.short { (h.meter_mark_hold, h.meter_mark_scroll) } else { (val(m.fx.hold, h.meter_mark_hold).unwrap_or(0.0), val(m.fx.scroll, h.meter_mark_scroll).unwrap_or(0.0)) };
            BoxZone { a: m.a, e: m.e, step, hold, scroll }
        })
        .collect()
}

/// 印の桁のスロー（GDR-FIT-016 の追記）: 実際の時刻 u と動画の時刻 v の対応。区間 (u0, u1, v0, v1) の外は一定の差でずれる
#[derive(Clone, Debug, Default)]
pub struct Stretch {
    pub(super) segs: Vec<(f64, f64, f64, f64)>,
}

impl Stretch {
    /// 延びた長さ（秒）
    pub fn extra(&self) -> f64 {
        self.segs.iter().map(|s| (s.3 - s.2) - (s.1 - s.0)).sum()
    }

    /// 実際の時刻 → 動画の時刻
    pub fn to_video(&self, u: f64) -> f64 {
        let mut add = 0.0;
        for &(u0, u1, v0, v1) in &self.segs {
            if u < u0 {
                break;
            }
            if u < u1 {
                return v0 + (u - u0) / (u1 - u0) * (v1 - v0);
            }
            add = v1 - u1;
        }
        u + add
    }

    /// 動画の時刻 → 実際の時刻（止める区間は同じ時刻のまま）
    pub fn to_real(&self, v: f64) -> f64 {
        let mut add = 0.0;
        for &(u0, u1, v0, v1) in &self.segs {
            if v < v0 {
                break;
            }
            if v < v1 {
                return if u1 > u0 { u0 + (v - v0) / (v1 - v0) * (u1 - u0) } else { u0 };
            }
            add = u1 - v1;
        }
        v + add
    }
}

/// 印の桁の間だけ動画全体をスローにする対応（メーターに数字を並べ、印があり、video のとき。ほかは None）。
/// 着いた数が印の始めに来てから、印の終わりが左の端で切れるまで（見える桁の数から数える）: 印の桁は 1 桁ごとに step 秒・出そろったら hold 秒止める・その後は 1 桁ごとに scroll 秒
pub fn stretch(inp: &Input) -> Result<Option<Stretch>, String> {
    let Some(h) = inp.hype.as_ref().filter(|h| h.meter && h.meter_mark_video && h.meter_digits != Some(false) && !inp.reverse) else { return Ok(None) };
    // 文字の格子はメーターに字を並べない（GDR-FIT-019）
    if inp.digit.as_ref().filter(|d| !d.glyphs.cell).is_none() {
        return Ok(None);
    }
    // 台本の時間の効果の区間（GDR-ANIM-040）。重なる区間は後の行が勝つ
    let mut zs: Vec<BoxZone> = Vec::new();
    for z in box_zones(&marks(inp, h.meter_mark.as_deref())?.0, h, false) {
        zs.retain(|q| q.e <= z.a || z.e <= q.a);
        zs.push(z);
    }
    if zs.is_empty() {
        return Ok(None);
    }
    zs.sort_by_key(|z| z.a);
    let grp = groups(inp.shapes, inp.w, inp.h);
    let (w, hh) = (inp.w as f64, inp.h as f64);
    let diag: Vec<f64> = inp.shapes.iter().map(|s| { let (x, y) = s.e.center(); ((x / w + y / hh) / 2.0).clamp(0.0, 1.0) }).collect();
    let p = plan(&grp, inp.avalanche.then_some(&diag[..]));
    let mut land: Vec<f64> = (0..inp.shapes.len()).map(|i| real(p.launch[i] + p.dur[i], &p.stops, inp.pause)).collect();
    land.sort_by(f64::total_cmp);
    // 見える桁の数: メーターの幅 ÷ 数字 1 つの幅（MeterChars::new と同じ幅）
    let lay = layout_m(inp.w, inp.h, inp.landscape, inp.title.is_some(), Some((h.meter_pos, h.meter_h)));
    let Some((mx0, _, mx1, _)) = lay.meter else { return Ok(None) };
    let pad = if lay.meter_over { 8.0 } else { 0.0 };
    let vis = ((mx1 - mx0 - 2.0 * pad) / (h.meter_font * 0.62).ceil().max(1.0)).floor() as usize;
    // 着いた数が c になる時刻は land[c − 1]。区間ごとに、前の区間の延びを引き継いで足す
    let mut segs = Vec::new();
    let (mut any, mut add, mut done) = (false, 0.0, 0usize);
    for z in zs {
        let (a, e) = (z.a, z.e);
        let last = (e + vis).min(land.len());
        if a == 0 || a >= last || a < done {
            continue;
        }
        any = true;
        let mut v = land[a - 1] + add;
        for c in (a + 1)..=last {
            let (u0, u1) = (land[c - 2], land[c - 1]);
            let d = if c <= e { z.step } else { z.scroll };
            if d > 0.0 || u1 > u0 {
                segs.push((u0, u1, v, v + d.max(u1 - u0)));
                v += d.max(u1 - u0);
            }
            if c == e && z.hold > 0.0 {
                segs.push((u1, u1, v, v + z.hold));
                v += z.hold;
            }
        }
        add = v - land[last - 1];
        done = last;
    }
    Ok(any.then_some(Stretch { segs }))
}
