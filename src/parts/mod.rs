//! 部品箱の動画（GDR-ANIM-005・006）。描き終えた図形を面積で 5 つの箱に分け、箱から 1 つずつ絵へ運んで完成させ、
//! はじけて元の写真へ。見た目はユーザーと詰めた試作（別のセッションの tmp/parts_proto/parts_proto.rs）の値に合わせる。
//! 図形は画面の座標の凸多角形（楕円は 24 角形）にして、縁をぼかして塗る（着いた図形も飛んでいる図形も同じ描き方）。

use crate::fit::{Geom, Shape};
use crate::hype::{Hype, MeterHide, MeterPos};
use crate::movie::{Open, Sink};
use crate::quiz::{self, Item, Overlay};
use std::f64::consts::PI;

pub mod shot;
pub mod stream;
mod paint;
mod plan;
mod layout;
mod marks;
pub use paint::*;
pub use plan::*;
pub use layout::*;
pub use marks::*;

/// 画面（縦長に固定）と 1 秒のコマの数
pub const W: usize = 720;
pub const H: usize = 1280;
const FPS: f64 = 30.0;
/// 図形の面積（絵の面積に対する %）でグループに分ける境目と、グループの数
const TH: [f64; 4] = [3.0, 0.6, 0.1, 0.03];
pub const G: usize = 6;
/// 6 つ目の大きさ「超極小」の境目（%）と、それを使う図形の数（これを超えるとき。GDR-ANIM-012）
const FINE_TH: f64 = 0.01;
const FINE_FROM: usize = 3000;
/// 文言の席の数（箱 1〜5・しめの間・完成形。GDR-ANIM-006）。超極小の箱は極小の席（GDR-ANIM-012）
pub const SEATS: usize = 7;
const SEAT_GAP: usize = 5;
fn seat(g: usize) -> usize {
    g.min(4)
}
/// 図形の数の上限（箱の中が読めない。GDR-ANIM-005・012）
pub const MAX_SHAPES: usize = 6000;
/// 場面ごとに止める長さの既定（秒）
pub const PAUSE: f64 = 0.5;
/// 文言の基本の組（ユーザーの表。完成形は --answer。GDR-ANIM-006）
pub const QUIZ_TEXTS: [&str; 6] = ["ここで分かったら「ガチ恋！」", "最推し級", "やや推しかな？", "ふつう！", "マ？", "正解は・・・"];

/// 箱の色の候補（名前・色）
const BOXES: [(&str, [f64; 3]); 6] = [
    ("チャコール", [40.0, 44.0, 52.0]),
    ("クリーム", [238.0, 230.0, 212.0]),
    ("ネイビー", [26.0, 38.0, 80.0]),
    ("ミント", [190.0, 214.0, 202.0]),
    ("テラコッタ", [150.0, 80.0, 60.0]),
    ("ラベンダー", [204.0, 196.0, 228.0]),
];
/// 画面の地の色
pub(crate) const PAGE: [f64; 3] = [24.0, 26.0, 31.0];
/// 箱ごとの、運ぶ長さ（秒）・飛ぶ時間（秒）
const SPAN: [f64; G] = [7.0, 8.0, 8.0, 8.0, 10.0, 10.0];
const FLY: [f64; G] = [1.6, 1.3, 1.0, 0.8, 0.7, 0.6];
/// 箱が滑る時間・入ってから運び始めるまでの間・最後が着いてから抜けるまで・最後の箱が抜けた後の間・はじける時間・写真で止める時間
const SLIDE: f64 = 1.0;
const WAIT: f64 = 1.2;
const LEAVE: f64 = 0.6;
const GAP: f64 = 1.2;
const SCATTER: f64 = 2.4;
const HOLD: f64 = 4.0;
/// 完成形で写真が画面いっぱいに広がる時間・切り抜いてよい割合（GDR-ANIM-011）
const ZOOM: f64 = 0.8;
/// 逆向きの型（GDR-ANIM-014）: 始めに写真を見せる長さ・終わる所（今の型の時刻。下地が残っている）・終わりに止める長さ
const R_PHOTO: f64 = 1.5;
const R_END: f64 = 1.0;
const R_HOLD: f64 = 1.8;
/// 題（GDR-ANIM-015）: 縦長で絵の上に空ける帯の高さ・文字の大きさの上限・出す余白の高さの下限
const TITLE_BAND: f64 = 72.0;
const TITLE_FS: f64 = 56.0;
const TITLE_MIN: f64 = 40.0;
const CROP_MAX: f64 = 0.25;
/// 雪崩（GDR-ANIM-008）: 1 つの雪崩の長さ・位置に比例する部分・揺らし・次の雪崩までの間（長さに対する比）
const AV_LEN: f64 = 8.0;
const AV_SPREAD: f64 = 0.85;
const AV_JITTER: f64 = 0.3;
const AV_NEXT: f64 = 0.4;
/// ラベルの帯の高さ・大きな文字の帯の高さ
const LH: usize = 56;
const BH: usize = 120;

