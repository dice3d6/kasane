//! エフェクトの動画（GDR-ANIM-017・018・019）。元の写真を背景に、頭と終わりがつながるループを書く。
//! 種類は 5 つの族に属する: 散る（描いた図形の写し）・降る（画面全体の粒）・光る（範囲の中に作るもの）・揺らす（写真そのもの）。
//! 値は試作の画面（1080×1920）を基準にし、画面の短い辺に比べて縮める。

pub mod choose;
mod fall;
pub mod fire;
pub mod fire_sound;
pub mod hole;
mod light;
pub mod motion;
mod sand;
mod scatter;
mod sweep;
mod sway;
pub mod video;
mod warp;

use crate::fit::Shape;
use crate::geom::Geom;

pub use scatter::{leaf_color, sakura_color, vivid_color};
pub use hole::{BlackHole, Params as HoleParams};
pub use sand::Sand;
pub use fire::{Front as FireFront, Params as FireParams, Wildfire};
pub use motion::{parse_group as motion_group, Group as MotionGroup, Motion};
pub use sway::{parse_group as sway_group, Group as SwayGroup, Sway};

/// 図形を原点から k 倍する（砂で描いた絵を大きく描き直す。GDR-ANIM-023）
pub fn scaled(s: &Shape, k: f64) -> Shape {
    let e = match s.e {
        Geom::Ellipse(e) => Geom::Ellipse(crate::geom::Ellipse { x: e.x * k, y: e.y * k, rx: e.rx * k, ry: e.ry * k, a: e.a }),
        Geom::Rect(e) => Geom::Rect(crate::geom::Ellipse { x: e.x * k, y: e.y * k, rx: e.rx * k, ry: e.ry * k, a: e.a }),
        Geom::Glyph { e, d } => Geom::Glyph { e: crate::geom::Ellipse { x: e.x * k, y: e.y * k, rx: e.rx * k, ry: e.ry * k, a: e.a }, d },
        Geom::Tri(p) => Geom::Tri(p.map(|(x, y)| (x * k, y * k))),
    };
    Shape { e, color: s.color, delta: s.delta }
}
pub use sweep::{place as sweep_place, Sweep};

/// コマの数（毎秒）
pub const FPS: f64 = 30.0;
/// 長さ（秒）・量・背景を暗くする割合の範囲と既定。入口の検査と使い方・層の設定も使う（GDR-DEV-018）。野火と blackhole-move の長さの既定は別（`fire`・`hole`）
pub const LEN: (f64, f64) = (10.0, 60.0);
pub const LEN_DEFAULT: f64 = 15.0;
pub const AMOUNT: (f64, f64) = (0.1, 5.0);
pub const AMOUNT_DEFAULT: f64 = 1.0;
pub const DIM: (f64, f64) = (0.0, 1.0);
pub const DIM_DEFAULT: f64 = 0.0;
/// 種の上限（量で増やす分は種ではなく出る数で増やす。GDR-ANIM-018）
pub const MAX_SEEDS: usize = 5000;
/// 色を指定したとき、塗りの色とこの距離（RGB）以内の図形を種にする
pub const COLOR_DIST: f64 = 48.0;
/// 種の大きさ: 絵の長い辺に対する割合（試作の 3〜26 px ÷ 1920）
const SIZE_MIN: f64 = 3.0 / 1920.0;
const SIZE_MAX: f64 = 26.0 / 1920.0;

/// 族（GDR-ANIM-018）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Scatter,
    Fall,
    Light,
    Warp,
    /// 崩す（一度きり。描いた図形を全部使う。GDR-ANIM-020）
    Sweep,
}

