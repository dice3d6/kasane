//! 箱 UI の部品箱の動画（準備 `prepare`・`write`。1 コマを描く層は `picture`・`boxes`・`meter`・`overlays`）。`src/parts.rs` の `write` を割って移した（GDR-DEV-011）

use super::*;

/// 部品箱の動画の準備（`open` の前に済ませる。失敗しうる用意はここで全部終える。GDR-DEV-011）
struct Prep<'a> {
    n: usize,
    grp: Vec<usize>,
    w: f64,
    h: f64,
    p: Plan,
    pause: f64,
    slow_mo: Option<Stretch>,
    total: usize,
    rv: Rev,
    dim: (usize, usize),
    sc: f64,
    pw: f64,
    ph: f64,
    ox: f64,
    oy: f64,
    ly: f64,
    bx0: f64,
    by0: f64,
    bx1: f64,
    by1: f64,
    tx: f64,
    txw: usize,
    meter_box: Option<(f64, f64, f64, f64)>,
    meter_over: bool,
    sw: usize,
    sh: usize,
    clip: (f64, f64, f64, f64),
    th: f64,
    geo: Vec<((f64, f64), Outline, f64)>,
    boxc: [usize; G],
    cell: Vec<(f64, f64)>,
    fitk: Vec<f64>,
    labels: Vec<Option<Overlay>>,
    bigs: Vec<Option<Overlay>>,
    av_labels: Vec<Option<Overlay>>,
    titles: Vec<(Overlay, usize, usize, usize)>,
    hyp: Option<&'a Hype>,
    glyphs: Option<MeterChars>,
    mcol: std::collections::HashMap<usize, [f64; 3]>,
    mark_gl: Vec<([f64; 3], MeterChars)>,
    areas: Vec<f64>,
    area_all: f64,
    ranks: Vec<Option<(Overlay, usize)>>,
    rank_ev: Vec<(usize, usize, f64)>,
    meter_end: f64,
    cs: f64,
    ce: f64,
    v_end: f64,
    confetti: Option<Box<dyn crate::effect::Fx>>,
    ftext: Vec<(Overlay, f64, f64, f64, &'a crate::finale::Row)>,
    pwi: usize,
    phi: usize,
    photo: Vec<f64>,
    hide: Option<Vec<bool>>,
    fin_src: Option<(Vec<f64>, usize, usize, (f64, f64, f64, f64))>,
    finale: Option<(Vec<f64>, (f64, f64, f64, f64))>,
    t_full: f64,
    al: f64,
    hy: Option<&'a Hype>,
    land_r: Vec<f64>,
    amp0: f64,
    lead: bool,
    mark_idx: Vec<BoxZone>,
}

