//! エフェクトの動画（GDR-ANIM-017・018・019）。元の写真を背景に、頭と終わりがつながるループを書く。
//! 種類は 5 つの族に属する: 散る（描いた図形の写し）・降る（画面全体の粒）・光る（範囲の中に作るもの）・揺らす（写真そのもの）。
//! 値は試作の画面（1080×1920）を基準にし、画面の短い辺に比べて縮める。

mod fall;
pub mod fire;
pub mod fire_sound;
pub mod hole;
mod light;
mod sand;
mod scatter;
mod sweep;
mod sway;
pub mod video;
mod warp;

use crate::fit::Shape;
use crate::geom::Geom;
use crate::movie::{Open, Sink};

pub use scatter::{leaf_color, sakura_color, vivid_color};
pub use hole::{BlackHole, Params as HoleParams};
pub use sand::Sand;
pub use fire::{Front as FireFront, Params as FireParams, Wildfire};
pub use sway::{parse_group as sway_group, Group as SwayGroup, Sway};

/// 図形を原点から k 倍する（砂で描いた絵を大きく描き直す。GDR-ANIM-023）
pub fn scaled(s: &Shape, k: f64) -> Shape {
    let e = match s.e {
        Geom::Ellipse(e) => Geom::Ellipse(crate::geom::Ellipse { x: e.x * k, y: e.y * k, rx: e.rx * k, ry: e.ry * k, a: e.a }),
        Geom::Rect(e) => Geom::Rect(crate::geom::Ellipse { x: e.x * k, y: e.y * k, rx: e.rx * k, ry: e.ry * k, a: e.a }),
        Geom::Digit { e, d } => Geom::Digit { e: crate::geom::Ellipse { x: e.x * k, y: e.y * k, rx: e.rx * k, ry: e.ry * k, a: e.a }, d },
        Geom::Tri(p) => Geom::Tri(p.map(|(x, y)| (x * k, y * k))),
    };
    Shape { e, color: s.color, delta: s.delta }
}
pub use sweep::{place as sweep_place, Sweep};

/// コマの数（毎秒）
pub const FPS: f64 = 30.0;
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
pub const INFOS: [Info; 33] = [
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
    INFOS.iter().map(|i| i.name).collect::<Vec<_>>().join("・")
}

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
        Opts { wind: 180.0, amount: 1.0, len: 15.0, seed: 0, dim: 0.0 }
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
        Geom::Ellipse(e) | Geom::Rect(e) | Geom::Digit { e, .. } => (e.x, e.y, (e.rx * e.ry).sqrt(), e.a),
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

/// `--effect-color` の値（rrggbb をカンマで。1 色から）
pub fn parse_colors(v: &str) -> Result<Vec<[f64; 3]>, String> {
    v.split(',')
        .map(|w| {
            let h = w.trim().trim_start_matches('#');
            if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("--effect-color の色は rrggbb（16 進 6 桁）をカンマで並べます: {w}"));
            }
            let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64;
            Ok([c(0), c(2), c(4)])
        })
        .collect()
}

