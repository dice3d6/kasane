//! 部品が飛ぶ順の型（GDR-ANIM-056）: 箱 UI の雪崩の段（中・小・極小・超極小）と、ストリーム UI の列の順を、
//! 順の型・始まりの点・範囲の順で決める。図形ごとに順の値 p（0〜1。0 が先）を返す。
//! 表は `--parts-order-*`（両方の UI）と、雪崩の時間の `--parts-avalanche-*`（雪崩だけ）

use super::*;
use crate::opts::{Set, Spec, Ty};
use std::f64::consts::TAU;

pub const PREFIX: &str = "--parts-order-";
/// 順の型の名前（表の順）
pub const PATS: &[&str] = &["auto", "place", "diag", "line", "wave", "scan", "ring", "diamond", "square", "edge", "spiral", "sweep", "petal", "trace", "tiles", "cloud", "random", "bright", "hue", "size"];
pub const SPECS: &[Spec] = &[
    Spec { name: "pattern", ty: Ty::Words(PATS, "auto"), help: "順の型（段ごとにカンマで 4 つまで。auto は雪崩 diag・ストリーム UI place。place 置いた順・diag 右下から斜め・line まっすぐ・wave 波打つ前線・scan 帯ごとの走査・ring 点から丸く・diamond ひし形・square 四角・edge ふちから内へ・spiral 渦巻き・sweep 時計の針・petal 花びら・trace 点を結んだ道・tiles 升目ごとにばらばら・cloud 雲のように・random ばらばら・bright 明るい図形から・hue 色相の順・size 大きい図形から）" },
    Spec { name: "invert", ty: Ty::Words(&["off", "on"], "off"), help: "順を逆にする（段ごとにカンマで 4 つまで）" },
    Spec { name: "at", ty: Ty::Text(""), help: "始まりの点 X,Y を + でつなぐ（16 まで。元の絵の画素か、末尾に % で絵の幅・高さの割合）（空は枠の真ん中）" },
    Spec { name: "at-mode", ty: Ty::Choice(&["near", "seq"], "near"), help: "near 全部の点から同時に・seq 点の順に、その点にいちばん近い図形の組を 1 つずつ" },
    Spec { name: "area", ty: Ty::Text(""), help: "範囲の順。範囲[:順の型] を + でつなぐ（32 まで）。範囲は x,y,r の円・x0,y0,x1,y1 の四角・x,y,x,y,… の多角形（6 つ以上の偶数。元の絵の画素か %）" },
    Spec { name: "rest", ty: Ty::Choice(&["last", "first"], "last"), help: "どの範囲にも入らない図形の組を最後か最初に（area のとき）" },
    Spec { name: "overlap", ty: Ty::Num(0.0, 0.95, 0.0), help: "組（範囲・点の順）どうしの重なり（0 で 1 つずつ順に。area・at-mode seq のとき）" },
    Spec { name: "dir", ty: Ty::Num(0.0, 360.0, 135.0), help: "line・wave の進む向き（度。0 右へ・90 上へ・180 左へ・270 下へ）" },
    Spec { name: "waves", ty: Ty::Num(0.5, 20.0, 3.0), help: "wave の波の数" },
    Spec { name: "amp", ty: Ty::Num(0.0, 0.5, 0.08), help: "wave の波の高さ（枠の長い辺の割合）" },
    Spec { name: "rows", ty: Ty::Num(1.0, 200.0, 8.0), help: "scan の帯の数（整数に丸める）" },
    Spec { name: "axis", ty: Ty::Choice(&["h", "v"], "h"), help: "scan の向き（h 横に 1 行ずつ・v 縦に 1 列ずつ）" },
    Spec { name: "snake", ty: Ty::Choice(&["on", "off"], "on"), help: "scan で帯ごとに向きを返す" },
    Spec { name: "turns", ty: Ty::Num(0.25, 30.0, 3.0), help: "spiral の帯の数（腕 1 本は turns ÷ arms 周する）" },
    Spec { name: "arms", ty: Ty::Num(1.0, 12.0, 1.0), help: "spiral・sweep の腕の数（整数に丸める）" },
    Spec { name: "spin", ty: Ty::Choice(&["cw", "ccw"], "cw"), help: "spiral・sweep・petal の回る向き（見た目の時計回り・反時計回り）" },
    Spec { name: "angle", ty: Ty::Num(0.0, 360.0, 90.0), help: "spiral・sweep・petal の始まりの角度（度。0 右・90 上）" },
    Spec { name: "petals", ty: Ty::Num(2.0, 24.0, 5.0), help: "petal の花びらの数（整数に丸める）" },
    Spec { name: "depth", ty: Ty::Num(0.0, 0.9, 0.4), help: "petal の花びらの深さ" },
    Spec { name: "cells", ty: Ty::Num(2.0, 100.0, 6.0), help: "tiles の長い辺の升目の数（整数に丸める）" },
    Spec { name: "scale", ty: Ty::Num(0.02, 1.0, 0.25), help: "cloud の雲の大きさ（枠の長い辺の割合）" },
    Spec { name: "seed", ty: Ty::Num(0.0, 1e15, 0.0), help: "tiles・cloud・random の種（全体の --seed と別。整数に丸める）" },
    Spec { name: "stretch", ty: Ty::Choice(&["auto", "on", "off"], "auto"), help: "組ごとに順の値を 0〜1 に引き伸ばす（auto は組が 1 つで diag のとき off・ほかは on）" },
    Spec { name: "spacing", ty: Ty::Choice(&["pos", "rank"], "pos"), help: "雪崩の間の取り方（pos 順の値のまま・rank 飛び立つ数を時間で一定に。雪崩だけ）" },
    Spec { name: "group", ty: Ty::Choice(&["none", "size"], "none"), help: "ストリーム UI で、全部を 1 つの順で並べる（none）か、大きさの段ごとに並べる（size。段ごとの型はこのときだけ）（ストリーム UI だけ）" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

pub const AV_PREFIX: &str = "--parts-avalanche-";
pub const AV_SPECS: &[Spec] = &[
    Spec { name: "len", ty: Ty::Num(2.0, 30.0, 8.0), help: "1 つの雪崩の長さ（秒）" },
    Spec { name: "spread", ty: Ty::Num(0.0, 1.0, 0.85), help: "長さのうち、順で散らす割合" },
    Spec { name: "jitter", ty: Ty::Num(0.0, 8.0, 0.3), help: "揺らし（秒）" },
    Spec { name: "next", ty: Ty::Num(0.0, 1.0, 0.4), help: "次の雪崩までの間（長さに対する比）" },
];

pub fn av_defaults() -> Set {
    Set::new(AV_PREFIX, AV_SPECS)
}

/// 雪崩の時間の値（GDR-ANIM-008 の定数が既定）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvTime {
    pub len: f64,
    pub spread: f64,
    pub jitter: f64,
    pub next: f64,
}

impl AvTime {
    /// 表の既定と同じ（テストで使う）
    #[cfg(test)]
    pub const DEFAULT: AvTime = AvTime { len: 8.0, spread: 0.85, jitter: 0.3, next: 0.4 };
    pub fn from(s: &Set) -> AvTime {
        AvTime { len: s.num("len"), spread: s.num("spread"), jitter: s.num("jitter"), next: s.num("next") }
    }
}

/// 順の型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pat {
    Auto,
    Place,
    Diag,
    Line,
    Wave,
    Scan,
    Ring,
    Diamond,
    Square,
    Edge,
    Spiral,
    Sweep,
    Petal,
    Trace,
    Tiles,
    Cloud,
    Random,
    Bright,
    Hue,
    Size,
}