/// 種類の表の 1 行（GDR-ANIM-019）
#[derive(Clone, Copy, Debug)]
pub struct Info {
    pub name: &'static str,
    pub ja: &'static str,
    pub family: Family,
    /// `--effect-region` を使うか
    pub region: bool,
    /// `--effect-color` を使うか
    pub color: bool,
    /// 風の既定（None なら風を使わない）
    pub wind: Option<f64>,
    /// 量が効くか
    pub amount: bool,
    /// 範囲の既定（絵の割合: 左・上・右・下）
    pub rect: (f64, f64, f64, f64),
}

const ALL: (f64, f64, f64, f64) = (0.0, 0.0, 1.0, 1.0);
const TOP: (f64, f64, f64, f64) = (0.0, 0.0, 1.0, 0.5);

/// 種類の表（GDR-ANIM-019）
pub const INFOS: [Info; 34] = [
    Info { name: "sakura", ja: "桜", family: Family::Scatter, region: true, color: true, wind: Some(180.0), amount: true, rect: ALL },
    Info { name: "petals", ja: "花びら", family: Family::Scatter, region: true, color: true, wind: Some(180.0), amount: true, rect: ALL },
    Info { name: "leaves", ja: "落ち葉", family: Family::Scatter, region: true, color: true, wind: Some(200.0), amount: true, rect: ALL },
    Info { name: "embers", ja: "火の粉", family: Family::Scatter, region: true, color: true, wind: Some(90.0), amount: true, rect: ALL },
    Info { name: "tornado", ja: "竜巻", family: Family::Scatter, region: true, color: true, wind: None, amount: true, rect: ALL },
    Info { name: "snow", ja: "雪", family: Family::Fall, region: false, color: false, wind: Some(200.0), amount: true, rect: ALL },
    Info { name: "rain", ja: "雨", family: Family::Fall, region: false, color: false, wind: Some(250.0), amount: true, rect: ALL },
    Info { name: "confetti", ja: "紙吹雪", family: Family::Fall, region: false, color: true, wind: Some(220.0), amount: true, rect: ALL },
    Info { name: "sakura-storm", ja: "桜吹雪", family: Family::Fall, region: false, color: false, wind: Some(190.0), amount: true, rect: ALL },
    Info { name: "bubbles", ja: "シャボン玉", family: Family::Fall, region: false, color: false, wind: Some(90.0), amount: true, rect: ALL },
    Info { name: "fireflies", ja: "蛍", family: Family::Light, region: true, color: true, wind: None, amount: true, rect: ALL },
    Info { name: "aurora", ja: "オーロラ", family: Family::Light, region: true, color: true, wind: None, amount: false, rect: TOP },
    Info { name: "rainbow", ja: "虹", family: Family::Light, region: true, color: false, wind: None, amount: false, rect: (0.0, 0.25, 1.0, 1.0) },
    Info { name: "meteor", ja: "流れ星", family: Family::Light, region: true, color: true, wind: Some(210.0), amount: true, rect: TOP },
    Info { name: "meteor-shower", ja: "流星群", family: Family::Light, region: true, color: true, wind: Some(210.0), amount: true, rect: TOP },
    Info { name: "lightning", ja: "雷", family: Family::Light, region: true, color: true, wind: None, amount: true, rect: ALL },
    Info { name: "sparkle", ja: "光の粒", family: Family::Light, region: true, color: false, wind: None, amount: true, rect: ALL },
    Info { name: "stars", ja: "星空", family: Family::Light, region: true, color: false, wind: None, amount: true, rect: TOP },
    Info { name: "moon", ja: "月", family: Family::Light, region: true, color: true, wind: Some(180.0), amount: false, rect: TOP },
    Info { name: "sun", ja: "太陽", family: Family::Light, region: true, color: true, wind: None, amount: false, rect: TOP },
    Info { name: "butterflies", ja: "蝶", family: Family::Light, region: true, color: true, wind: None, amount: true, rect: ALL },
    Info { name: "mirage", ja: "蜃気楼", family: Family::Warp, region: true, color: false, wind: None, amount: true, rect: (0.0, 2.0 / 3.0, 1.0, 1.0) },
    Info { name: "ripple", ja: "波紋", family: Family::Warp, region: true, color: false, wind: None, amount: true, rect: (0.0, 0.5, 1.0, 1.0) },
    Info { name: "sway", ja: "そよぐ", family: Family::Warp, region: true, color: true, wind: Some(180.0), amount: true, rect: ALL },
    Info { name: "motion", ja: "色の動き", family: Family::Warp, region: true, color: true, wind: None, amount: true, rect: ALL },
    Info { name: "tornado-away", ja: "竜巻で崩れる", family: Family::Sweep, region: false, color: false, wind: None, amount: false, rect: ALL },
    Info { name: "tornado-build", ja: "竜巻が組み上げる", family: Family::Sweep, region: false, color: false, wind: None, amount: false, rect: ALL },
    Info { name: "sand", ja: "砂になって描いた絵へ", family: Family::Sweep, region: false, color: true, wind: Some(180.0), amount: true, rect: ALL },
    Info { name: "sand-away", ja: "砂になって消える", family: Family::Sweep, region: false, color: true, wind: Some(180.0), amount: true, rect: ALL },
    Info { name: "wildfire", ja: "野火で描いた絵へ", family: Family::Sweep, region: false, color: true, wind: Some(90.0), amount: true, rect: ALL },
    Info { name: "wildfire-away", ja: "野火で燃え尽きる", family: Family::Sweep, region: false, color: true, wind: Some(90.0), amount: true, rect: ALL },
    Info { name: "blackhole-away", ja: "黒い穴に吸い込まれる", family: Family::Sweep, region: false, color: false, wind: None, amount: false, rect: ALL },
    Info { name: "blackhole-build", ja: "黒い穴から組み上がる", family: Family::Sweep, region: false, color: false, wind: None, amount: false, rect: ALL },
    Info { name: "blackhole-move", ja: "黒い穴が動いて組み上げ直す", family: Family::Sweep, region: false, color: false, wind: None, amount: false, rect: ALL },
];

