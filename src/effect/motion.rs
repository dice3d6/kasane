//! 色の動き（揺らす族。GDR-ANIM-047）: 指定の色の図形を、組ごとに選んだ動きの型（自転・首振り・ぐるぐる・まとめて回る・脈打つ・弾む）でループで動かす。
//! 回す軸は傾けられる（`tilt`・`axis`）。描いた絵を長い辺 1280 で毎コマ描き直し、選んだ図形だけを動かす（`sway` と同じ作り）

use super::choose::{self, choose, Pick, Rule};
use super::{parse_colors, rnd, seed_of, sweep::moved, Fx, Opts, Region};
use crate::fit::{Shape, Target};
use crate::geom::{Ellipse, Geom};
use crate::movie::Screen;
use std::f64::consts::TAU;

/// 動きの型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Spin,
    Swing,
    Orbit,
    Turn,
    Pulse,
    Bob,
}

use Move::*;

/// 型の名前・日本語・1 回の秒の既定
const MOVES: [(Move, &str, &str, f64); 6] = [(Spin, "spin", "自転", 4.0), (Swing, "swing", "首振り", 2.0), (Orbit, "orbit", "ぐるぐる", 3.0), (Turn, "turn", "まとめて回る", 10.0), (Pulse, "pulse", "脈打つ", 1.5), (Bob, "bob", "弾む", 2.0)];

impl Move {
    fn row(self) -> &'static (Move, &'static str, &'static str, f64) {
        MOVES.iter().find(|m| m.0 == self).unwrap()
    }
    pub fn name(self) -> &'static str {
        self.row().1
    }
    pub fn ja(self) -> &'static str {
        self.row().2
    }
}

/// 回る向き
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Cw,
    Ccw,
    Mix,
}

/// 図形ごとの位相
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Sync,
    Random,
    Wave,
}

/// 色の組（`--effect-motion`）。範囲の四角と中心は元の絵の座標で読み、描くときの大きさへは `scaled` で直す
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub cols: Vec<[f64; 3]>,
    pub mv: Move,
    pub tol: f64,
    pub soft: f64,
    pub big: f64,
    pub near: f64,
    pub region: Vec<String>,
    /// 範囲の四角（x0・y0・x1・y1。x0 ≤ x1・y0 ≤ y1）
    pub boxes: Vec<[f64; 4]>,
    pub sec: f64,
    pub dir: Dir,
    /// 首を振る角（度）
    pub angle: f64,
    pub dist: f64,
    pub scale: f64,
    pub bob_dir: f64,
    /// 回す軸の傾きと向き（度）
    pub tilt: f64,
    pub axis: f64,
    /// まとめて回るとき図形の向きを保つ
    pub keep: bool,
    pub at: Option<(f64, f64)>,
    pub phase: Phase,
    pub waves: f64,
    pub wave_dir: f64,
}

impl Group {
    /// 既定の値の組
    pub fn of(cols: Vec<[f64; 3]>, mv: Move) -> Group {
        Group {
            cols,
            mv,
            tol: 48.0,
            soft: 0.0,
            big: 0.035,
            near: 0.0,
            region: Vec::new(),
            boxes: Vec::new(),
            sec: mv.row().3,
            dir: Dir::Cw,
            angle: 30.0,
            dist: if mv == Bob { 0.006 } else { 0.008 },
            scale: 0.2,
            bob_dir: 90.0,
            tilt: 0.0,
            axis: 0.0,
            keep: false,
            at: None,
            phase: if matches!(mv, Spin | Turn) { Phase::Sync } else { Phase::Random },
            waves: 1.0,
            wave_dir: 0.0,
        }
    }

    /// 範囲の四角と中心を k 倍する（元の絵の座標 → 描く大きさ）
    pub fn scaled(&self, k: f64) -> Group {
        Group { boxes: self.boxes.iter().map(|b| b.map(|v| v * k)).collect(), at: self.at.map(|(x, y)| (x * k, y * k)), ..self.clone() }
    }

    /// 範囲の四角を絵（w×h）の中に切る。切った後に面積が 0 なら誤り
    pub fn clip_boxes(&mut self, w: f64, h: f64) -> Result<(), String> {
        for b in &mut self.boxes {
            let c = [b[0].clamp(0.0, w), b[1].clamp(0.0, h), b[2].clamp(0.0, w), b[3].clamp(0.0, h)];
            if c[2] - c[0] <= 0.0 || c[3] - c[1] <= 0.0 {
                return Err(format!("--effect-motion の box が絵（{w}×{h}）の外です: {},{},{},{}", b[0], b[1], b[2], b[3]));
            }
            *b = c;
        }
        Ok(())
    }
}

/// キーの値の型
enum Ty {
    /// 数（下限・上限）
    Num(f64, f64),
    /// 決まった語
    Word(&'static [&'static str]),
    /// ファイル（`+` でつなぐか繰り返す）
    Files,
    /// 四角 x0,y0,x1,y1（`+` でつなぐか繰り返す）
    Boxes,
    /// 点 X,Y
    Point,
}