impl Pat {
    fn parse(s: &str) -> Option<Pat> {
        use Pat::*;
        const ALL: [Pat; 20] = [Auto, Place, Diag, Line, Wave, Scan, Ring, Diamond, Square, Edge, Spiral, Sweep, Petal, Trace, Tiles, Cloud, Random, Bright, Hue, Size];
        PATS.iter().position(|&n| n == s.trim()).map(|i| ALL[i])
    }
    fn name(self) -> &'static str {
        PATS[self as usize]
    }
    /// 点を使う型か
    fn uses_at(self) -> bool {
        matches!(self, Pat::Ring | Pat::Diamond | Pat::Square | Pat::Spiral | Pat::Sweep | Pat::Petal | Pat::Trace)
    }
}

/// 表の値ごとに、使う順の型（これが無いのに書いたら誤り）
const USES: &[(&str, &[Pat])] = &[
    ("dir", &[Pat::Line, Pat::Wave]),
    ("waves", &[Pat::Wave]),
    ("amp", &[Pat::Wave]),
    ("rows", &[Pat::Scan]),
    ("axis", &[Pat::Scan]),
    ("snake", &[Pat::Scan]),
    ("turns", &[Pat::Spiral]),
    ("arms", &[Pat::Spiral, Pat::Sweep]),
    ("spin", &[Pat::Spiral, Pat::Sweep, Pat::Petal]),
    ("angle", &[Pat::Spiral, Pat::Sweep, Pat::Petal]),
    ("petals", &[Pat::Petal]),
    ("depth", &[Pat::Petal]),
    ("cells", &[Pat::Tiles]),
    ("scale", &[Pat::Cloud]),
    ("seed", &[Pat::Tiles, Pat::Cloud, Pat::Random]),
];

/// 座標 1 つ（元の絵の画素か、% の割合）
#[derive(Clone, Copy, Debug, PartialEq)]
enum C {
    Px(f64),
    Pct(f64),
}

impl C {
    fn parse(s: &str) -> Option<C> {
        let t = s.trim();
        let (v, pct) = match t.strip_suffix('%') {
            Some(v) => (v.trim(), true),
            None => (t, false),
        };
        let x: f64 = v.parse().ok().filter(|x: &f64| x.is_finite())?;
        Some(if pct { C::Pct(x) } else { C::Px(x) })
    }
    /// 評価の座標に（元の大きさ o・評価の大きさ e）
    fn at(self, o: usize, e: usize) -> f64 {
        match self {
            C::Px(x) => x * e as f64 / o as f64,
            C::Pct(p) => p / 100.0 * e as f64,
        }
    }
}

fn nums(t: &str) -> Option<Vec<C>> {
    t.split(',').map(C::parse).collect()
}

/// 範囲の形（評価の座標）
#[derive(Clone, Debug, PartialEq)]
pub enum Area {
    Circle { x: f64, y: f64, r: f64 },
    Rect { x0: f64, y0: f64, x1: f64, y1: f64 },
    Poly(Vec<(f64, f64)>),
}

impl Area {
    fn contains(&self, x: f64, y: f64) -> bool {
        match self {
            Area::Circle { x: cx, y: cy, r } => (x - cx).powi(2) + (y - cy).powi(2) <= r * r,
            Area::Rect { x0, y0, x1, y1 } => x >= *x0 && x <= *x1 && y >= *y0 && y <= *y1,
            Area::Poly(p) => crate::mask::inside(std::slice::from_ref(p), x, y),
        }
    }
    /// 外接の四角（x0・y0・x1・y1）
    fn bbox(&self) -> [f64; 4] {
        match self {
            Area::Circle { x, y, r } => [x - r, y - r, x + r, y + r],
            Area::Rect { x0, y0, x1, y1 } => [*x0, *y0, *x1, *y1],
            Area::Poly(p) => p.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, &(x, y)| [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]),
        }
    }
}

/// 範囲 1 つ（形と、その中の順の型）。コードでは「範囲の順」の範囲を Zone と呼ぶ（`--region` の範囲・面積の area と紛れるため。GDR-DEV-008）
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub area: Area,
    pub pat: Option<Pat>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stretch {
    Auto,
    On,
    Off,
}

/// 順の決め方（座標は評価の大きさ）
#[derive(Clone, Debug, PartialEq)]
pub struct OrderCfg {
    pub pats: Vec<Pat>,
    pub inv: Vec<bool>,
    pub at: Vec<(f64, f64)>,
    pub seq: bool,
    pub zones: Vec<Zone>,
    pub rest_first: bool,
    pub overlap: f64,
    pub dir: f64,
    pub waves: f64,
    pub amp: f64,
    pub rows: usize,
    pub axis_v: bool,
    pub snake: bool,
    pub turns: f64,
    pub arms: f64,
    pub cw: bool,
    pub angle: f64,
    pub petals: f64,
    pub depth: f64,
    pub cells: usize,
    pub scale: f64,
    pub seed: u64,
    pub stretch: Stretch,
    pub rank: bool,
    pub group: bool,
}

const MAX_AT: usize = 16;
const MAX_ZONES: usize = 32;
const MAX_TIERS: usize = 4;

/// 点の文字を読む（座標のまま）
fn parse_at(t: &str) -> Result<Vec<(C, C)>, String> {
    if t.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for p in t.split('+') {
        let v = nums(p).filter(|v| v.len() == 2).ok_or(format!("{PREFIX}at は X,Y を + でつなぎます（元の絵の画素か、末尾に %）: {p}"))?;
        out.push((v[0], v[1]));
    }
    if out.len() > MAX_AT {
        return Err(format!("{PREFIX}at の点は {MAX_AT} までです（今は {} 個）", out.len()));
    }
    Ok(out)
}