/// 準備: 計画・割り付け・図形の輪郭と箱の升目・文字の絵・演出の時刻・紙吹雪・写真（`write` から出した。中身は同じ。GDR-DEV-011）
fn prepare<'a>(inp: &'a Input) -> Result<Prep<'a>, String> {
    let n = inp.shapes.len();
    let grp = groups(inp.shapes, inp.w, inp.h);
    let (w, h) = (inp.w as f64, inp.h as f64);
    // 雪崩の順の値（0 が先。何も付けなければ 1 − 斜めの位置。GDR-ANIM-008・056）
    let pv = crate::parts::pattern::av_values(inp.shapes, inp.w, inp.h, inp.order.as_ref());
    let p = plan(&grp, inp.avalanche.as_ref().map(|t| (&pv[..], t)));
    let pause = inp.pause;
    // 印の桁のスロー（GDR-FIT-016 の追記）: 延びた分だけコマを足す
    let slow_mo = stretch(inp)?;
    let total = if inp.reverse { frames_rev(&grp, pause, inp.avalanche.as_ref()) } else { frames(&grp, pause, inp.avalanche.as_ref()) } + (inp.extra * FPS).round() as usize + slow_mo.as_ref().map_or(0, |s| (s.extra() * FPS).round() as usize);
    let rv = rev(&p);
    let lay = layout_m(inp.w, inp.h, inp.landscape, inp.title.is_some(), inp.hype.as_ref().filter(|h| h.meter).map(|h| (h.meter_pos, h.meter_h)));
    let Layout { dim, sc, pw, ph, ox, oy, ly, bx0, by0, bx1, by1, tx, tw: txw, meter: meter_box, meter_over } = lay;
    let (sw, sh) = dim;
    let clip = (ox, oy, ox + pw, oy + ph);
    let (tw, th) = (bx1 - bx0 - 16.0, by1 - by0 - 16.0);

    // 図形ごとの色・中心・相対の頂点・半径（評価の座標）
    // 数字は字形の輪郭（いくつもの折れ線・凸でない）を中心からの相対で持つ（GDR-FIT-016）
    let geo: Vec<((f64, f64), Outline, f64)> = inp
        .shapes
        .iter()
        .map(|s| {
            let (c, cs, convex) = match (&s.e, &inp.digit) {
                (Geom::Glyph { e, d }, Some(dg)) => {
                    let (si, co) = e.a.sin_cos();
                    let cs: Vec<Vec<(f64, f64)>> = dg.glyphs.g[*d as usize].contours.iter().map(|c| c.iter().map(|q| (e.ry * (q.0 * co - q.1 * si), e.ry * (q.0 * si + q.1 * co))).collect()).collect();
                    ((e.x, e.y), cs, false)
                }
                _ => {
                    let pts = polygon(&s.e);
                    let k = pts.len() as f64;
                    let c = (pts.iter().map(|q| q.0).sum::<f64>() / k, pts.iter().map(|q| q.1).sum::<f64>() / k);
                    (c, vec![pts.iter().map(|q| (q.0 - c.0, q.1 - c.1)).collect()], true)
                }
            };
            let r = cs.iter().flatten().map(|q| (q.0 * q.0 + q.1 * q.1).sqrt()).fold(0.0, f64::max).max(1e-6);
            (c, Outline { convex, cs }, r)
        })
        .collect();
    let col = |i: usize| inp.shapes[i].color;
    // 箱の色: 中の部品の色との差の小さいほう 1 割と最小がいちばん大きい候補。隣の箱と同じ色は避ける
    let mut boxc = [0usize; G];
    let mut prev: Option<usize> = None;
    // 箱に入る部品（まとめた箱は 3 段ぶん。GDR-ANIM-008）
    let in_box = |g: usize| p.in_box(g);
    for g in 0..G {
        if in_box(g).is_empty() {
            continue;
        }
        let mut best = (f64::MIN, 0);
        for (b, &(_, bc)) in BOXES.iter().enumerate() {
            if prev == Some(b) {
                continue;
            }
            let mut ds: Vec<f64> = in_box(g).iter().map(|&i| cdist(col(i), bc)).collect();
            ds.sort_by(|a, b| a.total_cmp(b));
            let score = ds[ds.len() / 10] + 0.3 * ds[0];
            if score > best.0 {
                best = (score, b);
            }
        }
        boxc[g] = best.1;
        prev = Some(best.1);
    }
    // 箱ごとの升目（色の順）と、箱での縮み（グループで大きさの比をなるべく保つ）
    let mut cell = vec![(0.0, 0.0); n];
    let mut fitk = vec![0.0; n];
    // まとめた箱は、箱の内側の高さを段の数で等分する（GDR-ANIM-008）
    let section = |g: usize| -> (f64, f64) {
        match &p.av {
            Some(av) if av.tiers.iter().any(|&(gg, _)| gg == g) => {
                let j = av.tiers.iter().position(|&(gg, _)| gg == g).unwrap();
                let hh = th / av.tiers.len() as f64;
                (hh * j as f64, hh)
            }
            _ => (0.0, th),
        }
    };
    for (g, m) in p.members.iter().enumerate() {
        if m.is_empty() {
            continue;
        }
        let (yo, th) = section(g);
        let k = m.len();
        let cols = ((k as f64 * tw / th).sqrt()).ceil().max(1.0) as usize;
        let rows = k.div_ceil(cols);
        let (cwid, chei) = (tw / cols as f64, th / rows as f64);
        let half = cwid.min(chei) * 0.47;
        let mut rs: Vec<f64> = m.iter().map(|&i| geo[i].2).collect();
        rs.sort_by(|a, b| a.total_cmp(b));
        let gscale = half / rs[rs.len() * 3 / 4];
        let mut ord = m.clone();
        ord.sort_by(|&a, &b| hue(col(a)).total_cmp(&hue(col(b))).then(lum(col(a)).total_cmp(&lum(col(b)))));
        for (q, &i) in ord.iter().enumerate() {
            let (r, c) = (q / cols, q % cols);
            cell[i] = (8.0 + (c as f64 + 0.5) * cwid, 8.0 + yo + (r as f64 + 0.5) * chei);
            fitk[i] = gscale.min(half / geo[i].2).min(sc * 2.0);
        }
    }
    // 文言の絵
    let (mut labels, mut bigs): (Vec<Option<Overlay>>, Vec<Option<Overlay>>) = (Vec::new(), Vec::new());
    let mut av_labels: Vec<Option<Overlay>> = Vec::new();
    if let Some(t) = &inp.texts {
        for g in 0..G {
            let dark = lum(BOXES[boxc[g]].1) > 128.0;
            labels.push(if t[seat(g)].is_empty() || p.members[g].is_empty() { None } else { Some(quiz::render(&label_items(&t[seat(g)], dark, txw), txw, LH)?) });
        }
        if let Some(av) = &p.av {
            let dark = lum(BOXES[boxc[av.g]].1) > 128.0;
            for &(sg, _) in &av.tiers {
                av_labels.push(if t[seat(sg)].is_empty() { None } else { Some(quiz::render(&label_items(&t[seat(sg)], dark, txw), txw, LH)?) });
            }
        }
        for k in 0..2 {
            let s = &t[SEAT_GAP + k];
            // 全画面の完成形では完成形の席の文字を出さない（GDR-ANIM-011・016）
            bigs.push(if s.is_empty() || (k == 1 && inp.full_finale) { None } else { Some(quiz::render(&big_items(s, txw), txw, BH)?) });
        }
    }
    // 題の文字の絵（GDR-ANIM-015）
    let mut titles: Vec<(Overlay, usize, usize, usize)> = Vec::new();
    if let Some(tt) = &inp.title {
        let places = title_places(&lay, inp.landscape, tt);
        if places.is_empty() {
            eprintln!("--title: 絵の上下の余白が狭いので、題は出しません（横長で、絵が縦に長いとき。GDR-ANIM-015）");
        }
        for (x, y, tw2, th2, s) in places {
            titles.push((quiz::render(&title_items(&s, tw2, th2), tw2, th2)?, x, y, tw2));
        }
    }
    // メーターの文字と、札の絵（GDR-ANIM-028）
    let hyp = inp.hype.as_ref();
    let glyphs = match hyp.filter(|h| h.meter) {
        Some(h) => {
            let chars: String = format!("{}{}0123456789.", h.meter_pct, h.meter_cnt).replace("{p}", "").replace("{n}", "").replace("{N}", "");
            Some(MeterChars::new(chars.chars(), h.meter_font, h.meter_text_color)?)
        }
        None => None,
    };
    // 数字の列の印と台本（GDR-ANIM-040）: 色を変える桁・遅らせる区間（列の添字）。auto はメーターの印のオプションの値
    let marks: Vec<Mark> = match (hyp, &inp.digit) {
        (Some(h), Some(_)) => {
            let (m, notes) = marks(inp, h.meter_mark.as_deref())?;
            for x in notes {
                eprintln!("{x}");
            }
            if m.iter().any(|m| matches!(m.fx.ease, Some(crate::scenario::V::Val(_)))) {
                eprintln!("台本の ease は箱 UI では効きません（ストリーム UI の効果です）");
            }
            m
        }
        _ => Vec::new(),
    };
    // 列の添字 → 色（色の効果のある区間のうち後のもの）と、色ごとの字形
    let mut mcol: std::collections::HashMap<usize, [f64; 3]> = std::collections::HashMap::new();
    let mut mark_gl: Vec<([f64; 3], MeterChars)> = Vec::new();
    if let Some(h) = hyp.filter(|h| h.meter) {
        for m in &marks {
            if let Some(c) = m.fx.color {
                let c = match c {
                    crate::scenario::V::Auto => h.meter_mark_color,
                    crate::scenario::V::Val(c) => c,
                };
                for k in m.a..m.e {
                    mcol.insert(k, c);
                }
                if !mark_gl.iter().any(|g| g.0 == c) {
                    mark_gl.push((c, MeterChars::new("0123456789.".chars(), h.meter_font, c)?));
                }
            }
        }
    }
    let areas: Vec<f64> = inp.shapes.iter().map(|s| area(&polygon(&s.e))).collect();
    let area_all: f64 = areas.iter().sum::<f64>().max(1e-9);
    let mut ranks: Vec<Option<(Overlay, usize)>> = Vec::new();
    if let Some(h) = hyp {
        for r in &h.rank {
            ranks.push(if r.is_empty() {
                None
            } else {
                let units: f64 = r.chars().map(|c| if c.is_ascii() { 0.62 } else { 1.0 }).sum();
                let (rw, rh) = ((units * h.rank_size + 8.0).ceil() as usize, (h.rank_size * 1.35).ceil() as usize);
                let rgb = h.rank_color.map(|v| v as u8);
                let it = [
                    Item::Text { x: rw as f64 / 2.0 + 3.0, y: h.rank_size * 1.05 + 3.0, size: h.rank_size, weight: 700, rgb: [0, 0, 0], a: 0.6, text: r.clone() },
                    Item::Text { x: rw as f64 / 2.0, y: h.rank_size * 1.05, size: h.rank_size, weight: 700, rgb, a: 1.0, text: r.clone() },
                ];
                Some((quiz::render(&it, rw, rh)?, rw))
            });
        }
    }
    // 札の出来事: 箱が入りきった時（止め始め）か、雪崩の段の始まり（箱・大きさ・実際の時刻）
    let stop_start = |x: f64| real(x, &p.stops, pause) - if p.stops.iter().any(|&(q, _)| q == x) { pause } else { 0.0 };
    let mut rank_ev: Vec<(usize, usize, f64)> = Vec::new();
    if hyp.is_some() {
        for g in 0..G {
            if p.members[g].is_empty() || p.box_in[g].is_nan() {
                continue;
            }
            match p.av.as_ref().filter(|av| av.g == g) {
                Some(av) => rank_ev.extend(av.tiers.iter().map(|&(gg, ws)| (g, gg, stop_start(ws)))),
                None => rank_ev.push((g, g, stop_start(p.box_in[g] + SLIDE))),
            }
        }
    }
    // メーターが消える実際の時刻
    let meter_end = hyp.map_or(f64::INFINITY, |h| match h.meter_hide {
        MeterHide::Gap => stop_start(p.t_gap),
        MeterHide::Reveal => real(p.t_sc, &p.stops, pause),
        MeterHide::Never => f64::INFINITY,
    });
    // 正解前の溜め（しめの間の止め始め〜答えの始まり）と、紙吹雪（GDR-ANIM-028）
    let (cs, ce) = (stop_start(p.t_gap), real(p.t_sc, &p.stops, pause));
    let v_end = total as f64 / FPS;
    let confetti: Option<Box<dyn crate::effect::Fx>> = hyp.filter(|h| h.confetti > 0.0 && h.confetti_time > 0.0).map(|h| {
        let pl = crate::effect::Place { ox: 0.0, oy: 0.0, scale: 1.0, fw: sw, fh: sh, iw: sw, ih: sh };
        let colors = if h.confetti_colors.is_empty() { crate::hype::Hype::from(&crate::hype::defaults()).confetti_colors } else { h.confetti_colors.clone() };
        let o = crate::effect::Opts { wind: h.confetti_wind, amount: h.confetti, len: 15.0, seed: 0, dim: 0.0 };
        let region = crate::effect::Region::new(&pl, |_, _| true);
        crate::effect::build(&crate::effect::Ctx { name: "confetti", seeds: &[], pl, o, region, colors, base: &[], at: None })
    });
    // 完成形に重ねる文字（GDR-ANIM-030）: 段ごとの文字の絵・場所・始まり（完成形の始まり = 合図 finale の時刻）
    let t_fin = p.t_sc + SCATTER;
    let fin0 = if inp.full_finale { real(t_fin, &p.stops, pause) } else { stop_start(t_fin) };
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
            ftext.push((quiz::render(&it, sw, oh)?, y, hh, fin0 + ft.start(i), r));
        }
        if let Some(last) = ftext.last()
            && last.3 + ft.fade > v_end
        {
            eprintln!("--parts-finale-text の {} 段目は、動画の終わりまでに出きりません（--parts-finale-text-step を短くするか、--parts-finale-text-read で完成形を延ばしてください）", ftext.len());
        }
    }
    // 写真（評価の大きさ）を絵の場所の大きさに（双一次）
    let (pwi, phi) = (pw as usize, ph as usize);
    let photo: Vec<f64> = (0..pwi * phi * 3)
        .map(|j| {
            let (q, c) = (j / 3, j % 3);
            let (x, y) = ((q % pwi) as f64, (q / pwi) as f64);
            let (u, v) = (((x + 0.5) / sc - 0.5).clamp(0.0, w - 1.0), ((y + 0.5) / sc - 0.5).clamp(0.0, h - 1.0));
            let (x0, y0) = (u.floor() as usize, v.floor() as usize);
            let (x1, y1) = ((x0 + 1).min(inp.w - 1), (y0 + 1).min(inp.h - 1));
            let (fx, fy) = (u - x0 as f64, v - y0 as f64);
            let at = |xx: usize, yy: usize| inp.photo[(yy * inp.w + xx) * 3 + c];
            (at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx) * (1.0 - fy) + (at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx) * fy
        })
        .collect();
    // 範囲・透明: 描いてはいけない画素（絵の場所の画素ごと）
    let hide: Option<Vec<bool>> = inp.mask.iter().any(|m| !m).then(|| {
        (0..pwi * phi)
            .map(|q| {
                let (x, y) = (((q % pwi) as f64 + 0.5) / sc, ((q / pwi) as f64 + 0.5) / sc);
                !inp.mask[(y as usize).min(inp.h - 1) * inp.w + (x as usize).min(inp.w - 1)]
            })
            .collect()
    });

    // 完成形の全画面（GDR-ANIM-011）: ぼかした背景と、写真の目標の四角
    // 写真の出どころ: 元の解像度があれば、目標の四角の大きさにした絵（GDR-ANIM-013）。なければ評価の大きさの写真
    // 元の解像度の道では、目標の四角を整数の画素にそろえ、広がり終えたら R をそのまま写す（レビュー A-2）
    let fin_src: Option<(Vec<f64>, usize, usize, (f64, f64, f64, f64))> = inp.full_finale.then_some(()).and(inp.hi).map(|(hp, hw, hh)| {
        let r = full_rect(w, h, sw as f64, sh as f64);
        let (tw, th) = ((r.2.round() as usize).max(1), (r.3.round() as usize).max(1));
        let (x0, y0) = (((sw as f64 - tw as f64) / 2.0).round(), ((sh as f64 - th as f64) / 2.0).round());
        (crate::raster::resample(hp, hw, hh, tw, th), tw, th, (x0, y0, tw as f64, th as f64))
    });
    let finale = inp.full_finale.then(|| (blurred_bg(inp.photo, inp.w, inp.h, sw, sh), fin_src.as_ref().map_or_else(|| full_rect(w, h, sw as f64, sh as f64), |f| f.3)));
    let t_full = p.t_sc + SCATTER;
    let al = inp.alpha;
    // 刺激の演出（GDR-ANIM-028）: 図形が着く実際の時刻と、揺れの振れ幅
    let hy = inp.hype.as_ref();
    let land_r: Vec<f64> = if hy.is_some() { (0..n).map(|i| real(p.launch[i] + p.dur[i], &p.stops, pause)).collect() } else { Vec::new() };
    let amp0 = hy.map_or(0.0, |h| 0.01 * sw.min(sh) as f64 * h.shake);
    let lead = inp.digit.as_ref().is_some_and(|d| d.meter().lead);
    // メーターの列だけ遅らせる区間（meter の型。印のオプションの範囲は全部・台本は時間の効果のある区間。始めの順）
    let mut mark_idx: Vec<BoxZone> = hyp.map_or(Vec::new(), |h| box_zones(&marks, h, true));
    mark_idx.sort_by_key(|z| (z.a, z.e));
    Ok(Prep { n, grp, w, h, p, pause, slow_mo, total, rv, dim, sc, pw, ph, ox, oy, ly, bx0, by0, bx1, by1, tx, txw, meter_box, meter_over, sw, sh, clip, th, geo, boxc, cell, fitk, labels, bigs, av_labels, titles, hyp, glyphs, mcol, mark_gl, areas, area_all, ranks, rank_ev, meter_end, cs, ce, v_end, confetti, ftext, pwi, phi, photo, hide, fin_src, finale, t_full, al, hy, land_r, amp0, lead, mark_idx })
}

