//! 箱 UI の時刻の計画と合図（場面・雪崩・逆向き・面積の組・合図の表）。`src/parts.rs` から移した（GDR-DEV-011）

use super::*;

/// 面積（絵の面積に対する %）からグループ
pub fn group(pct: f64) -> usize {
    TH.iter().position(|&t| pct >= t).unwrap_or(4)
}

/// はじけないときの区切りの表の名前（時刻は同じ。GDR-ANIM-022）
pub fn without_burst(scenes: Vec<Scene>) -> Vec<Scene> {
    scenes
        .into_iter()
        .map(|mut s| {
            if s.name == "はじける" {
                s.name = "写真へ移る".into();
            } else if s.name == "集まる（描いた絵になって止める）" {
                s.name = "描いた絵へ移る（止める）".into();
            }
            s
        })
        .collect()
}

/// 時刻の計画: 図形ごとの飛び立ち・飛ぶ時間、箱の出入り、終わりの時刻、止める所
pub(super) struct Plan {
    pub(super) members: Vec<Vec<usize>>,
    pub(super) launch: Vec<f64>,
    pub(super) dur: Vec<f64>,
    pub(super) box_in: [f64; G],
    pub(super) box_out: [f64; G],
    pub(super) t_gap: f64,
    pub(super) t_sc: f64,
    pub(super) end: f64,
    /// 止める所（試作の時刻。昇順）と、それぞれの場面の名前・席
    pub(super) stops: Vec<(f64, usize)>,
    /// 雪崩で現れる図形か（GDR-ANIM-008）と、雪崩（始めた箱・始まり・終わり・文言を出す席）
    pub(super) aval: Vec<bool>,
    pub(super) av: Option<Avalanche>,
}

impl Plan {
    /// 箱に入る部品（まとめた箱は 3 段ぶん。GDR-ANIM-008）
    pub(super) fn in_box(&self, g: usize) -> Vec<usize> {
        match &self.av {
            Some(av) if av.g == g => av.tiers.iter().flat_map(|&(gg, _)| self.members[gg].clone()).collect(),
            _ if self.box_in[g].is_nan() => Vec::new(),
            _ => self.members[g].clone(),
        }
    }
}

/// 雪崩: まとめた箱を代表するグループ（最初の段）・段（グループと雪崩の始まり）・最後が着く時刻
pub(super) struct Avalanche {
    pub(super) g: usize,
    pub(super) tiers: Vec<(usize, f64)>,
    pub(super) land: f64,
}

/// 時刻の計画。av は雪崩のときの図形ごとの順の値（0 が先。今の斜めは 1 − 斜めの位置。GDR-ANIM-056）と時間の値。None なら雪崩なし
pub(super) fn plan(groups: &[usize], ava: Option<(&[f64], &AvTime)>) -> Plan {
    let n = groups.len();
    let members: Vec<Vec<usize>> = (0..G).map(|g| (0..n).filter(|&i| groups[i] == g).collect()).collect();
    let (mut launch, mut dur) = (vec![f64::INFINITY; n], vec![0.0; n]);
    let (mut box_in, mut box_out) = ([f64::NAN; G], [f64::NAN; G]);
    let aval = vec![false; n];
    let mut av = None;
    // 雪崩: 大の箱の後、中・小・極小をまとめた箱で 3 つの雪崩を重ねる（GDR-ANIM-008）。中・小・極小がすべて空なら雪崩なし
    let gs = ava.and_then(|_| [2, 3, 4, 5].into_iter().find(|&g| !members[g].is_empty()));
    let mut t0 = 1.5;
    let mut stops = Vec::new();
    for g in 0..G {
        let m = &members[g];
        if m.is_empty() {
            continue;
        }
        box_in[g] = t0;
        stops.push((t0 + SLIDE, g));
        let st = t0 + SLIDE + WAIT;
        let k = m.len();
        if gs == Some(g) {
            let (pv, t) = ava.unwrap();
            let mut tiers = Vec::new();
            let mut land: f64 = st;
            for (j, gg) in (g..G).filter(|&gg| !members[gg].is_empty()).enumerate() {
                let ws = st + t.len * t.next * j as f64;
                tiers.push((gg, ws));
                for &i in &members[gg] {
                    launch[i] = ws + t.len * t.spread * pv[i].clamp(0.0, 1.0) + t.jitter * rnd(i, 9);
                    dur[i] = FLY[gg];
                    land = land.max(launch[i] + dur[i]);
                }
            }
            // 雪崩の終わりは位置によらない定数（コマの数・区切りの表と描く計画をそろえる）
            let &(gl, wl) = tiers.last().unwrap();
            let land = (wl + t.len * t.spread + t.jitter + FLY[gl]).max(land);
            box_out[g] = land + LEAVE;
            t0 = box_out[g];
            av = Some(Avalanche { g, tiers, land });
            break;
        }
        for (q, &i) in m.iter().enumerate() {
            launch[i] = st + SPAN[g] * (q as f64 / k as f64).powf(0.6);
            dur[i] = FLY[g];
        }
        let last = m.iter().map(|&i| launch[i]).fold(st, f64::max);
        box_out[g] = last + FLY[g] + LEAVE;
        t0 = box_out[g];
    }
    let t_gap = t0 + SLIDE + 0.3;
    let t_sc = t_gap + GAP;
    let end = t_sc + SCATTER + HOLD;
    stops.push((t_gap, SEAT_GAP));
    stops.push((t_sc + SCATTER, SEAT_GAP + 1));
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    Plan { members, launch, dur, box_in, box_out, t_gap, t_sc, end, stops, aval, av }
}