/// `--effect-at` を使う種類（竜巻の足元・砂の崩れの始まり・野火の火の付く所・黒い穴の中心。GDR-ANIM-020・023・031・041）
pub fn uses_at(name: &str) -> bool {
    matches!(name, "tornado" | "tornado-away" | "tornado-build" | "sand" | "sand-away" | "wildfire" | "wildfire-away" | "blackhole-away" | "blackhole-build" | "blackhole-move")
}

/// 名前から種類の表の行を引く
pub fn info(name: &str) -> Option<&'static Info> {
    INFOS.iter().find(|i| i.name == name)
}

/// 種類の名前の一覧（使い方・誤りの文に使う）
pub fn names() -> String {
    INFOS.iter().map(|i| i.name).filter(|n| !HIDDEN.contains(n)).collect::<Vec<_>>().join("・")
}

/// 使い方・種類の一覧から隠す種類（コードと動きは残す。ユーザーの依頼。2026-12-04）
pub const HIDDEN: &[&str] = &["blackhole-move"];

/// 共通の指定
#[derive(Clone, Debug, PartialEq)]
pub struct Opts {
    /// 風の向き（度。0 = 右へ・90 = 上へ・180 = 左へ）
    pub wind: f64,
    /// 量（倍率）
    pub amount: f64,
    /// 長さ（秒）
    pub len: f64,
    pub seed: u64,
    /// 背景を暗くする（0〜1。背景に 1 − 値 を掛ける）
    pub dim: f64,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { wind: 180.0, amount: AMOUNT_DEFAULT, len: LEN_DEFAULT, seed: 0, dim: DIM_DEFAULT }
    }
}

impl Opts {
    /// コマの数と周期（秒）。周期はコマの数 ÷ 30 で、頭と終わりがつながる
    pub fn frames(&self) -> (usize, f64) {
        let n = (self.len * FPS).round().max(1.0) as usize;
        (n, n as f64 / FPS)
    }
}