/// 組のキーの表の 1 行: 名前・使う型（空は全部）・値の型・既定（説明の語）・説明
struct Key {
    name: &'static str,
    uses: &'static [Move],
    ty: Ty,
    def: &'static str,
    help: &'static str,
}

const ROT: &[Move] = &[Spin, Swing, Orbit, Turn];
const PHASED: &[Move] = &[Spin, Swing, Orbit, Pulse, Bob];

/// 組のキーの表（GDR-ANIM-047）。読み方・型で使わないキーの誤り・使い方の文をここから作る
const KEYS: &[Key] = &[
    Key { name: "move", uses: &[], ty: Ty::Word(&["spin", "swing", "orbit", "turn", "pulse", "bob"]), def: "spin", help: "動きの型（自転・首振り・ぐるぐる・まとめて回る・脈打つ・弾む）" },
    Key { name: "tol", uses: &[], ty: Ty::Num(0.0, 442.0), def: "48", help: "許す差（図形の塗りの色と組の色の RGB の距離）" },
    Key { name: "soft", uses: &[], ty: Ty::Num(0.0, 442.0), def: "0", help: "なだらかな縁（tol + soft までは動きを弱めて動かす）" },
    Key { name: "big", uses: &[], ty: Ty::Num(0.0, 1.0), def: "0.035", help: "これ以上大きい図形（絵の長い辺の割合）は地とみなして選ばない。1 で大きさを問わない" },
    Key { name: "near", uses: &[], ty: Ty::Num(0.0, 0.1), def: "0", help: "一緒に動く近くの範囲（絵の長い辺の割合）" },
    Key { name: "region", uses: &[], ty: Ty::Files, def: "なし", help: "その組だけの範囲（--region と同じ形。+ でつなぐか繰り返す）" },
    Key { name: "box", uses: &[], ty: Ty::Boxes, def: "なし", help: "その組だけの範囲の四角 x0,y0,x1,y1（元の絵の座標。+ でつなぐか繰り返す）" },
    Key { name: "sec", uses: &[], ty: Ty::Num(0.2, 60.0), def: "型ごと", help: "1 回の動きの秒（spin 4・swing 2・orbit 3・turn 10・pulse 1.5・bob 2。ループに整数回入るよう丸める）" },
    Key { name: "dir", uses: ROT, ty: Ty::Word(&["cw", "ccw", "mix"]), def: "cw", help: "回る向き（時計回り・反時計回り・図形ごとに半々。turn は mix なし）" },
    Key { name: "angle", uses: &[Swing], ty: Ty::Num(0.0, 180.0), def: "30", help: "首を振る角（度。片側）" },
    Key { name: "dist", uses: &[Orbit, Bob], ty: Ty::Num(0.0, 0.2), def: "orbit 0.008・bob 0.006", help: "動く距離（絵の長い辺の割合。輪の半径・振れ幅）" },
    Key { name: "scale", uses: &[Pulse], ty: Ty::Num(0.0, 0.9), def: "0.2", help: "大きさの振れ（1 ± 値）" },
    Key { name: "bob-dir", uses: &[Bob], ty: Ty::Num(0.0, 360.0), def: "90", help: "弾む向き（度。0 右・90 上）" },
    Key { name: "tilt", uses: ROT, ty: Ty::Num(0.0, 90.0), def: "0", help: "回す軸の傾き（度。0 画面の中で回る・45 未満は皿がぐらつく・90 裏返る）" },
    Key { name: "axis", uses: ROT, ty: Ty::Num(0.0, 180.0), def: "0", help: "軸を傾ける向き（度。0 で上下に・90 で左右に裏返る）" },
    Key { name: "face", uses: &[Turn], ty: Ty::Word(&["turn", "keep"]), def: "turn", help: "図形の向きも一緒に回す（車輪）か保つ（観覧車）" },
    Key { name: "at", uses: &[Turn], ty: Ty::Point, def: "組の重心", help: "まとめて回る中心 X,Y（元の絵の座標）" },
    Key { name: "phase", uses: PHASED, ty: Ty::Word(&["sync", "random", "wave"]), def: "spin sync・ほか random", help: "図形ごとの位相（そろえる・乱数・波）" },
    Key { name: "waves", uses: PHASED, ty: Ty::Num(0.1, 20.0), def: "1", help: "phase=wave の波の数（組の広がりの中）" },
    Key { name: "wave-dir", uses: PHASED, ty: Ty::Num(0.0, 360.0), def: "0", help: "phase=wave の波の進む向き（度）" },
];