/// 実際の時刻 → 試作の時刻（止めている間は止めた所）
pub(super) fn warp(t: f64, stops: &[(f64, usize)], pause: f64) -> f64 {
    let mut acc = 0.0;
    for &(p, _) in stops {
        if t < p + acc {
            break;
        }
        if t < p + acc + pause {
            return p;
        }
        acc += pause;
    }
    t - acc
}

/// 試作の時刻 → 実際の時刻（その時刻より前の止めた分を足す）
pub(super) fn real(t: f64, stops: &[(f64, usize)], pause: f64) -> f64 {
    t + stops.iter().filter(|&&(p, _)| p <= t).count() as f64 * pause
}

/// 区切りの時刻だけを使う計画（雪崩のときも、時刻はグループだけで決まるので、順の値は仮のもの）
fn plan_times(groups: &[usize], avalanche: Option<&AvTime>) -> Plan {
    let z = vec![1.0; groups.len()];
    plan(groups, avalanche.map(|t| (&z[..], t)))
}

/// 図形ごとの時刻まで使う計画（雪崩の順の値は図形から。0 が先。何も付けなければ 1 − 斜めの位置。GDR-ANIM-008・056）
pub(super) fn plan_shapes(groups: &[usize], shapes: &[Shape], w: usize, h: usize, avalanche: Option<&AvTime>, order: Option<&OrderCfg>) -> Plan {
    let pv = pattern::av_values(shapes, w, h, order);
    plan(groups, avalanche.map(|t| (&pv[..], t)))
}

/// コマの数
pub fn frames(groups: &[usize], pause: f64, avalanche: Option<&AvTime>) -> usize {
    let p = plan_times(groups, avalanche);
    ((p.end + pause * p.stops.len() as f64) * FPS).ceil() as usize
}

/// 逆向きの型（GDR-ANIM-014）: 今の型の時刻を後ろから辿る。A は始まり（今の型の時刻）、τ = A − t。止めるのは描いた絵になった所だけ
pub(super) struct Rev {
    pub(super) a: f64,
    pub(super) end: f64,
    pub(super) stops: Vec<(f64, usize)>,
}

pub(super) fn rev(p: &Plan) -> Rev {
    let a = p.t_sc + SCATTER + R_PHOTO;
    Rev { a, end: a - R_END, stops: vec![(a - p.t_sc, 0)] }
}

/// 逆向きの型のコマの数
pub fn frames_rev(groups: &[usize], pause: f64, avalanche: Option<&AvTime>) -> usize {
    let p = plan_times(groups, avalanche);
    let v = rev(&p);
    ((v.end + pause * v.stops.len() as f64 + R_HOLD) * FPS).ceil() as usize
}