/// 種: 評価の大きさの座標での中心・大きさ・向き（ラジアン）・塗りの色
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seed {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub angle: f64,
    pub color: [f64; 3],
}

/// 図形から種の形（中心・大きさ √(rx·ry)・向き）を取り出す。三角形は面積の同じ円の半径、向きはいちばん長い辺
pub fn seed_of(s: &Shape) -> Seed {
    let (x, y, size, angle) = match &s.e {
        Geom::Ellipse(e) | Geom::Rect(e) | Geom::Glyph { e, .. } => (e.x, e.y, (e.rx * e.ry).sqrt(), e.a),
        Geom::Tri(p) => {
            let area = ((p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1)).abs() / 2.0;
            let (mut best, mut ang) = (-1.0, 0.0);
            for i in 0..3 {
                let (a, b) = (p[i], p[(i + 1) % 3]);
                let l = (b.0 - a.0).hypot(b.1 - a.1);
                if l > best {
                    best = l;
                    ang = (b.1 - a.1).atan2(b.0 - a.0);
                }
            }
            ((p[0].0 + p[1].0 + p[2].0) / 3.0, (p[0].1 + p[1].1 + p[2].1) / 3.0, (area / std::f64::consts::PI).sqrt(), ang)
        }
    };
    Seed { x, y, size, angle, color: s.color }
}

/// 種類ごとの種の色の条件（`--effect-color` がないとき）
pub fn seed_rule(name: &str) -> fn([f64; 3]) -> bool {
    match name {
        "petals" => vivid_color,
        "leaves" => leaf_color,
        "embers" => scatter::ember_color,
        "tornado" => |_| true,
        _ => sakura_color,
    }
}

/// `--effect-color` の値と、`--effect-sway`・`--effect-motion` の組の頭（rrggbb をカンマで。1 色から）。what は誤りの文に出す名前
pub fn parse_colors(v: &str, what: &str) -> Result<Vec<[f64; 3]>, String> {
    v.split(',')
        .map(|w| {
            let h = w.trim().trim_start_matches('#');
            if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("{what}の色は rrggbb（16 進 6 桁）をカンマで並べます: {w}"));
            }
            let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64;
            Ok([c(0), c(2), c(4)])
        })
        .collect()
}

/// 0〜1 の乱数（番号と札から決まる。番号ごとに引くので、数が増えても残るものの動きは変わらない）
pub(crate) fn rnd(seed: u64, i: u64, k: u64) -> f64 {
    crate::rng::hash01(seed, i, k)
}

/// 1 本の乱数の列（番号ごと）
pub(crate) struct Rng(pub u64, pub u64, pub u64);
impl Rng {
    pub fn f(&mut self) -> f64 {
        self.2 += 1;
        rnd(self.0, self.1, self.2)
    }
    /// a〜b の一様
    pub fn r(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
}

/// 種を選ぶ。inside は評価の座標で範囲の内側か。long は絵の長い辺（評価の大きさ）。上限を超えたら等しい確率で間引く
pub fn pick(shapes: &[Shape], inside: impl Fn(f64, f64) -> bool, colors: Option<&[[f64; 3]]>, default: fn([f64; 3]) -> bool, long: f64, seed: u64) -> Vec<Seed> {
    let ok_color = |c: [f64; 3]| match colors {
        Some(cs) => cs.iter().any(|d| (0..3).map(|k| (c[k] - d[k]).powi(2)).sum::<f64>() <= COLOR_DIST * COLOR_DIST),
        None => default(c),
    };
    let mut v: Vec<(usize, Seed)> = shapes
        .iter()
        .map(seed_of)
        .enumerate()
        .filter(|(_, s)| s.size >= SIZE_MIN * long && s.size <= SIZE_MAX * long && ok_color(s.color) && inside(s.x, s.y))
        .collect();
    if v.len() > MAX_SEEDS {
        v.sort_by(|a, b| rnd(seed, a.0 as u64, 99).total_cmp(&rnd(seed, b.0 as u64, 99)));
        v.truncate(MAX_SEEDS);
        v.sort_by_key(|a| a.0);
    }
    v.into_iter().map(|(_, s)| s).collect()
}

/// 画面の配置: 絵の左上（ox, oy）・評価の座標から画面の画素への倍率・画面の大きさ・画面の中の絵の大きさ
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub ox: f64,
    pub oy: f64,
    pub scale: f64,
    pub fw: usize,
    pub fh: usize,
    pub iw: usize,
    pub ih: usize,
}