/// 使い方の文の組のキーの一覧
pub fn keys_help() -> String {
    KEYS.iter()
        .map(|k| {
            let uses = if k.uses.is_empty() { "全部".to_string() } else { k.uses.iter().map(|m| m.name()).collect::<Vec<_>>().join("・") };
            let range = match &k.ty {
                Ty::Num(lo, hi) => format!("{lo}〜{hi}"),
                Ty::Word(ws) => ws.join("|"),
                Ty::Files => "ファイル".into(),
                Ty::Boxes => "x0,y0,x1,y1".into(),
                Ty::Point => "X,Y".into(),
            };
            format!("      {}={range}  {}（既定 {}。型: {uses}）\n", k.name, k.help, k.def)
        })
        .collect()
}

fn nums(k: &str, v: &str, n: usize) -> Result<Vec<f64>, String> {
    let xs: Vec<f64> = v.split(',').map(|w| w.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|_| format!("--effect-motion の {k} は数を {n} つカンマで: {v}"))?;
    if xs.len() != n || xs.iter().any(|x| !x.is_finite()) {
        return Err(format!("--effect-motion の {k} は数を {n} つカンマで: {v}"));
    }
    Ok(xs)
}

/// 組を読む: `色,色,…[:キー=値]…`。全部読んでから、型で使わないキーを誤りにする
pub fn parse_group(s: &str) -> Result<Group, String> {
    let mut it = s.split(':');
    let cols = parse_colors(it.next().unwrap_or(""), "--effect-motion の組（色,色,…:キー=値）")?;
    let mut kv: Vec<(&Key, &str)> = Vec::new();
    for item in it {
        let (k, v) = item.split_once('=').ok_or(format!("--effect-motion の組の値は キー=値 です: {item}"))?;
        let k = k.trim();
        let key = KEYS.iter().find(|x| x.name == k).ok_or_else(|| format!("--effect-motion の組のキーは {} です: {k}", KEYS.iter().map(|x| x.name).collect::<Vec<_>>().join("・")))?;
        if !matches!(key.ty, Ty::Files | Ty::Boxes) && kv.iter().any(|(x, _)| x.name == k) {
            return Err(format!("--effect-motion の組に {k} が 2 回あります"));
        }
        kv.push((key, v.trim()));
    }
    let mv = match kv.iter().find(|(k, _)| k.name == "move") {
        Some((_, v)) => MOVES.iter().find(|m| m.1 == *v).map(|m| m.0).ok_or(format!("--effect-motion の move は {} です: {v}", MOVES.map(|m| m.1).join("・")))?,
        None => Spin,
    };
    let mut g = Group::of(cols, mv);
    for (key, v) in &kv {
        if !key.uses.is_empty() && !key.uses.contains(&mv) {
            return Err(format!("--effect-motion の {} は move={} では使いません（使う型: {}）", key.name, mv.name(), key.uses.iter().map(|m| m.name()).collect::<Vec<_>>().join("・")));
        }
        let x = match &key.ty {
            Ty::Num(lo, hi) => {
                let x: f64 = v.parse().map_err(|_| format!("--effect-motion の {} は数です: {v}", key.name))?;
                if !x.is_finite() || x < *lo || x > *hi {
                    return Err(format!("--effect-motion の {} は {lo}〜{hi} です: {v}", key.name));
                }
                x
            }
            Ty::Word(ws) => {
                if !ws.contains(v) {
                    return Err(format!("--effect-motion の {} は {} です: {v}", key.name, ws.join("・")));
                }
                0.0
            }
            _ => 0.0,
        };
        match key.name {
            "tol" => g.tol = x,
            "soft" => g.soft = x,
            "big" => g.big = x,
            "near" => g.near = x,
            "region" => g.region.extend(v.split('+').filter(|f| !f.is_empty()).map(str::to_string)),
            "box" => {
                for b in v.split('+').filter(|b| !b.is_empty()) {
                    let n = nums("box", b, 4)?;
                    g.boxes.push([n[0].min(n[2]), n[1].min(n[3]), n[0].max(n[2]), n[1].max(n[3])]);
                }
            }
            "sec" => g.sec = x,
            "dir" => g.dir = [Dir::Cw, Dir::Ccw, Dir::Mix][["cw", "ccw", "mix"].iter().position(|w| w == v).unwrap()],
            "angle" => g.angle = x,
            "dist" => g.dist = x,
            "scale" => g.scale = x,
            "bob-dir" => g.bob_dir = x,
            "tilt" => g.tilt = x,
            "axis" => g.axis = x,
            "face" => g.keep = *v == "keep",
            "at" => {
                let n = nums("at", v, 2)?;
                g.at = Some((n[0], n[1]));
            }
            "phase" => g.phase = [Phase::Sync, Phase::Random, Phase::Wave][["sync", "random", "wave"].iter().position(|w| w == v).unwrap()],
            "waves" => g.waves = x,
            "wave-dir" => g.wave_dir = x,
            _ => {}
        }
    }
    if g.phase != Phase::Wave
        && let Some((k, _)) = kv.iter().find(|(k, _)| matches!(k.name, "waves" | "wave-dir"))
    {
        return Err(format!("--effect-motion の {} は phase=wave のときだけ使います", k.name));
    }
    if g.mv == Turn && g.dir == Dir::Mix {
        return Err("--effect-motion の move=turn は dir=mix を使えません（組がまとめて回るので向きは 1 つ）".into());
    }
    Ok(g)
}