/// 0〜1 の乱数（番号と札から決まる。番号ごとに引くので、数が増えても残るものの動きは変わらない）
pub(crate) fn rnd(seed: u64, i: u64, k: u64) -> f64 {
    let z = crate::rng::mix(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ crate::rng::mix(i.wrapping_mul(0xD1B5_4A32_D192_ED03) ^ k));
    (z >> 11) as f64 / (1u64 << 53) as f64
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
pub(crate) mod draw {
    /// 半透明で重ねる
    #[inline]
    pub fn blend(buf: &mut [u8], o: usize, col: [f64; 3], a: f64) {
        for k in 0..3 {
            let v = buf[o + k] as f64;
            buf[o + k] = (v + (col[k] - v) * a).round().clamp(0.0, 255.0) as u8;
        }
    }

    /// 光を足す（白を超えない）
    #[inline]
    pub fn add(buf: &mut [u8], o: usize, col: [f64; 3], a: f64) {
        for k in 0..3 {
            let v = buf[o + k] as f64;
            buf[o + k] = (v + col[k] * a).round().clamp(0.0, 255.0) as u8;
        }
    }

    fn bounds(w: usize, h: usize, cx: f64, cy: f64, r: f64) -> Option<(usize, usize, usize, usize)> {
        if cx + r < 0.0 || cx - r > w as f64 || cy + r < 0.0 || cy - r > h as f64 || w == 0 || h == 0 {
            return None;
        }
        Some(((cx - r).max(0.0) as usize, (cx + r).min(w as f64 - 1.0) as usize, (cy - r).max(0.0) as usize, (cy + r).min(h as f64 - 1.0) as usize))
    }

    /// 回した楕円（2×2 の標本で縁をならす。半透明）
    pub fn ellipse(buf: &mut [u8], w: usize, h: usize, (sx, sy, rx, ry, rot, al): (f64, f64, f64, f64, f64, f64), col: [f64; 3]) {
        let rmax = rx.max(ry) + 1.0;
        if sx + rmax < 0.0 || sx - rmax > w as f64 || sy + rmax < 0.0 || sy - rmax > h as f64 || al <= 0.0 || rx < 0.3 || ry < 0.3 {
            return;
        }
        let (c, s) = (rot.to_radians().cos(), rot.to_radians().sin());
        let (x0, x1) = ((sx - rmax).max(0.0) as usize, (sx + rmax).min(w as f64 - 1.0) as usize);
        let (y0, y1) = ((sy - rmax).max(0.0) as usize, (sy + rmax).min(h as f64 - 1.0) as usize);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let mut cov = 0.0;
                for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let (dx, dy) = (x as f64 + ox - sx, y as f64 + oy - sy);
                    let (a, b) = ((dx * c + dy * s) / rx, (-dx * s + dy * c) / ry);
                    if a * a + b * b <= 1.0 {
                        cov += 0.25;
                    }
                }
                if cov > 0.0 {
                    blend(buf, (y * w + x) * 3, col, al * cov);
                }
            }
        }
    }

    /// 回した長方形（半分の幅 hw・高さ hh。2×2 の標本。半透明）
    pub fn rect(buf: &mut [u8], w: usize, h: usize, (sx, sy, hw, hh, rot, al): (f64, f64, f64, f64, f64, f64), col: [f64; 3]) {
        if al <= 0.0 || hw < 0.2 || hh < 0.2 {
            return;
        }
        let Some((x0, x1, y0, y1)) = bounds(w, h, sx, sy, hw.hypot(hh) + 1.0) else { return };
        let (c, s) = (rot.to_radians().cos(), rot.to_radians().sin());
        for y in y0..=y1 {
            for x in x0..=x1 {
                let mut cov = 0.0;
                for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let (dx, dy) = (x as f64 + ox - sx, y as f64 + oy - sy);
                    if (dx * c + dy * s).abs() <= hw && (-dx * s + dy * c).abs() <= hh {
                        cov += 0.25;
                    }
                }
                if cov > 0.0 {
                    blend(buf, (y * w + x) * 3, col, al * cov);
                }
            }
        }
    }

    /// 縁をぼかした丸（半径の外側 soft の割合で 0 へ）。add なら光を足す
    pub fn disc(buf: &mut [u8], w: usize, h: usize, cx: f64, cy: f64, r: f64, soft: f64, col: [f64; 3], al: f64, add_: bool) {
        if al <= 0.0 || r <= 0.0 {
            return;
        }
        let Some((x0, x1, y0, y1)) = bounds(w, h, cx, cy, r + 1.0) else { return };
        let edge = (soft * r).max(0.8);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
                let c = ((r - d) / edge).clamp(0.0, 1.0);
                if c > 0.0 {
                    let o = (y * w + x) * 3;
                    if add_ {
                        add(buf, o, col, al * c);
                    } else {
                        blend(buf, o, col, al * c);
                    }
                }
            }
        }
    }

    /// 光のにじみ（ガウス。半径 r の 3 倍まで。光を足す）
    pub fn glow(buf: &mut [u8], w: usize, h: usize, cx: f64, cy: f64, r: f64, col: [f64; 3], al: f64) {
        if al <= 0.003 || r <= 0.0 {
            return;
        }
        let Some((x0, x1, y0, y1)) = bounds(w, h, cx, cy, 3.0 * r) else { return };
        let k = 1.0 / (r * r);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d2 = (x as f64 + 0.5 - cx).powi(2) + (y as f64 + 0.5 - cy).powi(2);
                let v = al * (-d2 * k).exp();
                if v > 0.004 {
                    add(buf, (y * w + x) * 3, col, v);
                }
            }
        }
    }

    /// 線（尾 (x0, y0) から頭 (x1, y1)。半分の太さ hw。濃さは尾 a0 から頭 a1 へ）。add なら光を足す
    #[allow(clippy::too_many_arguments)]
    pub fn streak(buf: &mut [u8], w: usize, h: usize, (x0, y0): (f64, f64), (x1, y1): (f64, f64), hw: f64, col: [f64; 3], (a0, a1): (f64, f64), add_: bool) {
        if a0 <= 0.0 && a1 <= 0.0 {
            return;
        }
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l2 = dx * dx + dy * dy;
        let pad = hw + 1.0;
        let (bx0, bx1) = (x0.min(x1) - pad, x0.max(x1) + pad);
        let (by0, by1) = (y0.min(y1) - pad, y0.max(y1) + pad);
        if bx1 < 0.0 || by1 < 0.0 || bx0 > w as f64 || by0 > h as f64 || w == 0 || h == 0 {
            return;
        }
        let (ix0, ix1) = (bx0.max(0.0) as usize, bx1.min(w as f64 - 1.0) as usize);
        let (iy0, iy1) = (by0.max(0.0) as usize, by1.min(h as f64 - 1.0) as usize);
        for y in iy0..=iy1 {
            for x in ix0..=ix1 {
                let (px, py) = (x as f64 + 0.5 - x0, y as f64 + 0.5 - y0);
                let t = if l2 > 0.0 { ((px * dx + py * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let d = (px - t * dx).hypot(py - t * dy);
                let c = (hw + 0.5 - d).clamp(0.0, 1.0);
                if c > 0.0 {
                    let a = c * (a0 + (a1 - a0) * t);
                    let o = (y * w + x) * 3;
                    if add_ {
                        add(buf, o, col, a);
                    } else {
                        blend(buf, o, col, a);
                    }
                }
            }
        }
    }
}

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

/// コマ f を描く
pub fn frame(base: &[u8], fx: &dyn Fx, f: usize) -> Vec<u8> {
    let mut buf = base.to_vec();
    fx.draw(&mut buf, f as f64 / FPS);
    buf
}

/// 背景を暗くする（GDR-ANIM-018）
pub fn dim(base: &mut [u8], v: f64) {
    if v > 0.0 {
        let k = 1.0 - v.clamp(0.0, 1.0);
        for p in base.iter_mut() {
            *p = (*p as f64 * k).round() as u8;
        }
    }
}

/// ループの動画を書く（コマはスレッドに分けて描く）
pub fn write<S: Sink>(base: &[u8], pl: &Place, fx: &dyn Fx, o: &Opts, threads: usize, open: impl Open<S>) -> std::io::Result<S::Out> {
    let (n, _) = o.frames();
    let mut mov = open(pl.fw, pl.fh, n)?;
    let chunk = threads.max(1) * 2;
    let mut f = 0;
    while f < n {
        let ids: Vec<usize> = (f..(f + chunk).min(n)).collect();
        let ts = |a: usize| (a..(a + chunk).min(n)).map(|k| k as f64 / FPS).collect::<Vec<_>>();
        if f == 0 {
            fx.prepare(&ts(0))?;
        }
        // 描く間に次の組を前もって読む（動画の層。GDR-ANIM-036）
        let (imgs, ready): (Vec<Vec<u8>>, std::io::Result<()>) = std::thread::scope(|sc| {
            let hs: Vec<_> = ids.iter().map(|&k| sc.spawn(move || frame(base, fx, k))).collect();
            let next = f + ids.len();
            let pre = sc.spawn(move || if next < n { fx.prepare(&ts(next)) } else { Ok(()) });
            (hs.into_iter().map(|h| h.join().unwrap()).collect(), pre.join().unwrap())
        });
        ready?;
        for im in &imgs {
            mov.push(im)?;
        }
        f += ids.len();
    }
    mov.finish()
}

/// 透明のコマ（GDR-ANIM-021）: 黒の地に描いた black と白の地に描いた white から RGBA（透明を掛けない色）を求める。
/// 不透明さ A = 1 − min(白 − 黒) / 255・色 = 黒 ÷ A。半透明で重ねる描き方なら、写真 p に「色·A + p·(1 − A)」で重ねると元に戻る
pub fn matte(black: &[u8], white: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(black.len() / 3 * 4);
    for (b, w) in black.chunks(3).zip(white.chunks(3)) {
        let d = (0..3).map(|k| w[k] as i32 - b[k] as i32).min().unwrap().clamp(0, 255);
        let a = 255 - d;
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        for &v in b {
            out.push(((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8);
        }
        out.push(a as u8);
    }
    out
}

/// 透明のコマ f を描く（地は暗くする割合 dim のぶんだけ黒い膜。GDR-ANIM-021）
pub fn frame_alpha(fx: &dyn Fx, len: usize, dim: f64, f: usize) -> Vec<u8> {
    let mut white = vec![255u8; len];
    self::dim(&mut white, dim);
    let black = frame(&vec![0u8; len], fx, f);
    let white = frame(&white, fx, f);
    matte(&black, &white)
}

/// ループの動画を透明で書く（写真は入れない。GDR-ANIM-021）
pub fn write_alpha<S: Sink>(pl: &Place, fx: &dyn Fx, o: &Opts, threads: usize, open: impl Open<S>) -> std::io::Result<S::Out> {
    let (n, _) = o.frames();
    let len = pl.fw * pl.fh * 3;
    let mut mov = open(pl.fw, pl.fh, n)?;
    let chunk = threads.max(1) * 2;
    let mut f = 0;
    while f < n {
        let ids: Vec<usize> = (f..(f + chunk).min(n)).collect();
        let imgs: Vec<Vec<u8>> = std::thread::scope(|sc| {
            let hs: Vec<_> = ids.iter().map(|&k| sc.spawn(move || frame_alpha(fx, len, o.dim, k))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for im in &imgs {
            mov.push(im)?;
        }
        f += ids.len();
    }
    mov.finish()
}

/// 画面のコマ: 絵（w×h）を (ox, oy) に置き、余白を色 m で埋める（透明で書くとき。余白をぼかした絵にしない。GDR-ANIM-024）
pub fn render_margin(scr: &crate::movie::Screen, pic: &[f64], m: [f64; 3], buf: &mut [u8]) {
    let (fw, ox, oy, w, h) = (scr.fw, scr.ox, scr.oy, scr.w, scr.h);
    let to = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    for (i, p) in buf.chunks_exact_mut(3).enumerate() {
        let (x, y) = (i % fw, i / fw);
        let c = if x >= ox && x < ox + w && y >= oy && y < oy + h {
            let o = ((y - oy) * w + x - ox) * 3;
            [pic[o], pic[o + 1], pic[o + 2]]
        } else {
            m
        };
        p.copy_from_slice(&c.map(to));
    }
}

/// 透明の動画を、下のものを黒にした fx_black と白にした fx_white の 2 つから書く（砂。GDR-ANIM-024）
pub fn write_matte<S: Sink>(pl: &Place, fx_black: &dyn Fx, fx_white: &dyn Fx, o: &Opts, threads: usize, open: impl Open<S>) -> std::io::Result<S::Out> {
    let (n, _) = o.frames();
    let len = pl.fw * pl.fh * 3;
    let mut mov = open(pl.fw, pl.fh, n)?;
    let chunk = threads.max(1) * 2;
    let mut f = 0;
    while f < n {
        let ids: Vec<usize> = (f..(f + chunk).min(n)).collect();
        let ts = |a: usize| (a..(a + chunk).min(n)).map(|k| k as f64 / FPS).collect::<Vec<_>>();
        let prep = |a: usize| -> std::io::Result<()> {
            fx_black.prepare(&ts(a))?;
            fx_white.prepare(&ts(a))
        };
        if f == 0 {
            prep(0)?;
        }
        let (imgs, ready): (Vec<Vec<u8>>, std::io::Result<()>) = std::thread::scope(|sc| {
            let hs: Vec<_> = ids.iter().map(|&k| sc.spawn(move || matte(&frame(&vec![0u8; len], fx_black, k), &frame(&vec![0u8; len], fx_white, k)))).collect();
            let next = f + ids.len();
            let pre = sc.spawn(move || if next < n { prep(next) } else { Ok(()) });
            (hs.into_iter().map(|h| h.join().unwrap()).collect(), pre.join().unwrap())
        });
        ready?;
        for im in &imgs {
            mov.push(im)?;
        }
        f += ids.len();
    }
    mov.finish()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::geom::Ellipse;

    pub fn sh(x: f64, y: f64, r: f64, c: [f64; 3]) -> Shape {
        Shape { e: Geom::Ellipse(Ellipse { x, y, rx: r, ry: r, a: 0.3 }), color: c, delta: 0.0 }
    }

    pub const PINK: [f64; 3] = [250.0, 220.0, 230.0];

    pub fn place(fw: usize, fh: usize) -> Place {
        Place { ox: 0.0, oy: 0.0, scale: 1.0, fw, fh, iw: fw, ih: fh }
    }

    /// 種類 name を作り、長さ 10・15・23.4 秒で、周期のコマが最初のコマと同じかを確かめる
    pub fn loops(name: &str, seeds: &[Seed]) {
        let pl = place(216, 384);
        let base: Vec<u8> = (0..216 * 384 * 3).map(|i| ((i / 3 % 216) * 5 + (i / 3 / 216) * 3 + i % 3 * 40) as u8).collect();
        let inf = info(name).unwrap();
        for len in [10.0, 15.0, 23.4] {
            let o = Opts { len, wind: inf.wind.unwrap_or(180.0), ..Opts::default() };
            let (n, _) = o.frames();
            let c = Ctx { name, seeds, pl, o, region: Region::rect(&pl, inf.rect), colors: default_colors(name), base: &base, at: None };
            let fx = build(&c);
            let a = frame(&base, fx.as_ref(), 0);
            assert!(a == frame(&base, fx.as_ref(), n), "{name} len {len} does not loop");
            // 何か描いている（どこかのコマが背景と違う）
            assert!((0..n).step_by(7).any(|f| frame(&base, fx.as_ref(), f) != base), "{name} len {len} draws nothing");
        }
    }

    #[test]
    fn picks_seeds() {
        // 長い辺 1000 なら大きさ 1.56〜13.54。色は sakura の条件・範囲は inside
        let ss = vec![sh(10.0, 10.0, 5.0, PINK), sh(20.0, 10.0, 1.0, PINK), sh(30.0, 10.0, 20.0, PINK), sh(40.0, 10.0, 5.0, [120.0, 160.0, 140.0]), sh(600.0, 10.0, 5.0, PINK)];
        let v = pick(&ss, |x, _| x < 500.0, None, sakura_color, 1000.0, 0);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].x, v[0].size), (10.0, 5.0));
        // 色を指定: 48 以内
        let v = pick(&ss, |_, _| true, Some(&[[125.0, 160.0, 140.0]]), sakura_color, 1000.0, 0);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].x, 40.0);
        // 上限で間引く（順は元のまま・種で変わる）
        let many: Vec<Shape> = (0..6000).map(|i| sh(i as f64 * 0.15, 0.0, 5.0, PINK)).collect();
        let a = pick(&many, |_, _| true, None, sakura_color, 1000.0, 1);
        assert_eq!(a.len(), MAX_SEEDS);
        assert!(a.windows(2).all(|w| w[0].x < w[1].x));
        assert_ne!(a, pick(&many, |_, _| true, None, sakura_color, 1000.0, 2));
        // 三角形: 面積の同じ円の半径・いちばん長い辺の向き
        let t = Shape { e: Geom::Tri([(0.0, 0.0), (4.0, 0.0), (0.0, 2.0)]), color: PINK, delta: 0.0 };
        let s = seed_of(&t);
        assert!((s.size - (4.0 / std::f64::consts::PI).sqrt()).abs() < 1e-9);
        assert!((s.angle - (2.0f64).atan2(-4.0)).abs() < 1e-9);
        assert_eq!(parse_colors("f4c6d4, #FFFFFF").unwrap(), vec![[244.0, 198.0, 212.0], [255.0; 3]]);
        assert!(parse_colors("f4c6").is_err());
    }

    #[test]
    fn wind_matches_prototype() {
        // θ = 180 で試作の (−風, 重さ)。θ = 0 は左右の鏡、θ = 90 は上へ
        let (vx, vy) = velocity(180.0, 200.0, 50.0);
        assert!((vx + 200.0).abs() < 1e-9 && (vy - 50.0).abs() < 1e-9);
        let (vx, vy) = velocity(0.0, 200.0, 50.0);
        assert!((vx - 200.0).abs() < 1e-9 && (vy - 50.0).abs() < 1e-9);
        let (vx, vy) = velocity(90.0, 200.0, 50.0);
        assert!(vx.abs() < 1e-9 && (vy + 150.0).abs() < 1e-9);
    }

    #[test]
    fn table() {
        // 24 種類・名前は重ならない・降る族と揺らす族は範囲を使わない／揺らす族は色を使わない
        assert_eq!(INFOS.len(), 33);
        for (i, a) in INFOS.iter().enumerate() {
            assert!(INFOS[i + 1..].iter().all(|b| b.name != a.name));
            assert!(!(a.family == Family::Fall && a.region));
            // 揺らす族で色を使うのは sway だけ（そよぐ図形の色。GDR-ANIM-027）
            assert!(!(a.family == Family::Warp && a.color) || a.name == "sway");
        }
        assert!(info("snow").is_some() && info("hail").is_none());
    }

    #[test]
    fn palettes_from_photo() {
        // 赤 70%・青 25%・灰 5%（鮮やかさが足りない）: 赤と青を取り、3 色に満たない分を補う。赤が先
        let mut px = Vec::new();
        for i in 0..100 {
            px.extend_from_slice(&if i < 70 { [200.0, 30.0, 40.0] } else if i < 95 { [30.0, 60.0, 200.0] } else { [128.0; 3] });
        }
        let p = photo_palette(&px, None, &[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
        assert_eq!(p.len(), 3);
        let (h0, s0, v0) = hsv(p[0]);
        assert!((h0 < 15.0 || h0 > 345.0) && s0 >= 0.55 - 1e-9 && v0 >= 0.75 - 1e-9, "{h0} {s0} {v0}");
        assert!((hsv(p[1]).0 - 230.0).abs() < 20.0);
        assert_eq!(p[2], [1.0, 2.0, 3.0]);
        // 透明な所は数えない
        let op: Vec<bool> = (0..100).map(|i| i >= 70).collect();
        assert!((hsv(photo_palette(&px, Some(&op), &[])[0]).0 - 230.0).abs() < 20.0);
    }

    #[test]
    fn regions() {
        let pl = Place { ox: 10.0, oy: 20.0, scale: 1.0, fw: 100, fh: 100, iw: 80, ih: 60 };
        let r = Region::rect(&pl, (0.0, 0.0, 1.0, 0.5));
        assert_eq!(r.bbox, (10.0, 20.0, 90.0, 50.0));
        assert!(r.inside(15.0, 25.0) && !r.inside(15.0, 55.0) && !r.inside(5.0, 25.0));
        let mut g = Rng(0, 0, 0);
        assert!((0..50).all(|_| {
            let (x, y) = r.sample(&mut g);
            r.inside(x, y)
        }));
    }

    #[test]
    fn writes_all_frames() {
        let pl = place(16, 8);
        let o = Opts { len: 10.0, ..Opts::default() };
        let base = vec![0u8; 16 * 8 * 3];
        let c = Ctx { name: "sakura", seeds: &[], pl, o: o.clone(), region: Region::rect(&pl, ALL), colors: vec![], base: &base, at: None };
        let fx = build(&c);
        let out = write(&base, &pl, fx.as_ref(), &o, 2, crate::movie::mem).unwrap();
        let mdat = u32::from_be_bytes(out[20..24].try_into().unwrap()) as usize;
        assert_eq!(mdat, 8 + 300 * 16 * 8 * 3);
    }

    /// 透明のコマを地 base に重ねる
    fn over(rgba: &[u8], base: &[u8]) -> Vec<u8> {
        rgba.chunks(4).zip(base.chunks(3)).flat_map(|(c, p)| (0..3).map(move |k| (c[k] as f64 * c[3] as f64 / 255.0 + p[k] as f64 * (1.0 - c[3] as f64 / 255.0)).round() as u8)).collect()
    }

    #[test]
    fn alpha_frames() {
        // GDR-ANIM-021: 透明のコマを写真に重ねたものと、写真に描いたコマを比べる
        let pl = place(216, 384);
        let base: Vec<u8> = (0..216 * 384 * 3).map(|i| ((i / 3 % 216) * 5 + (i / 3 / 216) * 3 + i % 3 * 40) as u8).collect();
        let seeds: Vec<Seed> = (0..40).map(|i| seed_of(&sh(10.0 + i as f64 * 5.0, 30.0 + i as f64 * 8.0, 4.0, PINK))).collect();
        let make = |name: &str, dimv: f64| {
            let inf = info(name).unwrap();
            let o = Opts { len: 10.0, wind: inf.wind.unwrap_or(180.0), dim: dimv, ..Opts::default() };
            let mut dimmed = base.clone();
            dim(&mut dimmed, dimv);
            let c = Ctx { name, seeds: &seeds, pl, o: o.clone(), region: Region::rect(&pl, inf.rect), colors: default_colors(name), base: &dimmed, at: None };
            (build(&c), dimmed, o)
        };
        let frames = [0, 37, 150, 299];
        // 半透明の種類（と dim）: 差は最大 4・平均 1 未満
        for (name, dimv) in [("snow", 0.0), ("petals", 0.0), ("confetti", 0.0), ("tornado", 0.0), ("snow", 0.4)] {
            let (fx, dimmed, _) = make(name, dimv);
            let mut drawn = false;
            for f in frames {
                let want = frame(&dimmed, fx.as_ref(), f);
                let a = frame_alpha(fx.as_ref(), base.len(), dimv, f);
                drawn |= a.chunks(4).any(|p| p[3] > 0);
                let d: Vec<i32> = want.iter().zip(&over(&a, &base)).map(|(x, y)| (*x as i32 - *y as i32).abs()).collect();
                let (worst, mean) = (*d.iter().max().unwrap(), d.iter().sum::<i32>() as f64 / d.len() as f64);
                assert!(worst <= 4 && mean < 1.0, "{name} dim {dimv} frame {f}: {worst} {mean}");
            }
            assert!(drawn, "{name} draws nothing");
        }
        // 光る種類に dim 0.5: 光が弱い所（黒の地の結果が 127 以下）は差 1 以内
        for name in ["fireflies", "aurora"] {
            let (fx, dimmed, _) = make(name, 0.5);
            for f in frames {
                let want = frame(&dimmed, fx.as_ref(), f);
                let black = frame(&vec![0u8; base.len()], fx.as_ref(), f);
                let got = over(&frame_alpha(fx.as_ref(), base.len(), 0.5, f), &base);
                for i in (0..want.len()).filter(|&i| black[i / 3 * 3..i / 3 * 3 + 3].iter().all(|&v| v <= 127)) {
                    assert!((want[i] as i32 - got[i] as i32).abs() <= 1, "{name} frame {f} at {i}: {} {}", want[i], got[i]);
                }
            }
        }
        // どの種類も: 何かを描く・ループ（コマ 0 と周期のコマが同じ）
        for name in ["bubbles", "moon", "lightning", "fireflies", "snow"] {
            let (fx, _, o) = make(name, 0.0);
            let (n, _) = o.frames();
            assert!((0..n).step_by(5).any(|f| frame_alpha(fx.as_ref(), base.len(), 0.0, f).chunks(4).any(|p| p[3] > 0)), "{name} draws nothing");
            assert_eq!(frame_alpha(fx.as_ref(), base.len(), 0.0, 0), frame_alpha(fx.as_ref(), base.len(), 0.0, n), "{name} does not loop");
        }
        // 式の単体: 黒の地で 0・白の地で 255 なら透明。灰を 50% で重ねたもの
        assert_eq!(matte(&[0, 0, 0], &[255, 255, 255]), vec![0, 0, 0, 0]);
        assert_eq!(matte(&[64, 64, 64], &[191, 191, 191]), vec![128, 128, 128, 128]);
        assert_eq!(matte(&[200, 100, 50], &[200, 100, 50]), vec![200, 100, 50, 255]);
    }

    #[test]
    fn slides_and_loops() {
        // 花びらの組が流れる（GDR-ANIM-026）: 速さを丸めればループがつながる・絵が動く
        let pl = place(216, 384);
        let base: Vec<u8> = (0..216 * 384 * 3).map(|i| ((i / 3 % 216) * 5 + (i / 3 / 216) * 3 + i % 3 * 40) as u8).collect();
        let seeds: Vec<Seed> = (0..40).map(|i| seed_of(&sh(10.0 + i as f64 * 5.0, 30.0 + i as f64 * 8.0, 4.0, PINK))).collect();
        for (dir, len) in [(180.0, 10.0), (45.0, 15.0), (270.0, 23.4)] {
            let o = Opts { len, ..Opts::default() };
            let (n, period) = o.frames();
            let vel = loop_slide(dir, 30.0, 216, 384, period);
            assert!(((vel.0 * period / 432.0).fract().abs() < 1e-9) && ((vel.1 * period / 768.0).fract().abs() < 1e-9) && vel != (0.0, 0.0));
            let c = Ctx { name: "petals", seeds: &seeds, pl, o, region: Region::rect(&pl, ALL), colors: vec![], base: &base, at: None };
            let fx = build_slide(&c, vel);
            assert!(frame(&base, fx.as_ref(), 0) == frame(&base, fx.as_ref(), n), "dir {dir} len {len}");
            assert!(frame(&base, fx.as_ref(), 0) != frame(&base, fx.as_ref(), n / 3));
        }
        assert_eq!(loop_slide(180.0, 0.001, 100, 50, 10.0), (20.0, 0.0));
    }

    #[test]
    fn dims() {
        let mut b = vec![200u8, 100, 0];
        dim(&mut b, 0.25);
        assert_eq!(b, vec![150, 75, 0]);
    }
}