impl Place {
    /// 試作の画面（1080×1920）に対する縮尺。短い辺で比べる（横長の画面でも、同じ高さなら同じ大きさ）
    pub fn u(&self) -> f64 {
        self.fw.min(self.fh) as f64 / 1080.0
    }
}

/// 整数の分は必ず・端数は確率で、λ 個にする
pub(crate) fn count(lambda: f64, r: f64) -> usize {
    lambda.floor() as usize + usize::from(r < lambda.fract())
}

/// 風の速さ（風の向きへ）と重さ（下へ）を足した速さ（試作の (−風, 重さ) を θ で回した形。θ = 180 で試作と同じ）
pub fn velocity(theta_deg: f64, wind: f64, weight: f64) -> (f64, f64) {
    let th = theta_deg.to_radians();
    (wind * th.cos(), -wind * th.sin() + weight)
}

/// 周期 p の中で、狙いの周期 sec にいちばん近い「p の整数分の 1」の角の速さ（最低 1 回）
pub(crate) fn omega(p: f64, sec: f64) -> f64 {
    std::f64::consts::TAU * (p / sec).round().max(1.0) / p
}

/// 範囲（画面の画素ごとの内側と、外接の四角。光る・揺らす族。GDR-ANIM-018）
#[derive(Clone, Debug)]
pub struct Region {
    pub mask: Vec<bool>,
    pub w: usize,
    /// 外接の四角（左・上・右・下。画面の座標）
    pub bbox: (f64, f64, f64, f64),
}

impl Region {
    /// 画面の中の絵の画素 (x, y)（0〜iw・0〜ih）が内側かで作る
    pub fn new(pl: &Place, inside: impl Fn(f64, f64) -> bool) -> Region {
        let mut mask = vec![false; pl.fw * pl.fh];
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let (ox, oy) = (pl.ox as usize, pl.oy as usize);
        for y in 0..pl.ih {
            for x in 0..pl.iw {
                if inside(x as f64 + 0.5, y as f64 + 0.5) {
                    let (sx, sy) = (x + ox, y + oy);
                    if sx < pl.fw && sy < pl.fh {
                        mask[sy * pl.fw + sx] = true;
                        x0 = x0.min(sx as f64);
                        y0 = y0.min(sy as f64);
                        x1 = x1.max(sx as f64 + 1.0);
                        y1 = y1.max(sy as f64 + 1.0);
                    }
                }
            }
        }
        if x0 > x1 {
            (x0, y0, x1, y1) = (pl.ox, pl.oy, pl.ox + pl.iw as f64, pl.oy + pl.ih as f64);
        }
        Region { mask, w: pl.fw, bbox: (x0, y0, x1, y1) }
    }

    /// 絵の割合の四角で作る
    pub fn rect(pl: &Place, r: (f64, f64, f64, f64)) -> Region {
        let (iw, ih) = (pl.iw as f64, pl.ih as f64);
        Region::new(pl, |x, y| x >= r.0 * iw && x < r.2 * iw && y >= r.1 * ih && y < r.3 * ih)
    }

    pub fn inside(&self, x: f64, y: f64) -> bool {
        if x < 0.0 || y < 0.0 {
            return false;
        }
        let (xi, yi) = (x as usize, y as usize);
        xi < self.w && self.mask.get(yi * self.w + xi).copied().unwrap_or(false)
    }