/// 0〜1 に回した回数の端数（t = T でちょうど 0 に戻る）
fn cyc(n: f64, t: f64, total: f64) -> f64 {
    (n * t / total).rem_euclid(1.0)
}

/// 画面の座標（y が下）での 2×2 の行列 [m00, m01, m10, m11]。θ は y を上にした座標で反時計回りが正。
/// 軸 k = cos(tilt)·z + sin(tilt)·u（u は `axis` の向き）のまわりの 3 次元の回転の、画面の 2 成分（GDR-ANIM-047）
pub fn mat(theta: f64, tilt: f64, axis: f64) -> [f64; 4] {
    let (s, c) = theta.sin_cos();
    let ct = tilt.cos();
    let st2 = tilt.sin().powi(2);
    // 画面の座標の u（y の符号を返す）
    let (ux, uy) = (axis.cos(), -axis.sin());
    let k = (1.0 - c) * st2;
    [c + k * ux * ux, s * ct + k * ux * uy, -s * ct + k * ux * uy, c + k * uy * uy]
}

fn mul(m: &[f64; 4], v: (f64, f64)) -> (f64, f64) {
    (m[0] * v.0 + m[1] * v.1, m[2] * v.0 + m[3] * v.1)
}

/// 半径の下限（画素）
const MIN_R: f64 = 0.3;

/// 動かした図形: 図形のまま描けるものと、辺の列で描くもの
enum Out {
    Shape(Shape),
    Edges(Vec<(f64, f64, f64, f64)>, [f64; 3]),
}

fn ring(p: &[(f64, f64)]) -> Vec<(f64, f64, f64, f64)> {
    (0..p.len()).map(|i| {
        let (a, b) = (p[(i + p.len() - 1) % p.len()], p[i]);
        (a.0, a.1, b.0, b.1)
    }).collect()
}

struct Sh {
    s: Shape,
    /// 組（usize::MAX なら動かさない）と重み
    g: usize,
    wt: f64,
    ph: f64,
    /// 向きの符号
    sg: f64,
    /// spin の回数（図形ごとに丸めたもの）
    ni: f64,
}

pub struct Motion {
    t: Target,
    shapes: Vec<Sh>,
    canvas: Vec<f64>,
    alpha: f64,
    scr: Screen,
    groups: Vec<Group>,
    /// 組ごとの回数・まとめて回る中心
    cycles: Vec<f64>,
    centers: Vec<(f64, f64)>,
    counts: Vec<[usize; 3]>,
    picks: Vec<Pick>,
    total: f64,
    amount: f64,
    /// 絵の長い辺
    wf: f64,
}