impl Prep<'_> {
    /// 動画の時刻 → 実際の時刻（スローの間はゆっくり進む）と、場面の時刻（逆向きの型は今の型の時刻を後ろから辿る。終わりは止める。GDR-ANIM-014）
    fn time_of(&self, inp: &Input, f: usize) -> (f64, f64) {
        let (p, rv, pause) = (&self.p, &self.rv, self.pause);
        let fu = self.slow_mo.as_ref().map_or(f as f64 / FPS, |s| s.to_real(f as f64 / FPS));
        (fu, if inp.reverse { rv.a - warp(fu, &rv.stops, pause).min(rv.end) } else { warp(fu, &p.stops, pause) })
    }

    /// 図形 i の輪郭を画面の位置・向き・大きさに
    fn to_screen(&self, i: usize, px: f64, py: f64, ang: f64, scale: f64) -> Outline {
        let (ca, sa) = (ang.cos(), ang.sin());
        let o = &self.geo[i].1;
        Outline { convex: o.convex, cs: o.cs.iter().map(|c| c.iter().map(|q| (px + (q.0 * ca - q.1 * sa) * scale, py + (q.0 * sa + q.1 * ca) * scale)).collect()).collect() }
    }

    /// 着いた図形が弾む大きさ（GDR-ANIM-028）
    fn popk(&self, i: usize, tr: f64) -> f64 {
        match self.hy {
            Some(h) if h.pop > 0.0 && h.pop_time > 0.0 && Hype::upto(self.grp[i], h.pop_to) => {
                let e = tr - self.land_r[i];
                if (0.0..h.pop_time).contains(&e) { 1.0 + 0.15 * h.pop * (1.0 - e / h.pop_time).powi(2) } else { 1.0 }
            }
            _ => 1.0,
        }
    }
}