/// 逆向きの型の区切りの時刻の表
pub fn scenes_rev(groups: &[usize], pause: f64, avalanche: Option<&AvTime>) -> Vec<Scene> {
    let p = plan_times(groups, avalanche);
    let v = rev(&p);
    let a = v.a;
    let r = |t: f64| real(a - t, &v.stops, pause);
    let names = ["特大", "大", "中", "小", "極小", "超極小"];
    let mut out = vec![
        Scene { name: "完成形（写真）".into(), start: 0.0, end: r(p.t_sc + SCATTER) },
        Scene { name: "集まる（描いた絵になって止める）".into(), start: r(p.t_sc + SCATTER), end: r(p.t_sc) },
    ];
    for g in (0..G).rev() {
        if p.members[g].is_empty() || p.box_in[g].is_nan() {
            continue;
        }
        if let Some(av) = p.av.as_ref().filter(|av| av.g == g) {
            let n_all: usize = av.tiers.iter().map(|&(gg, _)| p.members[gg].len()).sum();
            out.push(Scene { name: format!("まとめた箱に戻る（{}・{} 個）: 入る〜抜ける", av.tiers.iter().rev().map(|&(gg, _)| names[gg]).collect::<Vec<_>>().join("・"), n_all), start: r(p.box_out[g] + SLIDE), end: r(p.box_in[g]) });
            for (k, &(gg, ws)) in av.tiers.iter().rev().enumerate() {
                let last = p.members[gg].iter().map(|&i| p.launch[i] + p.dur[i]).fold(ws, f64::max);
                out.push(Scene { name: format!("雪崩で戻る {}（{}・{} 個）: 最初が離れる〜最後が箱に着く", k + 1, names[gg], p.members[gg].len()), start: r(last), end: r(ws) });
            }
            continue;
        }
        out.push(Scene { name: format!("箱 {} に戻る（{}・{} 個）: 入る〜抜ける", g + 1, names[g], p.members[g].len()), start: r(p.box_out[g] + SLIDE), end: r(p.box_in[g]) });
    }
    let first = (0..G).find(|&g| !p.box_in[g].is_nan()).map_or(v.end, |g| p.box_in[g]);
    out.push(Scene { name: "キャンバス".into(), start: r(first), end: real(v.end, &v.stops, pause) + R_HOLD });
    out
}

/// 合図の種類（GDR-ANIM-029）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CueKind {
    Land,
    Big,
    Box,
    Charge,
    Reveal,
    Finale,
}

impl CueKind {
    pub fn name(self) -> &'static str {
        match self {
            CueKind::Land => "land",
            CueKind::Big => "big",
            CueKind::Box => "box",
            CueKind::Charge => "charge",
            CueKind::Reveal => "reveal",
            CueKind::Finale => "finale",
        }
    }
}

/// 合図 1 つ（実際の時刻・種類・強さ）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub t: f64,
    pub kind: CueKind,
    pub strength: f64,
    /// land・big の行でいちばん大きい図形の番号（置いた順。同じ面積なら先の物。表には書かない。GDR-IO-020）
    pub shape: Option<usize>,
}

/// 合図の決め方（`--parts-cues-*`）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CueCfg {
    /// 着地を 1 行にまとめる幅（雪崩の前の箱・雪崩の中。秒）
    pub merge: f64,
    pub merge_av: f64,
    /// land の強さが 1 になる個数
    pub full: f64,
    /// big にする大きさ（この番号まで。0 で big なし）
    pub big_to: usize,
}

/// 合図の表のオプション（GDR-ANIM-029。`--parts-cues ファイル`・`--no-parts-cues` は表の外）
pub const CUE_PREFIX: &str = "--parts-cues-";
pub const CUE_SPECS: &[crate::opts::Spec] = &[
    crate::opts::Spec { name: "merge", ty: crate::opts::Ty::Num(0.0, 1.0, 0.08), help: "雪崩の前の箱で、着地を 1 行にまとめる幅（秒）" },
    crate::opts::Spec { name: "merge-av", ty: crate::opts::Ty::Num(0.0, 1.0, 0.1), help: "雪崩の中で、着地を 1 行にまとめる幅（秒）" },
    crate::opts::Spec { name: "full", ty: crate::opts::Ty::Num(1.0, 1000.0, 20.0), help: "land の強さが 1 になる個数" },
    crate::opts::Spec { name: "big-to", ty: crate::opts::Ty::Num(0.0, 6.0, 2.0), help: "big にする大きさ（1 特大 … 6 超極小。この番号まで。0 で big なし）" },
    crate::opts::Spec { name: "digits", ty: crate::opts::Ty::Num(1.0, 6.0, 2.0), help: "時刻と強さの小数の桁" },
];