impl Motion {
    /// shapes は描く大きさ（iw×ih）の図形（描いた順）。groups は描く大きさに直した組（`Group::scaled`）。
    /// region は画面の座標で選ぶ範囲（None なら全部）、regions は組ごとの範囲のファイル（組と同じ数。None ならなし）
    pub fn new(t0: &Target, shapes: &[Shape], base: [f64; 3], scr: Screen, groups: Vec<Group>, region: Option<&Region>, regions: &[Option<Region>], o: &Opts) -> Motion {
        let (w, h) = (scr.w, scr.h);
        let wf = w.max(h) as f64;
        let canvas: Vec<f64> = (0..w * h * 3).map(|i| base[i % 3]).collect();
        let t = Target { w, h, px: Vec::new(), mask: vec![true; w * h], params: t0.params, palette: Vec::new(), digit: t0.digit.clone() };
        let (ox, oy) = (scr.ox as f64, scr.oy as f64);
        let rules: Vec<Rule> = groups.iter().map(|g| Rule { cols: g.cols.clone(), tol: g.tol, soft: g.soft, near: g.near }).collect();
        let in_group = |gi: usize, x: f64, y: f64| {
            let g = &groups[gi];
            let file = regions.get(gi).and_then(|r| r.as_ref());
            if file.is_none() && g.boxes.is_empty() {
                return true;
            }
            file.is_some_and(|r| r.inside(x + ox, y + oy)) || g.boxes.iter().any(|b| x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3])
        };
        let big = |gi: usize| if groups[gi].big >= 1.0 { f64::INFINITY } else { groups[gi].big * wf };
        let mut picks = choose(shapes, &rules, big, wf, |x, y| region.is_none_or(|r| r.inside(x + ox, y + oy)), in_group);
        let total = o.frames().1;
        let cycles: Vec<f64> = groups.iter().map(|g| (total / g.sec).round().max(1.0)).collect();
        // spin は回数を図形ごとに整数に丸める（重みが 1 未満でもループがつながる）。0 回の図形は動かさない
        for p in picks.iter_mut().filter(|p| p.moves()) {
            if groups[p.g].mv == Spin && (cycles[p.g] * p.wt).round() < 1.0 {
                *p = Pick::NONE;
            }
        }
        // 組ごとの重心（重み 1 の図形・面積の重み）と、波の長さの幅
        let mut acc = vec![(0.0, 0.0, 0.0); groups.len()];
        let mut span = vec![(f64::INFINITY, f64::NEG_INFINITY); groups.len()];
        let along = |g: &Group, x: f64, y: f64| {
            let d = g.wave_dir.to_radians();
            x * d.cos() - y * d.sin()
        };
        for (s, p) in shapes.iter().zip(&picks).filter(|(_, p)| p.moves() && p.wt >= 1.0) {
            let c = seed_of(s);
            let a = c.size * c.size;
            acc[p.g].0 += c.x * a;
            acc[p.g].1 += c.y * a;
            acc[p.g].2 += a;
            let l = along(&groups[p.g], c.x, c.y);
            span[p.g] = (span[p.g].0.min(l), span[p.g].1.max(l));
        }
        let centers = groups.iter().enumerate().map(|(gi, g)| g.at.unwrap_or(if acc[gi].2 > 0.0 { (acc[gi].0 / acc[gi].2, acc[gi].1 / acc[gi].2) } else { (w as f64 / 2.0, h as f64 / 2.0) })).collect();
        let out = shapes
            .iter()
            .zip(&picks)
            .enumerate()
            .map(|(i, (s, p))| {
                if !p.moves() {
                    return Sh { s: *s, g: usize::MAX, wt: 0.0, ph: 0.0, sg: 1.0, ni: 0.0 };
                }
                let g = &groups[p.g];
                let c = seed_of(s);
                let ph = match g.phase {
                    Phase::Sync => 0.0,
                    Phase::Random => rnd(o.seed, i as u64, 601) * TAU,
                    Phase::Wave => {
                        let (lo, hi) = span[p.g];
                        let a = if hi > lo { ((along(g, c.x, c.y) - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
                        -TAU * g.waves * a
                    }
                };
                let sg = match g.dir {
                    Dir::Cw => -1.0,
                    Dir::Ccw => 1.0,
                    Dir::Mix => if rnd(o.seed, i as u64, 602) < 0.5 { -1.0 } else { 1.0 },
                };
                Sh { s: *s, g: p.g, wt: p.wt, ph, sg, ni: (cycles[p.g] * p.wt).round() }
            })
            .collect();
        let counts = choose::counts(&picks, groups.len());
        Motion { alpha: t.params.alpha, t, shapes: out, canvas, scr, groups, cycles, centers, counts, picks, total, amount: o.amount, wf }
    }

    /// 形に、点 pivot のまわりの行列 m を掛ける（tilt > 0。楕円は特異値で分け、長方形と字の図形は辺の列に）
    fn affine(&self, s: &Shape, m: &[f64; 4], pivot: (f64, f64)) -> Out {
        let tf = |p: (f64, f64)| {
            let q = mul(m, (p.0 - pivot.0, p.1 - pivot.1));
            (pivot.0 + q.0, pivot.1 + q.1)
        };
        match s.e {
            Geom::Ellipse(e) => {
                let (si, co) = e.a.sin_cos();
                let a = [e.rx * co, -e.ry * si, e.rx * si, e.ry * co];
                let b = [m[0] * a[0] + m[1] * a[2], m[0] * a[1] + m[1] * a[3], m[2] * a[0] + m[3] * a[2], m[2] * a[1] + m[3] * a[3]];
                let (p, q, r) = (b[0] * b[0] + b[1] * b[1], b[0] * b[2] + b[1] * b[3], b[2] * b[2] + b[3] * b[3]);
                let d = (((p - r) / 2.0).powi(2) + q * q).sqrt();
                let (l1, l2) = ((p + r) / 2.0 + d, ((p + r) / 2.0 - d).max(0.0));
                let c = tf((e.x, e.y));
                Out::Shape(Shape { e: Geom::Ellipse(Ellipse { x: c.0, y: c.1, rx: l1.sqrt().max(MIN_R), ry: l2.sqrt().max(MIN_R), a: 0.5 * (2.0 * q).atan2(p - r) }), ..*s })
            }
            Geom::Tri(p) => Out::Shape(Shape { e: Geom::Tri(p.map(tf)), ..*s }),
            Geom::Rect(e) => Out::Edges(ring(&e.corners().map(tf)), s.color),
            Geom::Glyph { e, d } => {
                let ed = self.t.glyph_edges(&e, d).into_iter().map(|q| {
                    let (a, b) = (tf((q.0, q.1)), tf((q.2, q.3)));
                    (a.0, a.1, b.0, b.1)
                });
                Out::Edges(ed.collect(), s.color)
            }
        }
    }

    /// 図形の中心のまわりに、y を上にした座標の角 θ・軸の傾きで回す（tilt 0 は今の回転）。dx・dy だけ動かしもする
    fn rotate(&self, s: &Shape, g: &Group, theta: f64, pivot: (f64, f64)) -> Out {
        if g.tilt == 0.0 {
            // 画面の中の回転（画面の角は時計回りが正なので −θ）
            let c = seed_of(s);
            let (si, co) = (-theta).sin_cos();
            let (vx, vy) = (c.x - pivot.0, c.y - pivot.1);
            let (nx, ny) = (pivot.0 + vx * co - vy * si, pivot.1 + vx * si + vy * co);
            return Out::Shape(moved(s, nx - c.x, ny - c.y, 1.0, -theta));
        }
        self.affine(s, &mat(theta, g.tilt.to_radians(), g.axis.to_radians()), pivot)
    }

    /// 時刻 t の図形 1 つ
    fn place(&self, s: &Sh, t: f64, k: f64) -> Out {
        let g = &self.groups[s.g];
        let n = self.cycles[s.g];
        let c = seed_of(&s.s);
        let wave = (TAU * cyc(n, t, self.total) + s.ph).sin();
        let amp = self.amount * s.wt * k;
        let l = self.wf;
        match g.mv {
            Spin => self.rotate(&s.s, g, k * s.sg * (TAU * cyc(s.ni, t, self.total) + s.ph), (c.x, c.y)),
            Swing => self.rotate(&s.s, g, s.sg * g.angle.to_radians() * amp * wave, (c.x, c.y)),
            Turn => {
                let th = k * s.sg * TAU * cyc(n, t, self.total);
                let at = self.centers[s.g];
                if g.keep {
                    // 向きを保つ: 中心の行き先だけ
                    let m = if g.tilt == 0.0 { mat(th, 0.0, 0.0) } else { mat(th, g.tilt.to_radians(), g.axis.to_radians()) };
                    let q = mul(&m, (c.x - at.0, c.y - at.1));
                    Out::Shape(moved(&s.s, at.0 + q.0 - c.x, at.1 + q.1 - c.y, 1.0, 0.0))
                } else {
                    self.rotate(&s.s, g, th, at)
                }
            }
            Orbit => {
                let al = s.sg * (TAU * cyc(n, t, self.total) + s.ph);
                let (ax, tl) = (g.axis.to_radians(), g.tilt.to_radians());
                let r = g.dist * l * amp;
                let (sa, ca) = al.sin_cos();
                // 輪の面は軸 k に垂直: e1 = (−sin ax, cos ax, 0)・e2 = k × e1 = (−cos tl·cos ax, −cos tl·sin ax, sin tl)（y を上にした座標）
                let x = r * (-ca * ax.sin() - sa * tl.cos() * ax.cos());
                let yu = r * (ca * ax.cos() - sa * tl.cos() * ax.sin());
                Out::Shape(moved(&s.s, x, -yu, 1.0, 0.0))
            }
            Pulse => {
                let k = (1.0 + g.scale * amp * wave).max(0.0).max(MIN_R / c.size.max(1e-9));
                Out::Shape(moved(&s.s, 0.0, 0.0, k, 0.0))
            }
            Bob => {
                let d = g.bob_dir.to_radians();
                let r = g.dist * l * amp * wave;
                Out::Shape(moved(&s.s, r * d.cos(), -r * d.sin(), 1.0, 0.0))
            }
        }
    }

    /// 地を、描き始めの絵（描く大きさ。下地の絵を含む）にする（層の動画。描き終えた絵と同じ絵から動き出す。GDR-ANIM-058）
    pub fn on(mut self, start: &[f64]) -> Motion {
        if start.len() == self.canvas.len() {
            self.canvas = start.to_vec();
        }
        self
    }

    /// 回数を丸めない形にする（層の動画。ループでない流し方で、1 回の秒を長さによらず指定どおりに。GDR-ANIM-058）
    pub fn unrounded(mut self) -> Motion {
        let total = self.total;
        self.cycles = self.groups.iter().map(|g| total / g.sec).collect();
        for s in self.shapes.iter_mut().filter(|s| s.wt > 0.0) {
            s.ni = self.cycles[s.g] * s.wt;
        }
        self
    }

    /// 時刻 t の絵（描く大きさ）
    fn picture(&self, t: f64) -> Vec<f64> {
        self.picture_k(t, 1.0)
    }

    /// 時刻 t・強さ k（動きの幅の倍率。spin・turn は角度に掛ける。0〜1）の絵
    pub fn picture_k(&self, t: f64, k: f64) -> Vec<f64> {
        let mut cur = self.canvas.clone();
        for s in &self.shapes {
            if s.wt <= 0.0 {
                self.t.apply_alpha(&mut cur, &s.s, self.alpha);
                continue;
            }
            match self.place(s, t, k) {
                Out::Shape(x) => self.t.apply_alpha(&mut cur, &x, self.alpha),
                Out::Edges(ed, col) => self.t.apply_edges_alpha(&mut cur, &ed, col, self.alpha),
            }
        }
        cur
    }

    /// 図形ごとの選び方（`--effect-pick`。GDR-ANIM-048）
    pub fn picks(&self) -> &[Pick] {
        &self.picks
    }

    /// 動く図形の数（組ごと。重み 1・なだらかな縁・近く）
    pub fn chosen(&self) -> Vec<usize> {
        self.counts.iter().map(|c| c.iter().sum()).collect()
    }

    /// 全部の組が spin・turn か（--effect-amount が効かない）
    pub fn amount_unused(&self) -> bool {
        self.groups.iter().all(|g| matches!(g.mv, Spin | Turn))
    }

    /// 組ごとの知らせ
    pub fn groups_note(&self) -> Vec<String> {
        self.groups
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let c = self.counts[i];
                format!(
                    "組 {}: {}（{}）・色 {}・動く図形 {}・なだらかな縁 {}・近くの図形 {}・1 回 {:.2} 秒（{:.1} 秒で {} 回）",
                    i + 1,
                    g.mv.name(),
                    g.mv.ja(),
                    g.cols.len(),
                    c[0],
                    c[1],
                    c[2],
                    self.total / self.cycles[i],
                    self.total,
                    super::times(self.cycles[i])
                )
            })
            .collect()
    }
}