/// メーターの数字の列のコマをまたぐ状態（GDR-FIT-016）: 出た数・遅らせの持ち越し・止めの終わり・流している印の終わり・前のコマの左の端の添字
#[derive(Clone, Copy)]
struct MeterState {
    shown: usize,
    budget: f64,
    hold_until: f64,
    trail: Option<(usize, f64)>,
    first_vis: usize,
}

impl Default for MeterState {
    fn default() -> Self {
        MeterState { shown: 0, budget: 0.0, hold_until: f64::NEG_INFINITY, trail: None, first_vis: 0 }
    }
}

/// 1 つの働き手の作業用の領域（コマを並列に描くとき、働き手ごとに 1 回だけ確保して使い回す。GDR-PERF-003）。
/// どれも毎コマ頭で書き直し、前のコマの値は読まない（`bg` は下地があるとき `draw_picture` の頭で書き直す）
struct Worker {
    buf: Vec<f64>,
    bytes: Vec<u8>,
    bg: Vec<f64>,
    cbytes: Vec<u8>,
}

impl Prep<'_> {
    /// コマ f の時刻と値: 場面の時刻 t・実際の時刻 tr（演出の経過は実際の時刻で数える。止めている間も進む。GDR-ANIM-028）・
    /// 下地の濃さ gk（GDR-FIT-025）・揺れ shk（GDR-ANIM-028）。先にメーターの状態を求めるときと本番で同じ値を使う
    fn tick(&self, inp: &Input, f: usize, g_len: Option<f64>) -> (f64, f64, f64, (f64, f64)) {
        let (fu, t) = self.time_of(inp, f);
        let tr = fu;
        let gk = match (&inp.ground, g_len) {
            (Some(g), Some(l)) => g.k(f as f64 / FPS, l),
            _ => 0.0,
        };
        let shk = self.hy.map_or((0.0, 0.0), |h| shake_offset(h, &self.grp, &self.land_r, tr, self.amp0));
        (t, tr, gk, shk)
    }

    /// コマ f を描いて、働き手の `bytes` に RGB を作る（ms はそのコマの前のメーターの状態）
    fn frame(&self, inp: &Input, f: usize, g_len: Option<f64>, ms: MeterState, w: &mut Worker) {
        let (t, tr, gk, shk) = self.tick(inp, f, g_len);
        for q in w.buf.as_chunks_mut::<3>().0 {
            q.copy_from_slice(&PAGE);
        }
        let mut ms = ms;
        self.draw_picture(inp, t, tr, gk, shk, &mut w.buf, &mut w.bg);
        self.draw_boxes(inp, t, tr, &mut w.buf);
        self.draw_flying(inp, t, &mut w.buf);
        self.draw_meter(inp, t, tr, &mut ms, &mut w.buf);
        self.draw_overlays(inp, t, tr, shk, &mut w.buf);
        for (o, v) in w.bytes.iter_mut().zip(&w.buf) {
            *o = v.round().clamp(0.0, 255.0) as u8;
        }
        // 紙吹雪: 答えの始まりから。写しに描いて、出入りの濃さで混ぜる（エフェクトの confetti。GDR-ANIM-028）
        if let (Some(fx), Some(h)) = (&self.confetti, self.hyp) {
            let fe = tr - self.ce;
            if fe >= 0.0 && fe < h.confetti_time {
                let out = |rest: f64| if h.confetti_fade > 0.0 { (rest / h.confetti_fade).clamp(0.0, 1.0) } else { 1.0 };
                let ca = (fe / 0.1).clamp(0.0, 1.0) * out(h.confetti_time - fe).min(out(self.v_end - tr));
                if ca > 0.0 {
                    w.cbytes.copy_from_slice(&w.bytes);
                    fx.draw(&mut w.cbytes, fe);
                    for (b, c) in w.bytes.iter_mut().zip(&w.cbytes) {
                        *b = (*b as f64 * (1.0 - ca) + *c as f64 * ca).round() as u8;
                    }
                }
            }
        }
    }
}