    /// 内側の 1 点（外接の四角の中で選び直す。見つからなければ四角の中心）
    pub(crate) fn sample(&self, r: &mut Rng) -> (f64, f64) {
        let (x0, y0, x1, y1) = self.bbox;
        for _ in 0..200 {
            let (x, y) = (r.r(x0, x1), r.r(y0, y1));
            if self.inside(x, y) {
                return (x, y);
            }
        }
        ((x0 + x1) / 2.0, (y0 + y1) / 2.0)
    }

    pub fn width(&self) -> f64 {
        self.bbox.2 - self.bbox.0
    }
}

/// 描く道具（画面の u8 の RGB に重ねる）
pub(crate) mod draw;

/// HSV（色相は度）
pub(crate) fn hsv(c: [f64; 3]) -> (f64, f64, f64) {
    let [r, g, b] = c.map(|v| v / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d <= 1e-9 {
        0.0
    } else if mx == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if mx > 0.0 { d / mx } else { 0.0 }, mx)
}

/// HSV から RGB（0〜255）
pub(crate) fn rgb_of(h: f64, s: f64, v: f64) -> [f64; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [(r + m) * 255.0, (g + m) * 255.0, (b + m) * 255.0]
}

/// 写真から色を取る（GDR-ANIM-018）: 色相の 12 の組・S × V の重み・5% 以上・6 色まで・明るく鮮やかに。3 色に満たなければ fill で補う
pub fn photo_palette(px: &[f64], opaque: Option<&[bool]>, fill: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut wsum = [0.0f64; 12];
    let mut csum = [[0.0f64; 3]; 12];
    let mut total = 0.0;
    for (i, c) in px.chunks(3).enumerate() {
        if opaque.is_some_and(|o| !o[i]) {
            continue;
        }
        let c = [c[0], c[1], c[2]];
        let (h, s, v) = hsv(c);
        if s < 0.25 {
            continue;
        }
        let g = (((h + 15.0) / 30.0) as usize) % 12;
        let wt = s * v;
        wsum[g] += wt;
        for k in 0..3 {
            csum[g][k] += c[k] * wt;
        }
        total += wt;
    }
    let mut groups: Vec<usize> = (0..12).filter(|&g| total > 0.0 && wsum[g] >= 0.05 * total).collect();
    groups.sort_by(|&a, &b| wsum[b].total_cmp(&wsum[a]));
    groups.truncate(6);
    let mut out: Vec<[f64; 3]> = groups
        .iter()
        .map(|&g| {
            let c = csum[g].map(|v| v / wsum[g]);
            let (h, s, v) = hsv(c);
            rgb_of(h, s.max(0.55), v.max(0.75))
        })
        .collect();
    for f in fill {
        if out.len() >= 3 {
            break;
        }
        out.push(*f);
    }
    out
}

/// 1 つのエフェクト（時刻 t のコマを、背景の写しの上に描く）
pub trait Fx: Sync {
    fn draw(&self, buf: &mut [u8], t: f64);
    /// 組の時刻 ts のコマを描く前に、1 本のスレッドで呼ぶ（動画の層を前もって読む。GDR-ANIM-036）。既定は何もしない
    fn prepare(&self, _ts: &[f64]) -> std::io::Result<()> {
        Ok(())
    }
    /// 知らせに出す 1 行（数など）
    fn note(&self) -> String;
}

/// 作るのに要るもの
pub struct Ctx<'a> {
    pub name: &'a str,
    pub seeds: &'a [Seed],
    pub pl: Place,
    pub o: Opts,
    /// 範囲（光る・揺らす族と竜巻。なければ種類の既定）
    pub region: Region,
    /// 色（指定・写真から・種類の既定）
    pub colors: Vec<[f64; 3]>,
    /// 背景（暗くした後）。揺らす族が使う
    pub base: &'a [u8],
    /// 竜巻の足元（画面の座標。`--effect-at`）
    pub at: Option<(f64, f64)>,
}