impl Fx for Motion {
    fn draw(&self, buf: &mut [u8], t: f64) {
        buf.copy_from_slice(&self.scr.render(&self.picture(t)));
    }
    fn note(&self) -> String {
        format!("図形 {}・組 {}", self.shapes.len(), self.groups.len())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::sh;
    use super::*;
    use crate::fit::Params;

    #[test]
    fn groups_parse() {
        let g = parse_group("d8665e,c85a55:move=swing:tol=55:angle=45:phase=wave:waves=2").unwrap();
        assert_eq!((g.cols.len(), g.mv, g.tol, g.angle, g.phase, g.waves, g.sec), (2, Swing, 55.0, 45.0, Phase::Wave, 2.0, 2.0));
        let d = parse_group("d8665e").unwrap();
        assert_eq!((d.mv, d.tol, d.sec, d.phase, d.dir), (Spin, 48.0, 4.0, Phase::Sync, Dir::Cw));
        assert_eq!(parse_group("d8665e:move=bob").unwrap().dist, 0.006);
        let b = parse_group("d8665e:box=30,40,10,20+0,0,5,5:box=1,1,2,2:region=a.txt+b.txt:move=turn:at=3,4:face=keep").unwrap();
        assert_eq!(b.boxes, vec![[10.0, 20.0, 30.0, 40.0], [0.0, 0.0, 5.0, 5.0], [1.0, 1.0, 2.0, 2.0]]);
        assert_eq!((b.region.len(), b.at, b.keep), (2, Some((3.0, 4.0)), true));
        // 型で使わないキー・打ち間違い・範囲の外・2 回・波でない waves・turn の mix は誤り
        assert!(parse_group("d8665e:angle=10").unwrap_err().contains("move=spin では使いません"));
        assert!(parse_group("d8665e:angel=10").is_err());
        assert!(parse_group("d8665e:tilt=91").is_err());
        assert!(parse_group("d8665e:tol=1:tol=2").is_err());
        assert!(parse_group("d8665e:move=swing:waves=2").is_err());
        assert!(parse_group("d8665e:move=turn:dir=mix").is_err());
        assert!(parse_group("d8665e:move=fly").is_err());
        assert!(parse_group("d8665e:box=1,2,3").is_err());
        // 色の誤りは --effect-motion の組の誤りとして出す（--effect-color ではない）
        assert_eq!(parse_group("d8665:move=spin").unwrap_err(), "--effect-motion の組（色,色,…:キー=値）の色は rrggbb（16 進 6 桁）をカンマで並べます: d8665");
        let mut c = parse_group("d8665e:box=-10,-10,50,500").unwrap();
        c.clip_boxes(100.0, 80.0).unwrap();
        assert_eq!(c.boxes, vec![[0.0, 0.0, 50.0, 80.0]]);
        assert!(parse_group("d8665e:box=200,0,300,10").unwrap().clip_boxes(100.0, 80.0).is_err());
        assert!(keys_help().contains("tilt=0〜90"));
    }

    #[test]
    fn matrix() {
        // tilt 0 は画面の中の回転: y を上にして反時計回り = 画面の座標で (1, 0) → (cos, −sin)
        let m = mat(0.3, 0.0, 0.0);
        assert!((m[0] - 0.3f64.cos()).abs() < 1e-12 && (m[2] + 0.3f64.sin()).abs() < 1e-12);
        // 面積 = |det M|（det M = cos²tilt + sin²tilt·cos θ）
        for (th, tl, ax) in [(1.0, 0.5, 0.3), (2.5, 1.2, 2.0), (3.0, 1.4, 0.0)] {
            let m = mat(th, tl, ax);
            let det = m[0] * m[3] - m[1] * m[2];
            assert!((det - (tl.cos().powi(2) + tl.sin().powi(2) * th.cos())).abs() < 1e-9);
        }
        // tilt 90・axis 0 で横の軸のまわりに裏返る: x はそのまま、y が cos θ 倍
        let m = mat(1.0, std::f64::consts::FRAC_PI_2, 0.0);
        assert!((m[0] - 1.0).abs() < 1e-9 && m[1].abs() < 1e-9 && (m[3] - 1f64.cos()).abs() < 1e-9);
    }

    #[test]
    fn moves_and_loops() {
        let (w, h) = (120, 80);
        let t = Target { w, h, px: Vec::new(), mask: vec![true; w * h], params: Params::default(), palette: Vec::new(), digit: None };
        let red = [216.0, 102.0, 94.0];
        let mut shapes = vec![sh(60.0, 40.0, 30.0, [100.0, 150.0, 140.0])];
        shapes.extend((0..6).map(|i| sh(20.0 + i as f64 * 15.0, 40.0, 2.5, if i % 2 == 0 { red } else { [236.0, 122.0, 114.0] })));
        let mut tri = sh(60.0, 20.0, 3.0, red);
        tri.e = Geom::Tri([(57.0, 18.0), (63.0, 18.0), (60.0, 24.0)]);
        shapes.push(tri);
        let mut rect = sh(30.0, 60.0, 3.0, red);
        rect.e = Geom::Rect(Ellipse { x: 30.0, y: 60.0, rx: 4.0, ry: 2.0, a: 0.4 });
        shapes.push(rect);
        let scr = Screen::new(w, h, None);
        let o = Opts { len: 10.0, amount: 1.5, ..Opts::default() };
        let (n, _) = o.frames();
        for spec in [
            "d8665e",
            "d8665e:tol=10:soft=60:near=0.1:dir=mix:phase=random",
            "d8665e:move=swing:soft=60:tilt=50:axis=30:phase=wave:waves=1.5",
            "d8665e:move=orbit:tilt=60:near=0.08:dir=ccw",
            "d8665e:move=turn:soft=60:tilt=70:axis=90:sec=3",
            "d8665e:move=turn:face=keep:tilt=20",
            "d8665e:move=pulse:scale=0.9:soft=60",
            "d8665e:move=bob:bob-dir=30:phase=wave:wave-dir=90",
            "d8665e:move=spin:tilt=90:soft=30:sec=0.7",
        ] {
            let g = parse_group(spec).unwrap();
            let m = Motion::new(&t, &shapes, [30.0; 3], scr, vec![g], None, &[None], &o);
            // 大きな地の図形は動かない
            assert!(m.shapes[0].wt == 0.0, "{spec}");
            assert!(m.chosen()[0] >= 3, "{spec}");
            let fr = |f: usize| {
                let mut b = vec![0u8; scr.fw * scr.fh * 3];
                m.draw(&mut b, f as f64 / 30.0);
                b
            };
            assert!(fr(0) == fr(n), "ループ {spec}");
            assert!(fr(0) != fr(n / 3 + 1) || fr(0) != fr(n / 7 + 1), "動く {spec}");
        }
        // 層の動画（GDR-ANIM-058）: 回数を丸めず、強さ 0 は動かさずに描いた絵
        for spec in ["d8665e:sec=0.7", "d8665e:move=turn:sec=3", "d8665e:move=pulse"] {
            let m = Motion::new(&t, &shapes, [30.0; 3], scr, vec![parse_group(spec).unwrap()], None, &[None], &o).unrounded();
            assert!((m.cycles[0] - o.frames().1 / m.groups[0].sec).abs() < 1e-12, "{spec}");
            let mut still = m.canvas.clone();
            for s in &shapes {
                m.t.apply_alpha(&mut still, s, m.alpha);
            }
            assert_eq!(m.picture_k(1.3, 0.0), still, "{spec}");
            assert!(m.picture_k(1.3, 1.0) != still, "{spec}");
        }
        // なだらかな縁: tol 10 では明るい赤は重み 1 未満で、spin の回数は図形ごとに丸める
        let m = Motion::new(&t, &shapes, [30.0; 3], scr, vec![parse_group("d8665e:tol=10:soft=60:sec=1").unwrap()], None, &[None], &o);
        assert_eq!(m.counts[0][0], 5);
        let edge = m.shapes.iter().find(|s| s.wt > 0.0 && s.wt < 1.0).unwrap();
        assert_eq!(edge.ni, (10.0 * edge.wt).round());
        // box の範囲: 左の 3 つだけ（x < 50）
        let b = parse_group("d8665e:box=0,0,50,50").unwrap();
        let m = Motion::new(&t, &shapes, [30.0; 3], scr, vec![b], None, &[None], &o);
        assert_eq!(m.chosen()[0], 3);
    }
}