/// 動画の材料（評価の大きさ w×h の絵と、置いた順の図形）
pub struct Input<'a> {
    pub shapes: &'a [Shape],
    /// 作風の不透明度
    pub alpha: f64,
    /// 下地の色・元の写真（評価の大きさ）・描いてよい画素
    pub base: [f64; 3],
    pub photo: &'a [f64],
    pub mask: &'a [bool],
    pub w: usize,
    pub h: usize,
    /// 文言（7 つの席。空なら出さない）と、場面ごとに止める長さ（秒）
    pub texts: Option<[String; SEATS]>,
    pub pause: f64,
    /// 雪崩の演出（GDR-ANIM-008）
    pub avalanche: bool,
    /// 横長（1280×720。GDR-ANIM-010）
    pub landscape: bool,
    /// 完成形を答えの文字なしで画面いっぱいの写真にする（クイズの演出。GDR-ANIM-011・016）
    pub full_finale: bool,
    /// 元の解像度の写真（RGB を並べたもの・幅・高さ）。あれば全画面の完成形に使う（GDR-ANIM-013）
    pub hi: Option<(&'a [f64], usize, usize)>,
    /// 逆向きの型（GDR-ANIM-014）
    pub reverse: bool,
    /// 題（上の行と下の行。GDR-ANIM-015）
    pub title: Option<(String, Option<String>)>,
    /// 終わりにはじける（false なら図形はその場で薄れる。時刻は同じ。GDR-ANIM-022）
    pub burst: bool,
    /// 刺激の演出（GDR-ANIM-028）。None なら今の動画のまま
    pub hype: Option<crate::hype::Hype>,
    /// 完成形で止める長さに足す秒（コマの数の倍数。ジングルを鳴り終わるまで見せる。GDR-IO-019）
    pub extra: f64,
    /// 完成形に重ねる文字（GDR-ANIM-030）
    pub finale_text: Option<crate::finale::FinaleText>,
    /// 数字の図形の字形と並び（数字の形で描く。メーターに数字を並べる。GDR-FIT-016）
    pub digit: Option<std::sync::Arc<crate::digit::Digits>>,
    /// 演出の台本の行（`--parts-script`。None は書かなかった = 既定の台本と近道に任せる。GDR-ANIM-040）
    pub script: Option<Vec<crate::scenario::Line>>,
    /// 開始時の下地（画像・動画。GDR-FIT-025）。None は今と同じ地
    pub ground: Option<Ground>,
}

/// 場面の区切り（名前・始まり・終わり。止めた分を含む実際の時刻）
pub struct Scene {
    pub name: String,
    pub start: f64,
    pub end: f64,
}

/// 配置。meter はメーターの場所と帯の高さ（top・bottom は帯を取って箱を縮める。overlay は絵の下の端に重ねる。GDR-ANIM-028）
/// 開始時の下地（GDR-FIT-025）: 画面の大きさの RGB（絵の無い所は、描く場所の中は下地の色・外は今の地の色）と、背景の消え方
#[derive(Clone, Debug)]
pub struct Ground {
    pub px: Vec<f64>,
    /// 下地を残す形（描く場所の中は下地のまま。消えるのは余白だけで、fade は --ground-margin-fade。0 なら余白も残す）
    pub keep: bool,
    /// 背景が消え始める時刻と長さ（秒。動画の時刻）・3 次のなめらかか
    pub start: f64,
    pub fade: f64,
    pub ease: bool,
    /// UI の重ねを現す長さ（秒。ストリーム UI・撃ち込む UI）
    pub ui_in: f64,
}

impl Ground {
    /// 背景が消える長さ（背景を消す形は写真へ移り始める時刻 end までに縮める。残す形は余白の長さのまま）
    pub fn len(&self, end: f64) -> f64 {
        if self.keep { self.fade } else { self.fade_until(end) }
    }