/// 範囲の文字を読む（形の座標・順の型）
fn parse_area(t: &str) -> Result<Vec<(Vec<C>, Option<Pat>)>, String> {
    if t.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for z in t.split('+') {
        let (c, p) = match z.split_once(':') {
            Some((c, p)) => {
                let pat = Pat::parse(p).filter(|&q| q != Pat::Auto).ok_or(format!("{PREFIX}area の範囲の順の型は {} のどれかです: {z}", PATS[1..].join("・")))?;
                (c, Some(pat))
            }
            None => (z, None),
        };
        let v = nums(c).ok_or(format!("{PREFIX}area の範囲の数が読めません: {z}"))?;
        if !(v.len() == 3 || v.len() == 4 || (v.len() >= 6 && v.len() % 2 == 0)) {
            return Err(format!("{PREFIX}area の範囲は x,y,r（円）・x0,y0,x1,y1（四角）・x,y,x,y,…（6 つ以上の偶数の多角形）です（今は {} 個）: {z}", v.len()));
        }
        out.push((v, p));
    }
    if out.len() > MAX_ZONES {
        return Err(format!("{PREFIX}area の範囲は {MAX_ZONES} までです（今は {} 個）", out.len()));
    }
    Ok(out)
}

fn words(s: &Set, name: &str) -> Vec<String> {
    s.str(name).split(',').map(|x| x.trim().to_string()).collect()
}

impl OrderCfg {
    /// 表の値から（元の絵の大きさ ow×oh・評価の大きさ w×h）。範囲の形の誤りもここで出す
    pub fn from(s: &Set, ow: usize, oh: usize, w: usize, h: usize) -> Result<OrderCfg, String> {
        let pats: Vec<Pat> = words(s, "pattern").iter().map(|x| Pat::parse(x).unwrap()).collect();
        let inv: Vec<bool> = words(s, "invert").iter().map(|x| x == "on").collect();
        for (n, l) in [("pattern", pats.len()), ("invert", inv.len())] {
            if l > MAX_TIERS {
                return Err(format!("{PREFIX}{n} は段ごとに {MAX_TIERS} つまで（中・小・極小・超極小）です（今は {l} 個）"));
            }
        }
        let at: Vec<(f64, f64)> = parse_at(s.str("at"))?.into_iter().map(|(x, y)| (x.at(ow, w), y.at(oh, h))).collect();
        let long = w.max(h);
        let lo = ow.max(oh);
        let mut zones = Vec::new();
        for (v, pat) in parse_area(s.str("area"))? {
            let area = match v.len() {
                3 => {
                    let r = match v[2] {
                        C::Px(r) => r * long as f64 / lo as f64,
                        C::Pct(p) => p / 100.0 * long as f64,
                    };
                    if r <= 0.0 {
                        return Err(format!("{PREFIX}area の円の半径は 0 より大きくします: {}", fmt_c(&v)));
                    }
                    Area::Circle { x: v[0].at(ow, w), y: v[1].at(oh, h), r }
                }
                4 => {
                    let (a, b, c, d) = (v[0].at(ow, w), v[1].at(oh, h), v[2].at(ow, w), v[3].at(oh, h));
                    if a == c || b == d {
                        return Err(format!("{PREFIX}area の四角に面積がありません: {}", fmt_c(&v)));
                    }
                    Area::Rect { x0: a.min(c), y0: b.min(d), x1: a.max(c), y1: b.max(d) }
                }
                _ => {
                    let p: Vec<(f64, f64)> = v.chunks(2).map(|q| (q[0].at(ow, w), q[1].at(oh, h))).collect();
                    let a2: f64 = (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum();
                    if a2.abs() < 1e-9 {
                        return Err(format!("{PREFIX}area の多角形に面積がありません: {}", fmt_c(&v)));
                    }
                    Area::Poly(p)
                }
            };
            let b = area.bbox();
            if b[2] < 0.0 || b[3] < 0.0 || b[0] > w as f64 || b[1] > h as f64 {
                return Err(format!("{PREFIX}area の範囲が全部、絵の外です: {}", fmt_c(&v)));
            }
            zones.push(Zone { area, pat });
        }
        Ok(OrderCfg {
            pats,
            inv,
            at,
            seq: s.str("at-mode") == "seq",
            zones,
            rest_first: s.str("rest") == "first",
            overlap: s.num("overlap"),
            dir: s.num("dir"),
            waves: s.num("waves"),
            amp: s.num("amp"),
            rows: s.num("rows").round().max(1.0) as usize,
            axis_v: s.str("axis") == "v",
            snake: s.str("snake") == "on",
            turns: s.num("turns"),
            arms: s.num("arms").round().max(1.0),
            cw: s.str("spin") == "cw",
            angle: s.num("angle"),
            petals: s.num("petals").round(),
            depth: s.num("depth"),
            cells: s.num("cells").round().max(2.0) as usize,
            scale: s.num("scale"),
            seed: s.num("seed").round() as u64,
            stretch: match s.str("stretch") {
                "on" => Stretch::On,
                "off" => Stretch::Off,
                _ => Stretch::Auto,
            },
            rank: s.str("spacing") == "rank",
            group: s.str("group") == "size",
        })
    }
}

fn fmt_c(v: &[C]) -> String {
    v.iter().map(|c| match c {
        C::Px(x) => format!("{x}"),
        C::Pct(p) => format!("{p}%"),
    }).collect::<Vec<_>>().join(",")
}

/// 書き方の検査（引数を読み終えた後。stream はストリーム UI・avalanche は雪崩か）。値の形・使う型の無い値・組み合わせ
pub fn check(s: &Set, av: &Set, stream: bool, avalanche: bool) -> Result<(), String> {
    if let Some(k) = av.given()
        && !avalanche
    {
        return Err(format!("{k} は雪崩（--parts-avalanche・--parts-quiz・--parts-texts quiz・--parts-reverse の既定）と一緒に使います"));
    }
    let Some(k) = s.given() else { return Ok(()) };
    if !stream && !avalanche {
        return Err(format!("{k} は雪崩（--parts-avalanche など）かストリーム UI（--parts-ui stream）と一緒に使います"));
    }
    if stream && s.is_given("spacing") {
        return Err(format!("{PREFIX}spacing は雪崩だけで使います（ストリーム UI は順だけが効く）"));
    }
    if !stream && s.is_given("group") {
        return Err(format!("{PREFIX}group はストリーム UI（--parts-ui stream）だけで使います（雪崩はいつも大きさの段ごと）"));
    }
    let auto = if stream { Pat::Place } else { Pat::Diag };
    let res = |p: Pat| if p == Pat::Auto { auto } else { p };
    let n_pat = s.str("pattern").split(',').count();
    let n_inv = s.str("invert").split(',').count();
    for (n, l) in [("pattern", n_pat), ("invert", n_inv)] {
        if l > MAX_TIERS {
            return Err(format!("{PREFIX}{n} は段ごとに {MAX_TIERS} つまで（中・小・極小・超極小）です（今は {l} 個）"));
        }
        if stream && l > 1 && s.str("group") != "size" {
            return Err(format!("{PREFIX}{n} を段ごとにカンマで分けるのは、ストリーム UI では {PREFIX}group size のときだけです（既定の none は全部を 1 つの順で並べる）"));
        }
    }
    let at = parse_at(s.str("at"))?;
    let zones = parse_area(s.str("area"))?;
    let mut used: Vec<Pat> = words(s, "pattern").iter().map(|x| res(Pat::parse(x).unwrap())).collect();
    used.extend(zones.iter().filter_map(|z| z.1));
    let seq = s.str("at-mode") == "seq";
    for (name, ps) in USES {
        if s.is_given(name) && !used.iter().any(|u| ps.contains(u)) {
            return Err(format!("{PREFIX}{name} は順の型 {} と一緒に使います（--parts-order-pattern か --parts-order-area の :型）", ps.iter().map(|p| p.name()).collect::<Vec<_>>().join("・")));
        }
    }
    if s.is_given("at") && !seq && !used.iter().any(|u| u.uses_at()) {
        return Err(format!("{PREFIX}at は点を使う順の型（ring・diamond・square・spiral・sweep・petal・trace）か {PREFIX}at-mode seq と一緒に使います"));
    }
    if seq && at.len() < 2 {
        return Err(format!("{PREFIX}at-mode seq は点を 2 つ以上書きます（{PREFIX}at に X,Y+X,Y…）"));
    }
    if seq && !zones.is_empty() {
        return Err(format!("{PREFIX}at-mode seq と {PREFIX}area は一緒に使えません（組はどちらか 1 つ）"));
    }
    if used.contains(&Pat::Trace) {
        if seq {
            return Err(format!("{PREFIX}at-mode seq は順の型 trace と一緒に使えません（trace は点を道として使う）"));
        }
        if at.len() < 2 {
            return Err(format!("順の型 trace は {PREFIX}at に点を 2 つ以上書きます（X,Y+X,Y…）"));
        }
    }
    if s.is_given("rest") && zones.is_empty() {
        return Err(format!("{PREFIX}rest は {PREFIX}area と一緒に使います"));
    }
    if s.is_given("overlap") && zones.is_empty() && !seq {
        return Err(format!("{PREFIX}overlap は {PREFIX}area か {PREFIX}at-mode seq と一緒に使います"));
    }
    Ok(())
}

/// 枠（x0・y0・x1・y1）
type Frame = [f64; 4];

/// 図形 1 つの材料（中心・色・面積・番号）
#[derive(Clone, Copy)]
struct Item {
    x: f64,
    y: f64,
    color: [f64; 3],
    area: f64,
    i: usize,
}

/// 点 a から b への見た目の角度（右から反時計回り。ラジアン）
fn screen_angle(dx: f64, dy: f64) -> f64 {
    (-dy).atan2(dx)
}

impl OrderCfg {
    /// 角度 θ（angle から spin の向きに。0〜2π）
    fn theta(&self, dx: f64, dy: f64) -> f64 {
        let a = screen_angle(dx, dy);
        let s = self.angle.to_radians();
        (if self.cw { s - a } else { a - s }).rem_euclid(TAU)
    }

