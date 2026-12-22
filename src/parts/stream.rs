//! 流れる数字の型（`--parts-stream`。GDR-FIT-016 の追記）: 箱を使わず、数字の列が右から左へ流れ、
//! 左の端で切れかけた数字がそのまま数字の図形に変わって（向き・大きさ・色）絵の場所へはまる。
//! 数字でない図形（楕円・三角形・長方形）では、部品をそのままの色と向きで同じ大きさにそろえて流し、大きさと濃さが移る。
//! 列の n 番目の数字が n 番目の図形（置いた順）。印の桁（台本。既定は src の既定の台本で、円周率ならファインマン・ポイント。GDR-ANIM-040）は赤で、
//! 印が右の端に見えてから左の端で切れるまで、動画全体をスローにする。

use super::*;
use crate::opts::{Set, Spec, Ty};

pub const PREFIX: &str = "--parts-stream-";
pub const SPECS: &[Spec] = &[
    Spec { name: "y", ty: Ty::Num(0.05, 0.95, 0.86), help: "数字の列の高さ（列の真ん中。画面の高さに対する割合）" },
    Spec { name: "size", ty: Ty::Num(16.0, 240.0, 80.0), help: "列の数字の高さ（画素）" },
    Spec { name: "look", ty: Ty::Choice(&["part", "text"], "part"), help: "数字の列の見た目（part 部品の色と向きのままの数字の図形・text 同じ色のまっすぐな文字。数字でない図形はいつも part）" },
    Spec { name: "color", ty: Ty::Color("ffffff"), help: "列の数字の色（look text のとき）" },
    Spec { name: "shadow", ty: Ty::Num(0.0, 1.0, 0.6), help: "列の数字の影の濃さ（0 でなし）" },
    Spec { name: "lead", ty: Ty::Num(0.0, 10.0, 1.0), help: "最初の数字が左の端に着くまで（秒）" },
    Spec { name: "start", ty: Ty::Num(0.02, 3.0, 0.5), help: "始めの 1 桁の間（秒）" },
    Spec { name: "ramp", ty: Ty::Num(1.0, 100000.0, 200.0), help: "速くなりきるまでの桁の数（間は始めから一定の比で縮む）" },
    Spec { name: "build", ty: Ty::Num(2.0, 600.0, 40.0), help: "全部の数字を流しきる長さ（秒。スローで延びる分を除く）" },
    Spec { name: "fly", ty: Ty::Num(0.1, 5.0, 0.9), help: "数字が左の端から絵の場所へ飛ぶ時間（秒）" },
    Spec { name: "arc", ty: Ty::Num(0.0, 1.0, 0.2), help: "飛ぶ道の膨らみ（画面の高さに対する割合）" },
    Spec { name: "mark", ty: Ty::Text("auto"), help: "赤にしてスローにする桁（台本の近道。auto は src の既定の台本（円周率ならファインマン・ポイント）・off・小数の桁の番号の範囲 762-767 をカンマで並べる。1 つ目の範囲は色とスロー、2 つ目からは色だけ。--parts-script を書けば既定の台本は読まない。GDR-ANIM-040）" },
    Spec { name: "mark-color", ty: Ty::Color("ff3b30"), help: "印の桁の色（台本の color=auto の値）" },
    Spec { name: "mark-step", ty: Ty::Num(0.02, 5.0, 0.3), help: "印が見えている間の 1 桁の間（秒。動画全体がこの速さになる。台本の slow=auto の値）" },
    Spec { name: "mark-ease", ty: Ty::Num(0.0, 200.0, 12.0), help: "スローへ入る・抜ける桁の数（なめらかに移る。台本の ease=auto の値）" },
    Spec { name: "hold", ty: Ty::Num(0.0, 10.0, 1.0), help: "最後の数字がはまってから写真へ移り始めるまで（秒）" },
    Spec { name: "fade", ty: Ty::Num(0.0, 10.0, 2.4), help: "描いた絵から写真へ移る長さ（秒。0 で移らない）" },
    Spec { name: "end", ty: Ty::Num(0.0, 30.0, 4.0), help: "完成形で止める長さ（秒。完成形の文字があれば読み終えるまで延ばす）" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 時刻の計画: 数字ごとの飛び立ち（進みの時刻）と、進みの時刻 ↔ 動画の時刻の折れ線
pub struct Plan {
    /// 飛び立ち（進みの時刻。0 から）
    pub launch: Vec<f64>,
    /// 対応の節（進みの時刻・動画の時刻。昇順）
    knots: Vec<(f64, f64)>,
    pub fly: f64,
    /// 進みの時刻: 最後がはまる・写真へ移り始める・完成形の始まり
    pub done: f64,
    pub photo0: f64,
    pub fin: f64,
    /// 動画の長さ（秒）
    pub len: f64,
    /// スローの区間（動画の時刻。台本の時間の効果ごとに。GDR-ANIM-040）
    pub slow: Vec<(f64, f64)>,
}

impl Plan {
    /// 動画の時刻 → 進みの時刻
    pub fn to_p(&self, v: f64) -> f64 {
        let k = &self.knots;
        let i = k.partition_point(|q| q.1 <= v);
        if i == 0 {
            return v - k[0].1 + k[0].0;
        }
        if i == k.len() {
            let l = k[k.len() - 1];
            return v - l.1 + l.0;
        }
        let (a, b) = (k[i - 1], k[i]);
        a.0 + (v - a.1) / (b.1 - a.1).max(1e-12) * (b.0 - a.0)
    }

    /// 進みの時刻 → 動画の時刻
    pub fn to_v(&self, p: f64) -> f64 {
        let k = &self.knots;
        let i = k.partition_point(|q| q.0 <= p);
        if i == 0 {
            return p - k[0].0 + k[0].1;
        }
        if i == k.len() {
            let l = k[k.len() - 1];
            return p - l.0 + l.1;
        }
        let (a, b) = (k[i - 1], k[i]);
        a.1 + (p - a.0) / (b.0 - a.0).max(1e-12) * (b.1 - a.1)
    }
}

/// 始めの間 d0 から、ramp 桁で d1 まで一定の比で縮み、その後は d1
pub(super) fn interval(i: usize, d0: f64, d1: f64, ramp: f64) -> f64 {
    d0 * (d1 / d0).powf((i as f64 / ramp).min(1.0))
}

/// 間の合計が build になる、速くなりきった間（二分で探す）
pub(super) fn solve_end(n: usize, d0: f64, ramp: f64, build: f64) -> f64 {
    let sum = |d1: f64| (0..n.saturating_sub(1)).map(|i| interval(i, d0, d1, ramp)).sum::<f64>();
    let (mut lo, mut hi) = (1e-6, d0);
    if sum(hi) <= build {
        return d0;
    }
    for _ in 0..100 {
        let m = (lo * hi).sqrt();
        if sum(m) > build { hi = m } else { lo = m }
    }
    lo
}

/// スローにする区間（列の添字の [a, e)・1 桁の間・入り抜けの桁の数。台本の時間の効果。GDR-ANIM-040）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub a: usize,
    pub e: usize,
    pub step: f64,
    pub ease: f64,
}

/// 計画を立てる。vis: 列に見える桁の数（印が右の端に見え始める所を決める）。区間が重なる桁は後の区間が勝つ
pub fn plan(n: usize, s: &Set, zones: &[Zone], vis: usize, fin_need: f64) -> Plan {
    let (d0, ramp, build) = (s.num("start"), s.num("ramp"), s.num("build"));
    let d1 = solve_end(n, d0, ramp, build);
    let lead = s.num("lead");
    let mut launch = Vec::with_capacity(n);
    let mut p = lead;
    for i in 0..n {
        launch.push(p);
        p += interval(i, d0, d1, ramp);
    }
    // スロー: 印の始めが右の端に見えてから、印の終わりが左の端で飛び立つまで。前後 ease 桁でなめらかに
    let wgt_of = |z: &Zone, i: usize| -> f64 {
        let (a, e) = (z.a.saturating_sub(vis) as f64, z.e as f64);
        let x = i as f64;
        let k = if x < a { 1.0 - (a - x) / z.ease.max(1e-9) } else if x > e { 1.0 - (x - e) / z.ease.max(1e-9) } else { 1.0 };
        let k = k.clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    // 桁 i に効く区間（重みが 0 でない区間のうち後のもの）と重み
    let wgt = |i: usize| -> Option<(usize, f64)> { zones.iter().enumerate().rev().map(|(zi, z)| (zi, wgt_of(z, i))).find(|q| q.1 > 0.0) };
    let mut knots = vec![(0.0, 0.0), (lead, lead)];
    let mut v = lead;
    let mut slow: Vec<Option<(f64, f64)>> = vec![None; zones.len()];
    for i in 0..n.saturating_sub(1) {
        let dp = launch[i + 1] - launch[i];
        let (zi, w) = wgt(i).unwrap_or((0, 0.0));
        let step = zones.get(zi).map_or(0.0, |z| z.step);
        let dv = if w > 0.0 && step > dp { dp.powf(1.0 - w) * step.powf(w) } else { dp };
        if w >= 1.0 {
            slow[zi] = Some(slow[zi].map_or((v, v + dv), |s| (s.0, v + dv)));
        }
        v += dv;
        knots.push((launch[i + 1], v));
    }
    let mut slow: Vec<(f64, f64)> = slow.into_iter().flatten().collect();
    slow.sort_by(|a, b| a.0.total_cmp(&b.0));
    let fly = s.num("fly");
    let last = launch.last().copied().unwrap_or(lead);
    let done = last + fly;
    let photo0 = done + s.num("hold");
    let fin = photo0 + s.num("fade");
    let tail = s.num("end").max(fin_need);
    let len = (v + (fin + tail - last)).max(0.0);
    Plan { launch, knots, fly, done, photo0, fin, len: (len * FPS).ceil() / FPS, slow }
}

/// 流れる数字の動画のコマを書く。区切りの時刻の表を返す
pub fn write<S: Sink>(inp: &Input, s: &Set, open: impl Open<S>) -> Result<(S::Out, Vec<Scene>), String> {
    // 数字の図形なら字形の列（円周率なら小数点・印の桁も）、ほかの図形なら部品をそのままの色で流す
    let dg = inp.digit.as_deref();
    let meter = dg.map(|d| d.meter()).unwrap_or_default();
    let n = inp.shapes.len();
    // 部品が飛ぶ順（--parts-order-*。GDR-ANIM-056）: 列の k 番目の図形の元の番号。並べ替えても重ねる絵は置いた順（完成形は SVG と同じ）
    let perm: Option<Vec<usize>> = inp.order.as_ref().map(|c| super::pattern::stream_order(inp.shapes, inp.w, inp.h, c));
    let owned: Option<Vec<Shape>> = perm.as_ref().map(|p| p.iter().map(|&i| inp.shapes[i]).collect());
    let shapes: &[Shape] = owned.as_deref().unwrap_or(inp.shapes);
    let (sw, sh) = if inp.landscape { (H, W) } else { (W, H) };
    let dim = (sw, sh);
    let (w, h) = (inp.w as f64, inp.h as f64);
    // 絵の場所: 画面に収まる大きさで真ん中（箱の場所を取らない）
    let sc = (sw as f64 / w).min(sh as f64 / h);
    let (pwi, phi) = ((w * sc).round() as usize, (h * sc).round() as usize);
    let (pw, ph) = (pwi as f64, phi as f64);
    let (ox, oy) = (((sw - pwi) / 2) as f64, ((sh - phi) / 2) as f64);
    let clip = (ox, oy, ox + pw, oy + ph);
    // 列: 数字の高さの半分・1 桁の幅（字の箱の幅の最大）・小数点の幅
    let half = s.num("size") / 2.0;
    // 丸ごとの顔文字（GDR-FIT-022）は 1 字の幅に入れず、図形ごとの幅で並べる
    let whole = |d: usize| dg.is_some_and(|dg| crate::glyph::is_whole(dg.glyphs.chars[d]));
    let pitch = match dg {
        // 1 字の字形が無い表（src を塊だけで区切った。GDR-FIT-023）は、いちばん細い塊の幅（見える数が足りるように）
        Some(dg) if dg.glyphs.chars.iter().all(|&c| crate::glyph::is_whole(c)) => (2.0 * dg.glyphs.g.iter().map(|g| g.hw).fold(f64::INFINITY, f64::min) * half * 1.12).ceil(),
        Some(dg) => (2.0 * dg.glyphs.g.iter().enumerate().filter(|(d, _)| !whole(*d)).map(|(_, g)| g.hw).fold(0.0, f64::max) * half * 1.12).ceil(),
        None => (2.0 * half * 1.15).ceil(),
    };
    let dot = if meter.point { pitch * 0.5 } else { 0.0 };
    // 列の字の真ん中の位置（左の端から）: 字ごとの幅を足していく。丸ごとの顔文字がなければ i × pitch（円周率は小数点の分）
    let widths: Vec<f64> = shapes
        .iter()
        .map(|sh_| match (&sh_.e, dg) {
            (Geom::Glyph { d, .. }, Some(dg)) if whole(*d as usize) => (2.0 * dg.glyphs.g[*d as usize].hw * half * 1.12).ceil(),
            _ => pitch,
        })
        .collect();
    let mut xs = Vec::with_capacity(widths.len());
    for i in 0..widths.len() {
        xs.push(if i == 0 { 0.0 } else { xs[i - 1] + (widths[i - 1] + widths[i]) / 2.0 + if i == 1 { dot } else { 0.0 } });
    }
    let slot_x = |i: usize, _pitch: f64, _dot: f64| xs.get(i).copied().unwrap_or(0.0);
    let ty = sh as f64 * s.num("y");
    let vis = (sw as f64 / pitch).ceil() as usize + 1;
    // 図形ごとの形（真ん中が原点・半径か字の高さの半分が 1）と、評価の座標での大きさ・向き
    let unit: Vec<(Outline, f64, f64)> = shapes
        .iter()
        .map(|sh_| match (&sh_.e, dg) {
            (Geom::Glyph { e, d }, Some(dg)) => (Outline { convex: false, cs: dg.glyphs.g[*d as usize].contours.clone() }, e.ry, e.a.sin().atan2(e.a.cos())),
            (g, _) => {
                let pts = polygon(g);
                let k = pts.len() as f64;
                let c = (pts.iter().map(|q| q.0).sum::<f64>() / k, pts.iter().map(|q| q.1).sum::<f64>() / k);
                let r = pts.iter().map(|q| (q.0 - c.0).hypot(q.1 - c.1)).fold(0.0, f64::max).max(1e-6);
                (Outline { convex: true, cs: vec![pts.iter().map(|q| ((q.0 - c.0) / r, (q.1 - c.1) / r)).collect()] }, r, 0.0)
            }
        })
        .collect();
    // 印の桁と台本（GDR-ANIM-040）: 近道の印は数字の図形のときだけ。auto の値はこの UI の近道のオプションの値
    let short = match crate::hype::mark_ranges(s.str("mark"))? {
        v if dg.is_some() => v,
        _ => Some(Vec::new()),
    };
    let (marks, notes) = marks(inp, short.as_deref())?;
    for m in notes {
        eprintln!("{m}");
    }
    let (col_t, col_m, shadow) = (s.color("color"), s.color("mark-color"), s.num("shadow"));
    // 桁 i の色（色の効果のある区間のうち後のもの）
    let mut mcol: Vec<Option<[f64; 3]>> = vec![None; n];
    for m in &marks {
        if let Some(c) = m.fx.color {
            let c = match c {
                crate::scenario::V::Auto => col_m,
                crate::scenario::V::Val(c) => c,
            };
            for q in mcol.iter_mut().take(m.e.min(n)).skip(m.a) {
                *q = Some(c);
            }
        }
    }
    let zones: Vec<Zone> = marks
        .iter()
        .filter_map(|m| val(m.fx.slow, s.num("mark-step")).map(|step| Zone { a: m.a, e: m.e, step, ease: val(m.fx.ease, s.num("mark-ease")).unwrap_or(0.0) }))
        .collect();
    // ストリーム UI に無い効果（止める・流し去る）は、数を書いたときだけ知らせる
    if marks.iter().any(|m| matches!(m.fx.hold, Some(crate::scenario::V::Val(_))) || matches!(m.fx.scroll, Some(crate::scenario::V::Val(_)))) {
        eprintln!("台本の hold・scroll はストリーム UI では効きません（箱 UI の効果です）");
    }
    let fin_need = inp.finale_text.as_ref().map_or(0.0, |f| f.need());
    let pl = plan(n, s, &zones, vis, fin_need);
    let total = (pl.len * FPS).round() as usize;
    let arc = s.num("arc") * sh as f64;
    // 図形を画面に置く（真ん中・向き・大きさ）
    let place = |i: usize, x: f64, y: f64, a: f64, k: f64| -> Outline {
        let (si, co) = a.sin_cos();
        let o = &unit[i].0;
        Outline { convex: o.convex, cs: o.cs.iter().map(|c| c.iter().map(|q| (x + k * (q.0 * co - q.1 * si), y + k * (q.0 * si + q.1 * co))).collect()).collect() }
    };
    // 図形の行き先（画面の座標）・向き（-π〜π）・大きさ（形の真ん中は、数字なら字の箱の真ん中・ほかは頂点の平均）
    let dest: Vec<(f64, f64, f64, f64)> = shapes
        .iter()
        .enumerate()
        .map(|(i, sh_)| {
            let (cx, cy) = match &sh_.e {
                Geom::Glyph { e, .. } => (e.x, e.y),
                g => {
                    let pts = polygon(g);
                    let k = pts.len() as f64;
                    (pts.iter().map(|q| q.0).sum::<f64>() / k, pts.iter().map(|q| q.1).sum::<f64>() / k)
                }
            };
            (ox + cx * sc, oy + cy * sc, unit[i].2, unit[i].1 * sc)
        })
        .collect();
    // 列の見た目: 数字の text は列の色（印は印の色）でまっすぐ、part とほかの図形は部品の色と向きのまま（数字の印は印の色）
    let part = dg.is_none() || s.str("look") == "part";
    // 字でない図形（文の順を図形で補ったもの。GDR-FIT-021）はいつも part
    let part_i = |i: usize| part || !matches!(shapes[i].e, Geom::Glyph { .. });
    let tick_col = |i: usize| if let Some(c) = mcol[i] { c } else if part_i(i) { shapes[i].color } else { col_t };
    let tick_ang = |i: usize| if part_i(i) { unit[i].2 } else { 0.0 };
    let landed = |i: usize| place(i, dest[i].0, dest[i].1, dest[i].2, dest[i].3);
    let al = inp.alpha;
    // 写真（絵の場所の大きさ）
    let photo: Vec<f64> = crate::raster::resample(inp.photo, inp.w, inp.h, pwi, phi);
    // 完成形の文字（GDR-ANIM-030）
    let mut ftext: Vec<(Overlay, f64, f64, f64, &crate::finale::Row)> = Vec::new();
    if let Some(ft) = &inp.finale_text {
        let (fs, lay) = (ft.sizes(sw, sh), ft.layout(sw, sh));
        for (i, r) in ft.rows.iter().enumerate() {
            let (f, (y, hh)) = (fs[i], lay[i]);
            let oh = hh.ceil() as usize;
            let (x, by) = (sw as f64 / 2.0, hh / 2.0 + f * 0.35);
            let it = [
                Item::Text { x: x + f * 0.04, y: by + f * 0.04, size: f, weight: r.weight, rgb: [0, 0, 0], a: r.shadow, text: r.text.clone() },
                Item::Text { x, y: by, size: f, weight: r.weight, rgb: r.color.map(|v| v as u8), a: 1.0, text: r.text.clone() },
            ];
            ftext.push((quiz::render(&it, sw, oh)?, y, hh, pl.fin + ft.start(i), r));
        }
    }
    // 着いた図形を重ねておく絵（置いた順の頭から。全部の飛ぶ時間が同じなので、着く順 = 置いた順）
    let mut canvas = vec![0.0; sw * sh * 3];
    for q in canvas.as_chunks_mut::<3>().0 {
        q.copy_from_slice(&PAGE);
    }
    rect(&mut canvas, dim, clip.0, clip.1, clip.2, clip.3, inp.base, 1.0);
    // 開始時の下地（GDR-FIT-025）: 消えきるまで、下地の絵の上に重ねた 2 枚目を持つ（図形は両方へ同じに描き、背景の濃さで混ぜる）
    let g_len = inp.ground.as_ref().map(|g| g.len(pl.to_v(pl.photo0)));
    // 残す形は、今の地の絵（1 枚目）の描く場所の中も下地の絵にする
    if let Some(g) = inp.ground.as_ref().filter(|g| g.keep) {
        g.paste_inside(&mut canvas, sw, clip);
    }
    let mut gcanvas: Option<Vec<f64>> = inp.ground.as_ref().map(|g| g.px.clone());
    let mut under = Vec::new();
    let mut painted = 0usize;
    // 並べ替えたとき: 着いた列の数・元の番号ごとに着いたか・元の番号 → 列の番号（頭から途切れずに着いた分だけを絵に重ねておく）
    let mut landed_k = 0usize;
    let mut arrived = vec![false; n];
    let mut col_of = vec![0usize; n];
    if let Some(p) = &perm {
        for (k, &i) in p.iter().enumerate() {
            col_of[i] = k;
        }
    } else {
        for (k, c) in col_of.iter_mut().enumerate() {
            *c = k;
        }
    }
    let mut mov = open(sw, sh, total).map_err(|e| format!("流れる部品: {e}"))?;
    let mut bytes = vec![0u8; sw * sh * 3];
    let mut buf = vec![0.0; sw * sh * 3];
    let (lead, d0) = (s.num("lead"), s.num("start"));
    for f in 0..total {
        let p = pl.to_p(f as f64 / FPS);
        while landed_k < n && pl.launch[landed_k] + pl.fly <= p {
            arrived[perm.as_ref().map_or(landed_k, |q| q[landed_k])] = true;
            landed_k += 1;
        }
        while painted < n && arrived[painted] {
            let k = col_of[painted];
            fill_shape(&mut canvas, dim, &landed(k), shapes[k].color, al, Some(clip), 0.0);
            if let Some(gc) = gcanvas.as_mut() {
                fill_shape(gc, dim, &landed(k), shapes[k].color, al, Some(clip), 0.0);
            }
            painted += 1;
        }
        let v = f as f64 / FPS;
        let gk = match (&inp.ground, g_len) {
            (Some(g), Some(l)) => g.k(v, l),
            _ => 0.0,
        };
        match gcanvas.as_ref() {
            Some(gc) if gk > 0.0 => Ground::mix(&mut buf, gc, &canvas, gk),
            _ => {
                buf.copy_from_slice(&canvas);
                gcanvas = None;
            }
        }
        // 並べ替えたとき、頭から続く分より後ろの番号で先に着いた図形を、その上に番号の順に描く（置いた順に重ねた絵と同じ）
        if perm.is_some() {
            for j in painted..n {
                if arrived[j] {
                    let k = col_of[j];
                    fill_shape(&mut buf, dim, &landed(k), shapes[k].color, al, Some(clip), 0.0);
                }
            }
        }
        // 写真へ移る（描いた絵の上に写真を混ぜる）
        let su = if s.num("fade") > 0.0 { ((p - pl.photo0) / s.num("fade")).clamp(0.0, 1.0) } else { 0.0 };
        if su > 0.0 {
            let e = ease(su);
            for y in 0..phi {
                for x in 0..pwi {
                    let o = ((oy as usize + y) * sw + ox as usize + x) * 3;
                    for c in 0..3 {
                        buf[o + c] = buf[o + c] * (1.0 - e) + photo[(y * pwi + x) * 3 + c] * e;
                    }
                }
            }
        }
        // UI の重ねを始めに現す（GDR-FIT-025）: ここまでの絵を取っておき、重ねた後に濃さで混ぜる
        let ui = inp.ground.as_ref().map_or(1.0, |g| g.ui(v));
        if ui < 1.0 {
            under.clone_from(&buf);
        }
        // 列の流れ: 左の端から測った、列の頭の位置（飛び立つ所 = 左の端 x = 0 に数字の真ん中が来る）
        let k = pl.launch.partition_point(|&l| l <= p);
        let off = if k == 0 {
            slot_x(0, pitch, dot) - (lead.max(1e-9) - p) / d0 * pitch
        } else if k < n {
            let (a, b) = (pl.launch[k - 1], pl.launch[k]);
            let (xa, xb) = (slot_x(k - 1, pitch, dot), slot_x(k, pitch, dot));
            xa + (xb - xa) * ((p - a) / (b - a).max(1e-12))
        } else {
            f64::INFINITY
        };
        // 列（まだ飛び立っていない数字）: 影・字。円周率の小数点は 3 と 1 の間
        if off.is_finite() {
            for i in k..n {
                let x = slot_x(i, pitch, dot) - off;
                if x > sw as f64 + widths[i] {
                    break;
                }
                let c = tick_col(i);
                if shadow > 0.0 {
                    fill_shape(&mut buf, dim, &place(i, x + half * 0.06, ty + half * 0.06, tick_ang(i), half), [0.0; 3], shadow, None, 1.0);
                }
                fill_shape(&mut buf, dim, &place(i, x, ty, tick_ang(i), half), c, 1.0, None, 1.0);
            }
            if meter.point && k <= 1 {
                let x = slot_x(0, pitch, dot) - off + pitch / 2.0 + dot / 2.0 - pitch * 0.06;
                let r = half * 0.17;
                let yb = ty + half * 0.98 - r;
                let sq = |dx: f64| [(x - r + dx, yb - r + dx), (x + r + dx, yb - r + dx), (x + r + dx, yb + r + dx), (x - r + dx, yb + r + dx)];
                if shadow > 0.0 {
                    fill(&mut buf, dim, &sq(half * 0.06), [0.0; 3], shadow, None, 1.0);
                }
                fill(&mut buf, dim, &sq(0.0), col_t, 1.0, None, 1.0);
            }
        }
        // 飛んでいる数字: 左の端（列の上の真ん中）から、膨らんだ道で絵の場所へ。向き・大きさ・色・濃さが図形に移る
        let j0 = pl.launch.partition_point(|&l| l + pl.fly <= p).max(landed_k);
        for i in j0..k {
            let u = ((p - pl.launch[i]) / pl.fly).clamp(0.0, 1.0);
            let e = ease(u);
            let (dx, dy, da, dk) = dest[i];
            let (sx, sy) = (0.0, ty);
            let (cx, cy) = (dx * 0.35 + 40.0 * rnd(i, 41), sy.min(dy) - arc * (0.6 + 0.8 * rnd(i, 42)));
            let x = (1.0 - e).powi(2) * sx + 2.0 * (1.0 - e) * e * cx + e * e * dx;
            let y = (1.0 - e).powi(2) * sy + 2.0 * (1.0 - e) * e * cy + e * e * dy;
            let c0 = tick_col(i);
            let c1 = shapes[i].color;
            let col: [f64; 3] = std::array::from_fn(|q| c0[q] + (c1[q] - c0[q]) * e);
            let kk = half * (dk / half).powf(e);
            fill_shape(&mut buf, dim, &place(i, x, y, tick_ang(i) + (da - tick_ang(i)) * e, kk), col, 1.0 + (al - 1.0) * e, None, 1.0);
        }
        // 完成形の文字（GDR-ANIM-030）
        if let Some(ft) = &inp.finale_text {
            for (o, y, hh, t0, r) in &ftext {
                let e = p - t0;
                if e < 0.0 {
                    continue;
                }
                let a = if ft.fade > 0.0 { (e / ft.fade).min(1.0) } else { 1.0 };
                if r.band > 0.0 {
                    rect(&mut buf, dim, 0.0, *y, sw as f64, y + hh, r.band_color, r.band * a);
                }
                let kk = 1.0 + r.pulse * (PI * ft.pulse_speed * e).sin().powi(2);
                blit_scaled(&mut buf, dim, o, sw, sw as f64 / 2.0, y + hh / 2.0, kk, a);
            }
        }
        if ui < 1.0 {
            for (o, u) in buf.iter_mut().zip(&under) {
                *o = *o * ui + u * (1.0 - ui);
            }
        }
        for (o, v) in bytes.iter_mut().zip(&buf) {
            *o = v.round().clamp(0.0, 255.0) as u8;
        }
        mov.push(&bytes).map_err(|e| format!("流れる部品: {e}"))?;
    }
    let out = mov.finish().map_err(|e| format!("流れる部品: {e}"))?;
    let r = |x: f64| (x * 10.0).round() / 10.0;
    let mut table = vec![Scene { name: format!("{}が流れてはまる（{n} 個）: 最初が飛び立つ〜最後がはまる", if dg.is_some() { "数字" } else { "部品" }), start: r(pl.to_v(lead)), end: r(pl.to_v(pl.done)) }];
    for &(a, b) in &pl.slow {
        table.push(Scene { name: "印の桁のスロー".into(), start: r(a), end: r(b) });
    }
    if s.num("fade") > 0.0 {
        table.push(Scene { name: "写真へ移る".into(), start: r(pl.to_v(pl.photo0)), end: r(pl.to_v(pl.fin)) });
    }
    table.push(Scene { name: "完成形".into(), start: r(pl.to_v(pl.fin)), end: r(total as f64 / FPS) });
    Ok((out, table))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 最後のコマだけを取っておく出口
    struct Last(Vec<u8>);
    impl Sink for Last {
        type Out = Vec<u8>;
        fn push(&mut self, rgb: &[u8]) -> std::io::Result<()> {
            self.0.clear();
            self.0.extend_from_slice(rgb);
            Ok(())
        }
        fn finish(self) -> std::io::Result<Vec<u8>> {
            Ok(self.0)
        }
    }

    #[test]
    fn reorder_keeps_final_picture() {
        // 部品が飛ぶ順で列を並べ替えても、重ねる絵は置いた順なので、最後のコマは並べ替えないときと同じ（GDR-ANIM-056）
        use crate::geom::Ellipse;
        let (w, h) = (60, 40);
        let shapes: Vec<Shape> = (0..40)
            .map(|k| {
                let r = 14.0 - k as f64 * 0.3;
                Shape { e: Geom::Ellipse(Ellipse { x: 3.0 + (k * 7 % 55) as f64, y: 3.0 + (k * 11 % 35) as f64, rx: r, ry: r * 0.6, a: k as f64 * 0.4 }), color: [(k * 6) as f64, 200.0 - (k * 4) as f64, 90.0], delta: 0.0 }
            })
            .collect();
        let photo = vec![128.0; w * h * 3];
        let mask = vec![true; w * h];
        let mut st = defaults();
        for (k, v) in [("build", "2"), ("lead", "0.1"), ("hold", "0"), ("fade", "0"), ("end", "0")] {
            st.force(k, v).unwrap();
        }
        let run = |order: Option<OrderCfg>| {
            let inp = Input { shapes: &shapes, alpha: 0.5, base: [100.0; 3], photo: &photo, mask: &mask, w, h, texts: None, pause: 0.0, avalanche: None, order, landscape: false, full_finale: false, hi: None, reverse: false, title: None, burst: false, hype: None, extra: 0.0, finale_text: None, digit: None, script: None, ground: None };
            write(&inp, &st, |_, _, _| Ok(Last(Vec::new()))).unwrap().0
        };
        let base = run(None);
        let mut os = super::super::pattern::defaults();
        os.force("pattern", "spiral").unwrap();
        os.force("group", "none").unwrap();
        let c = OrderCfg::from(&os, w, h, w, h).unwrap();
        assert_ne!(super::super::pattern::stream_order(&shapes, w, h, &c), (0..40).collect::<Vec<_>>());
        assert_eq!(run(Some(c)), base);
    }

    #[test]
    fn plan_builds_and_slows() {
        let s = defaults();
        let n = 2000;
        let z = |a: usize, e: usize, step: f64| Zone { a, e, step, ease: s.num("mark-ease") };
        let p0 = plan(n, &s, &[], 20, 0.0);
        // 流しきる長さ = lead + build
        assert!((p0.launch[n - 1] - (s.num("lead") + s.num("build"))).abs() < 1e-3, "{}", p0.launch[n - 1]);
        assert!(p0.slow.is_empty());
        // 印があると延び、対応は行き来で戻る
        let p1 = plan(n, &s, &[z(762, 768, s.num("mark-step"))], 20, 0.0);
        let (a, b) = p1.slow[0];
        assert!(b - a > 5.0 && p1.len > p0.len + 5.0, "{a} {b} {} {}", p1.len, p0.len);
        for &v in &[0.0, 3.0, a + 0.5, b - 0.1, p1.len - 1.0] {
            assert!((p1.to_v(p1.to_p(v)) - v).abs() < 1e-6);
        }
        // 印の間は 1 桁が step 秒
        let dv = p1.to_v(p1.launch[765]) - p1.to_v(p1.launch[764]);
        assert!((dv - s.num("mark-step")).abs() < 1e-6, "{dv}");
        let p2 = plan(n, &s, &[z(762, 768, 0.5)], 20, 0.0);
        assert!(p2.len > p1.len);
        // 区間が 2 つ（GDR-ANIM-040）: どちらも延び、重なる桁は後の区間が勝つ
        let p3 = plan(n, &s, &[z(762, 768, 0.3), z(1500, 1505, 0.6)], 20, 0.0);
        assert_eq!(p3.slow.len(), 2);
        let dv = p3.to_v(p3.launch[1503]) - p3.to_v(p3.launch[1502]);
        assert!((dv - 0.6).abs() < 1e-6, "{dv}");
        let p4 = plan(n, &s, &[z(762, 768, 0.3), z(764, 766, 0.6)], 20, 0.0);
        let dv = p4.to_v(p4.launch[765]) - p4.to_v(p4.launch[764]);
        assert!((dv - 0.6).abs() < 1e-6, "{dv}");
    }
}