    /// 動画の時刻 v での背景の濃さ（1 = 下地のまま）。残す形で余白の長さが 0 なら、いつも 1
    pub fn k(&self, v: f64, len: f64) -> f64 {
        if self.keep && self.fade <= 0.0 { 1.0 } else { crate::ground::weight(v, self.start, len, self.ease) }
    }

    /// 残す形: 描く場所の中（四角 clip。画素の真ん中で見る）を下地の絵にする
    pub fn paste_inside(&self, buf: &mut [f64], sw: usize, clip: (f64, f64, f64, f64)) {
        for (i, q) in buf.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let (x, y) = ((i % sw) as f64 + 0.5, (i / sw) as f64 + 0.5);
            if x >= clip.0 && x < clip.2 && y >= clip.1 && y < clip.3 {
                q.copy_from_slice(&self.px[i * 3..i * 3 + 3]);
            }
        }
    }

    /// 写真へ移り始める時刻 end までに消えるように縮めた長さ（縮めたら知らせる）
    pub fn fade_until(&self, end: f64) -> f64 {
        let (l, note) = crate::ground::fit_fade(self.start, self.fade, end);
        if let Some(n) = note {
            eprintln!("{n}");
        }
        l
    }

    /// 2 枚の絵 a（下地の上）と b（今の地の上）を、背景の濃さ k で混ぜて out に書く
    pub fn mix(out: &mut [f64], a: &[f64], b: &[f64], k: f64) {
        for ((o, x), y) in out.iter_mut().zip(a).zip(b) {
            *o = x * k + y * (1.0 - k);
        }
    }

    /// UI の重ねの濃さ（始めの ui_in 秒で 0 から 1。3 次のなめらか）
    pub fn ui(&self, v: f64) -> f64 {
        1.0 - crate::ground::weight(v, 0.0, self.ui_in, true)
    }
}

/// 部品箱の動画の UI（GDR-FIT-025 の画面の求め方に使う）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ui {
    Box,
    Stream,
    Shot,
}