/// 種類のエフェクトを作る
pub fn build(c: &Ctx) -> Box<dyn Fx> {
    match c.name {
        "sakura" | "petals" | "leaves" => Box::new(scatter::petals(c)),
        "embers" => Box::new(scatter::Embers::new(c)),
        "tornado" => Box::new(scatter::Tornado::new(c)),
        "snow" | "rain" | "confetti" | "sakura-storm" => Box::new(fall::Fall::new(c)),
        "bubbles" => Box::new(fall::Bubbles::new(c)),
        "mirage" | "ripple" => Box::new(warp::Warp::new(c)),
        _ => light::build(c),
    }
}

/// 回数の書き方: 整数ならそのまま、丸めない回数（層の動画）は小数 1 桁
pub fn times(n: f64) -> String {
    if n.fract() == 0.0 { format!("{n}") } else { format!("{n:.1}") }
}

/// 花びらの組の、同時に出ている写しの枚数の平均（GDR-ANIM-025）
pub fn on_screen(c: &Ctx, vel: (f64, f64)) -> f64 {
    scatter::petals_slide(c, vel).on_screen()
}

/// 花びらの組を、絵が流れる形で作る（vel はカメラの速さ。画素毎秒。GDR-ANIM-026）
pub fn build_slide(c: &Ctx, vel: (f64, f64)) -> Box<dyn Fx> {
    Box::new(scatter::petals_slide(c, vel))
}

/// 流れの速さを、ループの長さで鏡写しの 1 周（絵 2 枚分）の整数倍になるように丸める（ループがつながる。GDR-ANIM-026）。
/// dir は絵が流れる向き（度）・speed は画素毎秒・(iw, ih) は絵の大きさ・period はループの長さ。返すのはカメラの速さ
pub fn loop_slide(dir: f64, speed: f64, iw: usize, ih: usize, period: f64) -> (f64, f64) {
    let th = dir.to_radians();
    let (cx, cy) = (-speed * th.cos(), speed * th.sin());
    let snap = |v: f64, n: usize| (v * period / (2.0 * n as f64)).round() * 2.0 * n as f64 / period;
    let (mut x, mut y) = (snap(cx, iw), snap(cy, ih));
    if speed > 0.0 && x == 0.0 && y == 0.0 {
        // 遅すぎて 0 に丸まったら、向きの強い側を 1 周に
        if cx.abs() >= cy.abs() {
            x = cx.signum() * 2.0 * iw as f64 / period;
        } else {
            y = cy.signum() * 2.0 * ih as f64 / period;
        }
    }
    (x, y)
}

/// 種類の既定の色（`--effect-color` も写真からの色もないとき。写真から取るときの補いにも使う）
pub fn default_colors(name: &str) -> Vec<[f64; 3]> {
    match name {
        "fireflies" => vec![[190.0, 255.0, 90.0]],
        "aurora" => vec![[80.0, 255.0, 150.0], [60.0, 220.0, 230.0], [190.0, 90.0, 255.0]],
        "meteor" | "meteor-shower" => vec![[235.0, 240.0, 255.0]],
        "lightning" => vec![[200.0, 215.0, 255.0]],
        "moon" => vec![[255.0, 246.0, 215.0]],
        "sun" => vec![[255.0, 245.0, 210.0]],
        "confetti" | "butterflies" => vec![[255.0, 80.0, 110.0], [255.0, 200.0, 60.0], [70.0, 170.0, 255.0], [120.0, 220.0, 110.0], [200.0, 120.0, 255.0], [255.0, 150.0, 60.0]],
        _ => vec![[255.0; 3]],
    }
}

mod out;
pub use out::*;

#[cfg(test)]
pub(crate) mod tests;