impl CueCfg {
    pub fn from(s: &crate::opts::Set) -> CueCfg {
        CueCfg { merge: s.num("merge"), merge_av: s.num("merge-av"), full: s.num("full"), big_to: s.num("big-to").round() as usize }
    }
}

/// 合図の表の文字（見出しの行と、1 行に 1 つ）
pub fn cue_table(q: &[Cue], digits: usize) -> String {
    cue_text(&q.iter().map(|c| (c.t, c.kind.name(), c.strength)).collect::<Vec<_>>(), digits)
}

/// 合図の表の書式（時刻・種類・強さ。部品箱と野火の燃える音で共有。GDR-IO-023）
pub fn cue_text(rows: &[(f64, &str, f64)], digits: usize) -> String {
    let mut out = String::from("時刻（秒）\t種類\t強さ\n");
    for (t, k, s) in rows {
        out += &format!("{t:.digits$}\t{k}\t{s:.digits$}\n");
    }
    out
}

/// 合図の表（GDR-ANIM-029）。時刻は、その出来事が初めて映るコマの時刻（コマの番号 ÷ 30）。
/// 図形の位置で雪崩の着地が決まるので、図形を受け取る。逆向きの型には使わない
pub fn cues(shapes: &[Shape], w: usize, h: usize, pause: f64, avalanche: Option<&AvTime>, order: Option<&OrderCfg>, full_finale: bool, c: &CueCfg) -> Vec<Cue> {
    let grp = groups(shapes, w, h);
    let areas: Vec<f64> = shapes.iter().map(|s| area(&polygon(&s.e))).collect();
    let p = plan_shapes(&grp, shapes, w, h, avalanche, order);
    let total = frames(&grp, pause, avalanche);
    // コマごとの描く時刻（増える一方）。出来事の時刻 x が初めて映るコマ: 描く時刻が x 以上（strict なら x より大きい）
    let tw: Vec<f64> = (0..total).map(|f| warp(f as f64 / FPS, &p.stops, pause)).collect();
    let first = |x: f64, strict: bool| -> Option<f64> {
        let k = tw.partition_point(|&t| if strict { t <= x } else { t < x });
        (k < total).then(|| k as f64 / FPS)
    };
    let mut out = Vec::new();
    // 着地: land と big を別に、幅の中の着地を 1 行にまとめる
    let in_av = |g: usize| p.av.as_ref().is_some_and(|av| av.tiers.iter().any(|&(gg, _)| gg == g));
    for big in [false, true] {
        let mut ls: Vec<(f64, bool, usize)> = (0..grp.len())
            .filter(|&i| Hype::upto(grp[i], c.big_to) == big)
            .filter_map(|i| first(p.launch[i] + p.dur[i], false).map(|t| (t, in_av(grp[i]), i)))
            .collect();
        ls.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        let mut k = 0;
        while k < ls.len() {
            let (t0, av, _) = ls[k];
            let wd = if av { c.merge_av } else { c.merge };
            let mut j = k + 1;
            while j < ls.len() && (ls[j].0 - t0 < wd - 1e-9 || ls[j].0 == t0) {
                j += 1;
            }
            let n = (j - k) as f64;
            // その行でいちばん大きい図形（同じ面積なら置いた順で先の物）
            let rep = ls[k..j].iter().map(|x| x.2).max_by(|&a, &b| areas[a].total_cmp(&areas[b]).then(b.cmp(&a)));
            out.push(Cue { t: t0, kind: if big { CueKind::Big } else { CueKind::Land }, strength: if big { 1.0 } else { (n / c.full).min(1.0) }, shape: rep });
            k = j;
        }
    }
    for g in 0..G {
        if !p.box_in[g].is_nan() && let Some(t) = first(p.box_in[g], false) {
            out.push(Cue { t, kind: CueKind::Box, strength: 1.0, shape: None });
        }
    }
    let t_full = p.t_sc + SCATTER;
    for (x, strict, kind) in [(p.t_gap, false, CueKind::Charge), (p.t_sc, false, CueKind::Reveal), (t_full, full_finale, CueKind::Finale)] {
        if let Some(t) = first(x, strict) {
            out.push(Cue { t, kind, strength: 1.0, shape: None });
        }
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t).then((a.kind as u8).cmp(&(b.kind as u8))));
    out
}