/// 部品箱の動画のコマを .mov に書く。区切りの時刻の表を返す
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
    // 雪崩の斜めの位置（図形の中心。0 = 左上・1 = 右下）
    let diag: Vec<f64> = inp.shapes.iter().map(|s| { let (x, y) = s.e.center(); ((x / w + y / h) / 2.0).clamp(0.0, 1.0) }).collect();
    let p = plan(&grp, inp.avalanche.then_some(&diag[..]));
    let pause = inp.pause;
    // 印の桁のスロー（GDR-FIT-016 の追記）: 延びた分だけコマを足す
    let slow_mo = stretch(inp)?;
    let total = if inp.reverse { frames_rev(&grp, pause, inp.avalanche) } else { frames(&grp, pause, inp.avalanche) } + (inp.extra * FPS).round() as usize + slow_mo.as_ref().map_or(0, |s| (s.extra() * FPS).round() as usize);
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
        (crate::movie::resample(hp, hw, hh, tw, th), tw, th, (x0, y0, tw as f64, th as f64))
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

    /// 絵: 地・下地・図形（はじける・はじけない・着いた図形と雪崩）・縁の光・描かない画素・寄り・絵の揺れ（`write` の 1 コマから出した。中身は同じ。GDR-DEV-011）
    fn draw_picture(&self, inp: &Input, t: f64, tr: f64, gk: f64, shk: (f64, f64), buf: &mut [f64], bg: &mut Vec<f64>) {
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

    /// 箱（横に滑って入れ替わる）・ラベル・段の区切り・箱の中の部品・札と箱の縁の光（`write` の 1 コマから出した。中身は同じ。GDR-DEV-011）
    fn draw_boxes(&self, inp: &Input, t: f64, tr: f64, buf: &mut [f64]) {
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
    fn draw_flying(&self, inp: &Input, t: f64, buf: &mut [f64]) {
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

    /// 完成度のメーター（数字の列は ms にコマをまたぐ状態を持つ）（`write` の 1 コマから出した。中身は同じ。GDR-DEV-011）
    fn draw_meter(&self, inp: &Input, t: f64, tr: f64, ms: &mut MeterState, buf: &mut [f64]) {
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

    /// 重ねる物: 題・集中線・大きな文字・完成形・完成形の文字・閃光・画面の揺れ（`write` の 1 コマから出した。中身は同じ。GDR-DEV-011）
    fn draw_overlays(&self, inp: &Input, t: f64, tr: f64, shk: (f64, f64), buf: &mut [f64]) {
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
                        let mut c = crate::movie::bilinear(inp.photo, inp.w, inp.h, (px - rx) / rw * w - 0.5, (py - ry) / rh * h - 0.5);
                        // 元の解像度の絵へ、広がる進み具合で移る（u = 0 は今と同じ。レビュー A-1）
                        if let Some((rp, tw, th, _)) = &fin_src {
                            let d = crate::movie::bilinear(rp, *tw, *th, (px - rx) / rw * *tw as f64 - 0.5, (py - ry) / rh * *th as f64 - 0.5);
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

pub fn write<S: Sink>(inp: &Input, open: impl Open<S>) -> Result<(S::Out, Vec<Scene>), String> {
    let pr = prepare(inp)?;
    let (sw, sh, total) = (pr.sw, pr.sh, pr.total);
    let mut mov = open(sw, sh, total).map_err(|e| format!("部品箱: {e}"))?;
    let mut bytes = vec![0u8; sw * sh * 3];
    let mut buf = vec![0.0; sw * sh * 3];
    let mut cbytes = if pr.confetti.is_some() { vec![0u8; sw * sh * 3] } else { Vec::new() };
    let mut ms = MeterState::default();
    // 開始時の下地（GDR-FIT-025）: 背景は、はじける・写真へ移り始める時刻までに消える
    let g_len = inp.ground.as_ref().map(|g| g.len((0..total).find(|&f| pr.time_of(inp, f).1 >= pr.p.t_sc).unwrap_or(total) as f64 / FPS));
    let mut bg = Vec::new();
    for f in 0..total {
        let (fu, t) = pr.time_of(inp, f);
        for q in buf.as_chunks_mut::<3>().0 {
            q.copy_from_slice(&PAGE);
        }
        // 演出の経過は実際の時刻で数える（止めている間も進む。GDR-ANIM-028）
        let tr = fu;
        // 開始時の下地（GDR-FIT-025）: 今の地と下地の絵を背景の濃さで混ぜる濃さ
        let gk = match (&inp.ground, g_len) {
            (Some(g), Some(l)) => g.k(f as f64 / FPS, l),
            _ => 0.0,
        };
        // 揺れ（GDR-ANIM-028）
        let shk = pr.hy.map_or((0.0, 0.0), |h| shake_offset(h, &pr.grp, &pr.land_r, tr, pr.amp0));
        pr.draw_picture(inp, t, tr, gk, shk, &mut buf, &mut bg);
        pr.draw_boxes(inp, t, tr, &mut buf);
        pr.draw_flying(inp, t, &mut buf);
        pr.draw_meter(inp, t, tr, &mut ms, &mut buf);
        pr.draw_overlays(inp, t, tr, shk, &mut buf);
        for (o, v) in bytes.iter_mut().zip(&buf) {
            *o = v.round().clamp(0.0, 255.0) as u8;
        }
        // 紙吹雪: 答えの始まりから。写しに描いて、出入りの濃さで混ぜる（エフェクトの confetti。GDR-ANIM-028）
        if let (Some(fx), Some(h)) = (&pr.confetti, pr.hyp) {
            let fe = tr - pr.ce;
            if fe >= 0.0 && fe < h.confetti_time {
                let out = |rest: f64| if h.confetti_fade > 0.0 { (rest / h.confetti_fade).clamp(0.0, 1.0) } else { 1.0 };
                let ca = (fe / 0.1).clamp(0.0, 1.0) * out(h.confetti_time - fe).min(out(pr.v_end - tr));
                if ca > 0.0 {
                    cbytes.copy_from_slice(&bytes);
                    fx.draw(&mut cbytes, fe);
                    for (b, c) in bytes.iter_mut().zip(&cbytes) {
                        *b = (*b as f64 * (1.0 - ca) + *c as f64 * ca).round() as u8;
                    }
                }
            }
        }
        mov.push(&bytes).map_err(|e| format!("部品箱: {e}"))?;
    }
    let out = mov.finish().map_err(|e| format!("部品箱: {e}"))?;
    let mut table = if inp.reverse { scenes_rev(&pr.grp, pr.pause, inp.avalanche) } else { scenes(&pr.grp, pr.pause, inp.avalanche) };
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

#[cfg(test)]
mod tests;