/// 部品箱の動画のコマを .mov に書く。区切りの時刻の表を返す。
/// コマは働き手（`--frame-threads`・`--frame-memory` で数を抑える）で並列に描く。コマをまたぐ状態はメーターの数字の列（`MeterState`）だけで、先に全部のコマについて順に求める（GDR-PERF-003）。
/// コマをまたぐ状態を足すときも、先に集める形にする
pub fn write<S: Sink>(inp: &Input, fc: &crate::movie::FrameCfg, open: impl Open<S>) -> Result<(S::Out, Vec<Scene>), String> {
    let pr = prepare(inp)?;
    let (sw, sh, total) = (pr.sw, pr.sh, pr.total);
    let mut mov = open(sw, sh, total).map_err(|e| format!("部品箱: {e}"))?;
    // 開始時の下地（GDR-FIT-025）: 背景は、はじける・写真へ移り始める時刻までに消える
    let g_len = inp.ground.as_ref().map(|g| g.len((0..total).find(|&f| pr.time_of(inp, f).1 >= pr.p.t_sc).unwrap_or(total) as f64 / FPS));
    // 働き手の数（1 コマの領域: f64 の絵・u8 のコマ・下地の写し・紙吹雪の写し）
    let px = (sw * sh * 3) as u64;
    let per_frame = px * 9 + if inp.ground.is_some() { px * 8 } else { 0 } + if pr.confetti.is_some() { px } else { 0 };
    let (nw, limited) = crate::movie::frame_workers(fc, per_frame, total);
    if limited {
        eprintln!("部品箱: --frame-memory {} MB に収めるため、コマを描くスレッドを {nw} 本にします（1 コマ {} MB）", fc.memory >> 20, per_frame >> 20);
    }
    let mut works: Vec<Worker> = (0..nw)
        .map(|_| Worker { buf: vec![0.0; sw * sh * 3], bytes: vec![0u8; sw * sh * 3], bg: Vec::new(), cbytes: if pr.confetti.is_some() { vec![0u8; sw * sh * 3] } else { Vec::new() } })
        .collect();
    // コマ f の前のメーターの状態を、先に順に求める（描く先は働き手の 1 枚を借りる。本番の頭で全画素を塗り直す）
    let mut states = Vec::with_capacity(total);
    let mut ms = MeterState::default();
    for f in 0..total {
        states.push(ms);
        let (t, tr, _, _) = pr.tick(inp, f, g_len);
        pr.draw_meter(inp, t, tr, &mut ms, &mut works[0].buf);
    }
    crate::movie::push_frames(&mut mov, total, &mut works, |w, f| {
        pr.frame(inp, f, g_len, states[f], w);
        Ok(())
    }, |w| &w.bytes).map_err(|e| format!("部品箱: {e}"))?;
    let out = mov.finish().map_err(|e| format!("部品箱: {e}"))?;
    let mut table = if inp.reverse { scenes_rev(&pr.grp, pr.pause, inp.avalanche.as_ref()) } else { scenes(&pr.grp, pr.pause, inp.avalanche.as_ref()) };
    // 完成形を延ばした分は、区切りの表の最後の行だけに足す（GDR-IO-019）
    if let Some(last) = table.last_mut() {
        last.end += inp.extra;
    }
    if let Some(st) = &pr.slow_mo {
        for sc in &mut table {
            sc.start = st.to_video(sc.start);
            sc.end = st.to_video(sc.end);
        }
    }
    Ok((out, if inp.burst { table } else { without_burst(table) }))
}

mod picture;
mod boxes;
mod meter;
mod overlays;