/// 区切りの時刻の表（実際の時刻）
pub fn scenes(groups: &[usize], pause: f64, avalanche: Option<&AvTime>) -> Vec<Scene> {
    let p = plan_times(groups, avalanche);
    let r = |t: f64| real(t, &p.stops, pause);
    // 止める所から始まる場面は、止める前の時刻から（止めている間はその場面）
    let rs = |t: f64| real(t, &p.stops, pause) - if p.stops.iter().any(|&(q, _)| q == t) { pause } else { 0.0 };
    let names = ["特大", "大", "中", "小", "極小", "超極小"];
    let mut out = Vec::new();
    for g in 0..G {
        if p.members[g].is_empty() || p.box_in[g].is_nan() {
            continue;
        }
        let first = p.members[g].iter().map(|&i| p.launch[i]).fold(f64::MAX, f64::min);
        if let Some(av) = p.av.as_ref().filter(|av| av.g == g) {
            let n_all: usize = av.tiers.iter().map(|&(gg, _)| p.members[gg].len()).sum();
            out.push(Scene { name: format!("まとめた箱（{}・{} 個）: 入る〜抜ける", av.tiers.iter().map(|&(gg, _)| names[gg]).collect::<Vec<_>>().join("・"), n_all), start: r(p.box_in[g]), end: r(p.box_out[g] + SLIDE) });
            for (j, &(gg, ws)) in av.tiers.iter().enumerate() {
                let last = p.members[gg].iter().map(|&i| p.launch[i] + p.dur[i]).fold(ws, f64::max);
                let next = av.tiers.get(j + 1).map_or(last, |t| t.1);
                out.push(Scene { name: format!("雪崩 {}（{}・{} 個。席 {}）: 始まり〜最後が着く {:.1}", j + 1, names[gg], p.members[gg].len(), seat(gg) + 1, r(last)), start: r(ws), end: r(next.max(ws)) });
            }
            let _ = av.land;
            continue;
        }
        let land = p.members[g].iter().map(|&i| p.launch[i] + p.dur[i]).fold(0.0, f64::max);
        out.push(Scene { name: format!("箱 {}（{}・{} 個）: 入る〜抜ける（運び始め {:.1}・最後が着く {:.1}）", g + 1, names[g], p.members[g].len(), r(first), r(land)), start: r(p.box_in[g]), end: r(p.box_out[g] + SLIDE) });
    }
    out.push(Scene { name: "しめの間".into(), start: rs(p.t_gap), end: r(p.t_sc) });
    out.push(Scene { name: "はじける".into(), start: r(p.t_sc), end: rs(p.t_sc + SCATTER) });
    out.push(Scene { name: "完成形（写真）".into(), start: rs(p.t_sc + SCATTER), end: r(p.end) });
    out
}

/// 図形をグループに分ける（面積は評価の絵の面積に対する %）
/// 置いた図形が FINE_FROM を超える数のときは、極小のうち面積 FINE_TH 未満を超極小（6 つ目）に分ける（GDR-ANIM-012）
pub(super) fn fine_group(pct: f64, fine: bool) -> usize {
    let g = group(pct);
    if fine && g == 4 && pct < FINE_TH { 5 } else { g }
}

pub fn groups(shapes: &[Shape], w: usize, h: usize) -> Vec<usize> {
    let fine = shapes.len() > FINE_FROM;
    shapes
        .iter()
        .map(|s| {
            fine_group(area(&polygon(&s.e)) / (w * h) as f64 * 100.0, fine)
        })
        .collect()
}