    /// 1 つの組の図形の生の順の値（0〜1 に clamp 済み）
    fn raw(&self, pat: Pat, f: Frame, pts: &[(f64, f64)], items: &[Item]) -> Vec<f64> {
        let (fw, fh) = ((f[2] - f[0]).max(1e-9), (f[3] - f[1]).max(1e-9));
        let long = fw.max(fh);
        let corners = [(f[0], f[1]), (f[2], f[1]), (f[0], f[3]), (f[2], f[3])];
        let cl = |it: &Item| (it.x.clamp(f[0], f[2]), it.y.clamp(f[1], f[3]));
        let rmax = |m: &dyn Fn(f64, f64) -> f64| pts.iter().flat_map(|&(a, b)| corners.iter().map(move |&(x, y)| (x - a, y - b))).map(|(x, y)| m(x, y)).fold(0.0, f64::max).max(1e-9);
        let near = |x: f64, y: f64| *pts.iter().min_by(|a, b| (x - a.0).hypot(y - a.1).total_cmp(&(x - b.0).hypot(y - b.1))).unwrap();
        let eu = |a: f64, b: f64| a.hypot(b);
        let man = |a: f64, b: f64| a.abs() + b.abs();
        let che = |a: f64, b: f64| a.abs().max(b.abs());
        let dist = |m: &dyn Fn(f64, f64) -> f64| -> Vec<f64> {
            let r = rmax(m);
            items.iter().map(|it| { let (x, y) = cl(it); pts.iter().map(|&(a, b)| m(x - a, y - b)).fold(f64::INFINITY, f64::min) / r }).collect()
        };
        let lin = |v: Vec<f64>, lo: f64, hi: f64| -> Vec<f64> { let d = (hi - lo).max(1e-12); v.into_iter().map(|x| (x - lo) / d).collect() };
        let v: Vec<f64> = match pat {
            Pat::Auto | Pat::Diag => items.iter().map(|it| 1.0 - ((it.x - f[0]) / fw + (it.y - f[1]) / fh) / 2.0).collect(),
            Pat::Place => {
                let k = items.len();
                let mut o: Vec<usize> = (0..k).collect();
                o.sort_by_key(|&j| items[j].i);
                let mut v = vec![0.0; k];
                for (r, &j) in o.iter().enumerate() {
                    v[j] = if k > 1 { r as f64 / (k - 1) as f64 } else { 0.0 };
                }
                v
            }
            Pat::Line | Pat::Wave => {
                let a = self.dir.to_radians();
                let (ca, sa) = (a.cos(), a.sin());
                let u = |x: f64, y: f64| x * ca - y * sa;
                let pv = |x: f64, y: f64| x * sa + y * ca;
                let (ulo, uhi) = corners.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &(x, y)| (l.min(u(x, y)), h.max(u(x, y))));
                if pat == Pat::Line {
                    lin(items.iter().map(|it| { let (x, y) = cl(it); u(x, y) }).collect(), ulo, uhi)
                } else {
                    let (vlo, vhi) = corners.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &(x, y)| (l.min(pv(x, y)), h.max(pv(x, y))));
                    let am = self.amp * long;
                    lin(items.iter().map(|it| { let (x, y) = cl(it); u(x, y) + am * (TAU * self.waves * (pv(x, y) - vlo) / (vhi - vlo).max(1e-12)).sin() }).collect(), ulo - am, uhi + am)
                }
            }
            Pat::Scan => {
                let rows = self.rows as f64;
                items.iter().map(|it| {
                    let (x, y) = cl(it);
                    let (along, across) = if self.axis_v { ((y - f[1]) / fh, (x - f[0]) / fw) } else { ((x - f[0]) / fw, (y - f[1]) / fh) };
                    let r = (across * rows).floor().clamp(0.0, rows - 1.0);
                    let u = if self.snake && (r as usize) % 2 == 1 { 1.0 - along } else { along };
                    (r + u) / rows
                }).collect()
            }
            Pat::Ring => dist(&eu),
            Pat::Diamond => dist(&man),
            Pat::Square => dist(&che),
            Pat::Edge => {
                let half = (fw.min(fh) / 2.0).max(1e-9);
                items.iter().map(|it| { let (x, y) = cl(it); (x - f[0]).min(f[2] - x).min(y - f[1]).min(f[3] - y) / half }).collect()
            }
            Pat::Spiral | Pat::Sweep | Pat::Petal => {
                let r = rmax(&eu);
                items.iter().map(|it| {
                    let (x, y) = cl(it);
                    let c = near(x, y);
                    let (dx, dy) = (x - c.0, y - c.1);
                    let th = self.theta(dx, dy);
                    let rh = (eu(dx, dy) / r).min(1.0);
                    match pat {
                        Pat::Spiral => {
                            let phi = (self.arms * th / TAU).rem_euclid(1.0);
                            ((rh * self.turns - phi).floor() + phi + 1.0) / (self.turns + 1.0)
                        }
                        Pat::Sweep => (self.arms * th / TAU).rem_euclid(1.0),
                        _ => rh * (1.0 - self.depth) / (1.0 + self.depth * (self.petals * th).cos()),
                    }
                }).collect()
            }
            Pat::Trace => {
                let segs: Vec<f64> = pts.windows(2).map(|s| (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1)).collect();
                let total: f64 = segs.iter().sum();
                items.iter().map(|it| {
                    let (x, y) = cl(it);
                    let (mut acc, mut best) = (0.0, (f64::INFINITY, 0.0));
                    for (k, s) in pts.windows(2).enumerate() {
                        let (vx, vy) = (s[1].0 - s[0].0, s[1].1 - s[0].1);
                        let l2 = vx * vx + vy * vy;
                        let t = if l2 > 0.0 { (((x - s[0].0) * vx + (y - s[0].1) * vy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                        let d = (x - s[0].0 - t * vx).hypot(y - s[0].1 - t * vy);
                        if d < best.0 {
                            best = (d, acc + t * segs[k]);
                        }
                        acc += segs[k];
                    }
                    if total > 0.0 { best.1 / total } else { 0.0 }
                }).collect()
            }
            Pat::Tiles => {
                let cw = long / self.cells as f64;
                let (nx, ny) = ((fw / cw).ceil().max(1.0) as usize, (fh / cw).ceil().max(1.0) as usize);
                let mut order: Vec<usize> = (0..nx * ny).collect();
                let key = |c: usize| crate::rng::hash01(self.seed, c as u64, 0x71);
                order.sort_by(|&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
                let mut rank = vec![0usize; nx * ny];
                for (r, &c) in order.iter().enumerate() {
                    rank[c] = r;
                }
                items.iter().map(|it| {
                    let (x, y) = cl(it);
                    let (i, j) = ((((x - f[0]) / cw).floor() as usize).min(nx - 1), (((y - f[1]) / cw).floor() as usize).min(ny - 1));
                    let (u, v) = (((x - f[0]) / cw - i as f64).clamp(0.0, 1.0), ((y - f[1]) / cw - j as f64).clamp(0.0, 1.0));
                    (rank[j * nx + i] as f64 + 1.0 - (u + v) / 2.0) / (nx * ny) as f64
                }).collect()
            }
            Pat::Cloud => {
                let g = (long * self.scale).max(1e-9);
                let val = |i: u64, j: u64| crate::rng::hash01(self.seed, i.wrapping_mul(1 << 20) ^ j, 0x73);
                let sm = |t: f64| t * t * (3.0 - 2.0 * t);
                items.iter().map(|it| {
                    let (x, y) = cl(it);
                    let (fx, fy) = ((x - f[0]) / g, (y - f[1]) / g);
                    let (i, j) = (fx.floor(), fy.floor());
                    let (u, v) = (sm(fx - i), sm(fy - j));
                    let (i, j) = (i as u64, j as u64);
                    let a = val(i, j) * (1.0 - u) + val(i + 1, j) * u;
                    let b = val(i, j + 1) * (1.0 - u) + val(i + 1, j + 1) * u;
                    a * (1.0 - v) + b * v
                }).collect()
            }
            Pat::Random => items.iter().map(|it| crate::rng::hash01(self.seed, it.i as u64, 0x75)).collect(),
            Pat::Bright => items.iter().map(|it| 1.0 - lum(it.color) / 255.0).collect(),
            Pat::Hue => items.iter().map(|it| hue(it.color).max(0.0)).collect(),
            Pat::Size => {
                let la: Vec<f64> = items.iter().map(|it| it.area.max(1e-12).ln()).collect();
                let (lo, hi) = la.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &v| (l.min(v), h.max(v)));
                if hi - lo < 1e-12 { vec![0.0; items.len()] } else { la.iter().map(|&v| 1.0 - (v - lo) / (hi - lo)).collect() }
            }
        };
        v.into_iter().map(|x| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 }).collect()
    }
}

/// 今の雪崩の順の値（GDR-ANIM-008: 1 − 斜めの位置。何も付けないときの道。式は前と同じ）
pub fn diag_values(shapes: &[Shape], w: usize, h: usize) -> Vec<f64> {
    let (wf, hf) = (w as f64, h as f64);
    shapes.iter().map(|s| { let (x, y) = s.e.center(); 1.0 - ((x / wf + y / hf) / 2.0).clamp(0.0, 1.0) }).collect()
}

/// 段ごとの順の値。grp は図形の大きさの段の番号（ストリーム UI の group none では全部 0）、tier(g) はその段の
/// pattern・invert の番号（None の段は動かさない。値は 1）、auto は型 auto の中身、rank は spacing rank を効かせるか
pub fn values(shapes: &[Shape], w: usize, h: usize, grp: &[usize], tier: impl Fn(usize) -> Option<usize>, cfg: &OrderCfg, auto: Pat) -> Vec<f64> {
    let n = shapes.len();
    let full: Frame = [0.0, 0.0, w as f64, h as f64];
    let items: Vec<Item> = shapes.iter().enumerate().map(|(i, s)| { let (x, y) = s.e.center(); Item { x, y, color: s.color, area: area(&polygon(&s.e)), i } }).collect();
    // 1. 組分け: 範囲（中心が入る最初の範囲・残り）か、点のなわばりか、1 組
    let nz = cfg.zones.len();
    let set_of = |it: &Item| -> usize {
        if nz > 0 {
            cfg.zones.iter().position(|z| z.area.contains(it.x, it.y)).unwrap_or(nz)
        } else if cfg.seq {
            (0..cfg.at.len()).min_by(|&a, &b| (it.x - cfg.at[a].0).hypot(it.y - cfg.at[a].1).total_cmp(&(it.x - cfg.at[b].0).hypot(it.y - cfg.at[b].1))).unwrap()
        } else {
            0
        }
    };
    let sets: Vec<usize> = items.iter().map(set_of).collect();
    // 組の順（範囲は書いた順・残りは rest で最後か最初・点は書いた順）。図形が 1 つでも入る組だけを数える（全部の段を通して）
    let mut ids: Vec<usize> = if nz > 0 {
        let mut v: Vec<usize> = (0..nz).collect();
        if cfg.rest_first { v.insert(0, nz) } else { v.push(nz) }
        v
    } else if cfg.seq {
        (0..cfg.at.len()).collect()
    } else {
        vec![0]
    };
    ids.retain(|&id| (0..n).any(|i| tier(grp[i]).is_some() && sets[i] == id));
    let k_all = ids.len().max(1);
    let band = |id: usize| ids.iter().position(|&x| x == id).unwrap_or(0);
    let lw = 1.0 / (k_all as f64 - cfg.overlap * (k_all as f64 - 1.0));
    let mut p = vec![1.0; n];
    let mut gs: Vec<usize> = grp.iter().copied().filter(|&g| tier(g).is_some()).collect();
    gs.sort_unstable();
    gs.dedup();
    for &g in &gs {
        let t = tier(g).unwrap();
        let pick = |v: &[Pat]| v[t.min(v.len() - 1)];
        let inv = cfg.inv[t.min(cfg.inv.len() - 1)];
        let mut idx_all = Vec::new();
        for &id in &ids {
            let idx: Vec<usize> = (0..n).filter(|&i| grp[i] == g && sets[i] == id).collect();
            if idx.is_empty() {
                continue;
            }
            // 2. 型と枠。範囲の中は範囲の外接の四角・型は範囲の :型 か段の型。点の既定は枠の真ん中（範囲の中でも書いた点は同じ）
            let (pat, frame) = match cfg.zones.get(id) {
                Some(z) => (z.pat.unwrap_or(pick(&cfg.pats)), z.area.bbox()),
                None => (pick(&cfg.pats), full),
            };
            let pat = if pat == Pat::Auto { auto } else { pat };
            let pts: Vec<(f64, f64)> = if cfg.seq {
                vec![cfg.at[id]]
            } else if cfg.at.is_empty() {
                vec![((frame[0] + frame[2]) / 2.0, (frame[1] + frame[3]) / 2.0)]
            } else {
                cfg.at.clone()
            };
            let sub: Vec<Item> = idx.iter().map(|&i| items[i]).collect();
            let mut v = cfg.raw(pat, frame, &pts, &sub);
            // 3. 引き伸ばし（組ごと）
            let on = match cfg.stretch {
                Stretch::On => true,
                Stretch::Off => false,
                Stretch::Auto => !(k_all == 1 && pat == Pat::Diag),
            };
            if on {
                let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &x| (l.min(x), h.max(x)));
                if hi - lo > 1e-12 {
                    for x in v.iter_mut() {
                        *x = (*x - lo) / (hi - lo);
                    }
                }
            }
            // 4. 逆（組ごと）・5. 組の区間
            let k = band(id) as f64;
            for (j, &i) in idx.iter().enumerate() {
                let q = if inv { 1.0 - v[j] } else { v[j] };
                p[i] = if k_all > 1 { k * lw * (1.0 - cfg.overlap) + q * lw } else { q };
            }
            idx_all.extend(idx);
        }
        // 6. 順位（段の全体で）
        if cfg.rank {
            let m = idx_all.len();
            let mut o = idx_all.clone();
            o.sort_by(|&a, &b| p[a].total_cmp(&p[b]).then(a.cmp(&b)));
            for (r, &i) in o.iter().enumerate() {
                p[i] = if m > 1 { r as f64 / (m - 1) as f64 } else { 0.0 };
            }
        }
    }
    p.into_iter().map(|x| x.clamp(0.0, 1.0)).collect()
}

/// 雪崩の段の番号（中 = 0・小 = 1・極小 = 2・超極小 = 3。特大・大は雪崩に入らない）
pub fn av_tier(g: usize) -> Option<usize> {
    (g >= 2).then(|| g - 2)
}

/// 雪崩の順の値（設定が無ければ今の斜め）
pub fn av_values(shapes: &[Shape], w: usize, h: usize, cfg: Option<&OrderCfg>) -> Vec<f64> {
    match cfg {
        None => diag_values(shapes, w, h),
        Some(c) => values(shapes, w, h, &groups(shapes, w, h), av_tier, c, Pat::Diag),
    }
}

/// ストリーム UI の列の順（列の k 番目の図形の番号）。既定の group none は (順の値, 番号)、group size は (大きさの段, 順の値, 番号) の小さい順
pub fn stream_order(shapes: &[Shape], w: usize, h: usize, cfg: &OrderCfg) -> Vec<usize> {
    let grp: Vec<usize> = if cfg.group { groups(shapes, w, h) } else { vec![0; shapes.len()] };
    let tier = |g: usize| Some(if !cfg.group || g <= 2 { 0 } else { g - 2 });
    let p = values(shapes, w, h, &grp, tier, cfg, Pat::Place);
    let mut idx: Vec<usize> = (0..shapes.len()).collect();
    idx.sort_by(|&a, &b| grp[a].cmp(&grp[b]).then(p[a].total_cmp(&p[b])).then(a.cmp(&b)));
    idx
}

/// 雪崩の段の数より多く並べた pattern・invert を知らせる文（使わなかった分）
pub fn unused_note(cfg: &OrderCfg, tiers: usize) -> Option<String> {
    let m = cfg.pats.len().max(cfg.inv.len());
    (m > tiers.max(1)).then(|| format!("{PREFIX}pattern・invert の {} つ目から後は使いません（段は {tiers} つ）", tiers.max(1) + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Ellipse;

    fn sh(x: f64, y: f64, r: f64, color: [f64; 3]) -> Shape {
        Shape { e: Geom::Ellipse(Ellipse { x, y, rx: r, ry: r, a: 0.0 }), color, delta: 0.0 }
    }

    /// 表の値から（元の絵と評価の大きさは同じ 100×100）
    fn cfg(args: &[(&str, &str)]) -> OrderCfg {
        let mut s = defaults();
        for (k, v) in args {
            s.force(k, v).unwrap();
        }
        OrderCfg::from(&s, 100, 100, 100, 100).unwrap()
    }

    /// 1 段だけの順の値
    fn one(shapes: &[Shape], c: &OrderCfg, auto: Pat) -> Vec<f64> {
        values(shapes, 100, 100, &vec![0; shapes.len()], |_| Some(0), c, auto)
    }

    fn grid() -> Vec<Shape> {
        (0..100).map(|k| sh(5.0 + 10.0 * (k % 10) as f64, 5.0 + 10.0 * (k / 10) as f64, 1.0, [(k * 2) as f64, 100.0, 50.0])).collect()
    }

    #[test]
    fn av_time_default() {
        assert_eq!(AvTime::from(&av_defaults()), AvTime::DEFAULT);
    }

    #[test]
    fn default_is_old_diag() {
        // 何も付けない・pattern diag を付けた雪崩は、今の式 1 − 斜めの位置と同じ（枠の外の図形も。GDR-ANIM-008）
        let s = vec![sh(-3.0, 50.0, 1.0, [0.0; 3]), sh(10.0, 20.0, 1.0, [0.0; 3]), sh(99.0, 120.0, 1.0, [0.0; 3])];
        let old: Vec<f64> = s.iter().map(|q| { let (x, y) = q.e.center(); 1.0 - ((x / 100.0 + y / 100.0) / 2.0).clamp(0.0, 1.0) }).collect();
        assert_eq!(diag_values(&s, 100, 100), old);
        assert_eq!(one(&s, &cfg(&[("pattern", "diag")]), Pat::Diag), old);
        assert_eq!(one(&s, &cfg(&[]), Pat::Diag), old);
    }

    #[test]
    fn every_pattern_in_range() {
        // どの型でも 0〜1（枠の外の図形・図形 1 つ・同じ位置だけ）
        let mut s = grid();
        s.push(sh(-20.0, 130.0, 1.0, [0.0; 3]));
        for &p in &PATS[1..] {
            let at = if p == "trace" { "10,10+90,90" } else { "30,40+70%,60%" };
            let c = cfg(&[("pattern", p), ("at", at)]);
            for set in [&s[..], &s[..1], &vec![s[3]; 4][..]] {
                let v = one(set, &c, Pat::Diag);
                assert!(v.iter().all(|x| (0.0..=1.0).contains(x)), "{p}: {v:?}");
            }
            // 引き伸ばすと、ばらつく型は 0 と 1 に届く（組が 1 つの diag は引き伸ばさない。size は格子の図形が同じ大きさ）
            if p == "diag" || p == "size" {
                continue;
            }
            let v = one(&s, &c, Pat::Diag);
            let (lo, hi) = v.iter().fold((9.0f64, -9.0f64), |(l, h), &x| (l.min(x), h.max(x)));
            assert!(lo < 1e-9 && hi > 1.0 - 1e-9, "{p}: {lo} {hi}");
        }
    }

    #[test]
    fn directions() {
        let s = grid();
        let at = |i: usize| s[i].e.center();
        let first = |v: &[f64]| (0..v.len()).min_by(|&a, &b| v[a].total_cmp(&v[b]).then(a.cmp(&b))).unwrap();
        // line の dir 0 は左が先・90 は下が先
        let v = one(&s, &cfg(&[("pattern", "line"), ("dir", "0")]), Pat::Diag);
        assert!(v[0] < v[9] && (v[0] - v[90]).abs() < 1e-9);
        let v = one(&s, &cfg(&[("pattern", "line"), ("dir", "90")]), Pat::Diag);
        assert!(v[90] < v[0]);
        // ring は点に近いほど先
        let v = one(&s, &cfg(&[("pattern", "ring"), ("at", "25,25")]), Pat::Diag);
        assert_eq!(at(first(&v)), (25.0, 25.0));
        assert!(v[22] < v[99]);
        // 2 つの点: どちらの近くも先
        let v = one(&s, &cfg(&[("pattern", "ring"), ("at", "5,5+95,95")]), Pat::Diag);
        assert!(v[0] < 1e-9 && v[99] < 1e-9 && v[55] > 0.5);
        // spiral: 同じ帯の中では φ の小さいほうが先・外の帯ほど後
        let c = cfg(&[("pattern", "spiral"), ("at", "50,50"), ("turns", "2")]);
        let v = one(&[sh(50.0, 30.0, 1.0, [0.0; 3]), sh(70.0, 50.0, 1.0, [0.0; 3]), sh(50.0, 99.0, 1.0, [0.0; 3])], &c, Pat::Diag);
        assert!(v[0] < v[1] && v[1] < v[2], "{v:?}");
        // scan: 1 行目は左から、snake で 2 行目は右から
        let v = one(&s, &cfg(&[("pattern", "scan"), ("rows", "10")]), Pat::Diag);
        assert!(v[0] < v[9] && v[19] < v[10] && v[9] < v[19]);
        let v = one(&s, &cfg(&[("pattern", "scan"), ("rows", "10"), ("snake", "off")]), Pat::Diag);
        assert!(v[10] < v[19]);
        // trace: 道の頭が先
        let v = one(&s, &cfg(&[("pattern", "trace"), ("at", "5,5+95,5+5,95")]), Pat::Diag);
        assert!(v[0] < v[9] && v[9] < v[90]);
        // bright は明るい図形から・size は大きい図形から・place は番号の順
        let b = vec![sh(10.0, 10.0, 1.0, [10.0; 3]), sh(20.0, 20.0, 1.0, [250.0; 3])];
        let v = one(&b, &cfg(&[("pattern", "bright")]), Pat::Diag);
        assert!(v[1] < v[0]);
        let z = vec![sh(10.0, 10.0, 1.0, [0.0; 3]), sh(20.0, 20.0, 3.0, [0.0; 3])];
        let v = one(&z, &cfg(&[("pattern", "size")]), Pat::Diag);
        assert!(v[1] < v[0]);
        let v = one(&s, &cfg(&[("pattern", "place")]), Pat::Diag);
        assert!(v.windows(2).all(|w| w[0] < w[1]));
        // invert で逆に
        let a = one(&s, &cfg(&[("pattern", "line"), ("dir", "0")]), Pat::Diag);
        let b = one(&s, &cfg(&[("pattern", "line"), ("dir", "0"), ("invert", "on")]), Pat::Diag);
        assert!(a.iter().zip(&b).all(|(x, y)| (x + y - 1.0).abs() < 1e-9));
        // 種で乱数の型が替わり、同じ種なら同じ
        let r0 = one(&s, &cfg(&[("pattern", "random")]), Pat::Diag);
        assert_eq!(r0, one(&s, &cfg(&[("pattern", "random")]), Pat::Diag));
        assert_ne!(r0, one(&s, &cfg(&[("pattern", "random"), ("seed", "7")]), Pat::Diag));
    }

    #[test]
    fn zones_and_bands() {
        let s = grid();
        // 範囲の順: 右上の四角 → 左下の円 → 残り（overlap 0 なら組どうしは重ならない）
        let c = cfg(&[("area", "50,0,100,50+25,75,20"), ("pattern", "ring")]);
        let v = one(&s, &c, Pat::Diag);
        let zone = |i: usize| if c.zones[0].area.contains(s[i].e.center().0, s[i].e.center().1) { 0 } else if c.zones[1].area.contains(s[i].e.center().0, s[i].e.center().1) { 1 } else { 2 };
        for i in 0..100 {
            for j in 0..100 {
                if zone(i) < zone(j) {
                    assert!(v[i] <= v[j] + 1e-12, "{i} {j}");
                }
            }
        }
        // 3 組なら 1/3 ずつ
        assert!((0..100).filter(|&i| zone(i) == 0).all(|i| v[i] <= 1.0 / 3.0 + 1e-9));
        // rest first で残りが先
        let c2 = cfg(&[("area", "50,0,100,50"), ("rest", "first")]);
        let v2 = one(&s, &c2, Pat::Diag);
        assert!(v2[90] < v2[9]);
        // 範囲の中の :型（四角の中は random）と % の座標
        let c3 = cfg(&[("area", "0%,0%,50%,50%:random+50,50,100,100,50,100")]);
        assert_eq!(c3.zones[0].pat, Some(Pat::Random));
        assert!(matches!(c3.zones[1].area, Area::Poly(_)));
        // overlap で組が重なる
        let c4 = cfg(&[("area", "0,0,50,100"), ("overlap", "0.9")]);
        let v4 = one(&s, &c4, Pat::Diag);
        assert!((0..100).filter(|&i| i % 10 >= 5).any(|i| (0..100).filter(|&j| j % 10 < 5).any(|j| v4[i] < v4[j])));
        // 図形の入らない範囲は数えない（組は 2 つのまま）
        let c5 = cfg(&[("area", "0,0,50,100+96,96,100,100"), ("rest", "last")]);
        let v5 = one(&s, &c5, Pat::Diag);
        assert!((0..100).filter(|&i| i % 10 < 5).all(|i| v5[i] <= 0.5 + 1e-9));
        // 点の順（seq）: 1 つ目の点のなわばりが先
        let c6 = cfg(&[("at", "10,10+90,90"), ("at-mode", "seq"), ("pattern", "ring")]);
        let v6 = one(&s, &c6, Pat::Diag);
        assert!(v6[0] < v6[99] && v6[11] <= 0.5 + 1e-9 && v6[88] >= 0.5 - 1e-9);
        // 順位: 段の中で等しい間に
        let c7 = cfg(&[("pattern", "ring"), ("spacing", "rank")]);
        let mut v7 = one(&s, &c7, Pat::Diag);
        v7.sort_by(f64::total_cmp);
        assert!(v7.windows(2).all(|w| (w[1] - w[0] - 1.0 / 99.0).abs() < 1e-9));
    }

    #[test]
    fn stream_order_keeps_sizes() {
        // ストリーム UI: group size は大きさの段の順を保ち、段の中で型の順。既定の none は全部をまとめて
        let mut s: Vec<Shape> = (0..20).map(|k| sh(5.0 + 5.0 * k as f64, 50.0, 1.0, [0.0; 3])).collect();
        s.insert(0, sh(90.0, 50.0, 20.0, [0.0; 3]));
        let c = cfg(&[("pattern", "line"), ("dir", "180"), ("group", "size")]);
        let o = stream_order(&s, 100, 100, &c);
        assert_eq!(o[0], 0);
        assert!(o[1..].windows(2).all(|w| s[w[0]].e.center().0 > s[w[1]].e.center().0));
        let c = cfg(&[("pattern", "line"), ("dir", "0")]);
        let o = stream_order(&s, 100, 100, &c);
        assert_eq!(o[0], 1);
        assert_eq!(o, stream_order(&s, 100, 100, &cfg(&[("pattern", "line"), ("dir", "0"), ("group", "none")])));
        // place は置いた順のまま（group none）
        let o = stream_order(&s, 100, 100, &cfg(&[("pattern", "place"), ("group", "none")]));
        assert_eq!(o, (0..21).collect::<Vec<_>>());
    }

    #[test]
    fn checks() {
        let ck = |args: &[(&str, &str)], stream: bool, av: bool| {
            let mut s = defaults();
            for (k, v) in args {
                s.force(k, v).unwrap();
            }
            check(&s, &av_defaults(), stream, av)
        };
        let err = |args: &[(&str, &str)], stream: bool, av: bool, part: &str| {
            let e = ck(args, stream, av).unwrap_err();
            assert!(e.contains(part), "{e}");
        };
        assert!(ck(&[("pattern", "spiral"), ("turns", "4"), ("at", "1,2+3%,4%")], false, true).is_ok());
        assert!(ck(&[("pattern", "ring,spiral,random,diag"), ("group", "size")], true, false).is_ok());
        assert!(ck(&[("pattern", "ring,spiral,random,diag")], false, true).is_ok());
        err(&[("pattern", "ring,spiral")], true, false, "group size");
        err(&[("invert", "off,on")], true, false, "group size");
        err(&[("pattern", "ring")], false, false, "一緒に使います");
        err(&[("turns", "4")], false, true, "spiral");
        assert!(ck(&[("area", "0,0,10,10:spiral"), ("turns", "4")], false, true).is_ok());
        err(&[("at", "1,2")], false, true, "点を使う");
        err(&[("pattern", "ring,ring,ring,ring,ring")], false, true, "4 つまで");
        err(&[("at", "1,2"), ("at-mode", "seq"), ("pattern", "ring")], false, true, "2 つ以上");
        err(&[("at", "1,2+3,4"), ("at-mode", "seq"), ("area", "0,0,5,5")], false, true, "一緒に使えません");
        err(&[("pattern", "trace"), ("at", "1,2")], false, true, "2 つ以上");
        err(&[("rest", "first")], false, true, "area");
        err(&[("overlap", "0.5")], false, true, "area");
        err(&[("spacing", "rank")], true, false, "雪崩だけ");
        err(&[("group", "none")], false, true, "ストリーム UI");
        err(&[("area", "1,2")], false, true, "円");
        err(&[("at", "1,2,3")], false, true, "X,Y");
        let mut a = av_defaults();
        a.force("len", "10").unwrap();
        assert!(check(&defaults(), &a, true, false).unwrap_err().contains("雪崩"));
        // 範囲の形（絵の大きさが分かってから）
        let from = |v: &str| {
            let mut s = defaults();
            s.force("area", v).unwrap();
            OrderCfg::from(&s, 100, 100, 50, 50)
        };
        assert!(from("200,200,300,300").unwrap_err().contains("絵の外"));
        assert!(from("10,10,10,50").unwrap_err().contains("面積"));
        assert!(from("0,0,10,10,20,20").unwrap_err().contains("面積"));
        assert!(from("10,10,0").unwrap_err().contains("半径"));
        // 元の絵の画素 → 評価の大きさ・% は評価の割合
        let c = from("20,20,60,60+50%,50%,10%").unwrap();
        assert_eq!(c.zones[0].area, Area::Rect { x0: 10.0, y0: 10.0, x1: 30.0, y1: 30.0 });
        assert_eq!(c.zones[1].area, Area::Circle { x: 25.0, y: 25.0, r: 5.0 });
    }
}
