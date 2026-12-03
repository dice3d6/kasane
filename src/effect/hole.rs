//! 崩す族の黒い穴（GDR-ANIM-041）: 一度きり。描いた図形を全部使い、評価の大きさで描く。
//! blackhole-away: 写真 → 描いた絵 → ゆっくり回る黒い穴が開く → 穴に近い図形から渦を巻いて吸い込まれ、縮みながらフェードして消える → 穴が閉じ、キャンバス。
//! blackhole-build はその時間の逆（穴から図形が出てきて絵が組み上がる）。値は表から読む `--effect-hole-*`。

use super::draw;
use super::sweep::{moved, order_w};
use super::{seed_of, Fx, Opts, Rng};
use crate::fit::{Shape, Target};
use crate::movie::Screen;
use crate::opts::{Set, Spec, Ty};
use std::f64::consts::TAU;

/// オプションの頭の名前
pub const PREFIX: &str = "--effect-hole-";

/// オプションの表（GDR-ANIM-041 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "radius", ty: Ty::Num(0.01, 0.5, 0.06), help: "穴の半径（絵の短い辺に対する割合）" },
    Spec { name: "spin", ty: Ty::Num(-2.0, 2.0, 0.08), help: "穴が回る速さ（回転毎秒。正で反時計回り・負で時計回り）" },
    Spec { name: "fade", ty: Ty::Num(0.5, 10.0, 2.5), help: "1 つの図形が吸い込まれ始めてから消えるまで（秒）" },
    Spec { name: "swirl", ty: Ty::Num(0.0, 6.0, 1.5), help: "吸い込まれる間に穴のまわりを回る数（周）" },
    Spec { name: "open", ty: Ty::Num(0.1, 5.0, 1.0), help: "穴が開く長さ（秒）" },
    Spec { name: "accel", ty: Ty::Num(0.3, 3.0, 1.6), help: "吸い込まれ始めの割り当ての曲がり（1 で等間隔・大きいほど後に詰まる）" },
    Spec { name: "order", ty: Ty::Choice(&["near", "far", "random"], "near"), help: "吸い込まれる順（near 穴に近く小さい図形から・far 遠い図形から・random ばらばら）" },
    Spec { name: "order-size", ty: Ty::Num(0.0, 1.0, 0.3), help: "順の重みの小ささの割合（残りが穴からの近さ）" },
    Spec { name: "close", ty: Ty::Num(0.1, 5.0, 1.0), help: "穴が閉じる長さ（秒）" },
    Spec { name: "hold", ty: Ty::Num(0.0, 5.0, 0.5), help: "最後にキャンバスだけで止める長さ（秒）" },
    Spec { name: "shrink-time", ty: Ty::Num(0.1, 3.0, 0.6), help: "吸い込まれ始めに縮める長さ（秒）" },
    Spec { name: "shrink-fit", ty: Ty::Num(0.1, 2.0, 0.6), help: "縮める先（穴の半径に対する割合）" },
    Spec { name: "rim-at", ty: Ty::Num(0.3, 0.95, 0.75), help: "図形が穴の縁に着く時（吸い込まれる長さに対する割合。残りで中心へ）" },
    Spec { name: "keep", ty: Ty::Num(0.0, 1.0, 0.85), help: "縁に着いた時の不透明さ（元に対する割合。その後 0 へ）" },
    Spec { name: "arms", ty: Ty::Num(0.0, 8.0, 3.0), help: "穴の中の渦の腕の本数（整数。0 で腕なし）" },
    Spec { name: "arm-light", ty: Ty::Num(0.0, 1.0, 0.25), help: "腕の明るさ" },
    Spec { name: "ring", ty: Ty::Num(0.0, 2.0, 0.7), help: "縁の光の輪の明るさ（0 で輪なし）" },
    Spec { name: "ring-width", ty: Ty::Num(0.02, 1.0, 0.12), help: "輪の太さ（穴の半径に対する割合）" },
    Spec { name: "glow", ty: Ty::Num(0.0, 3.0, 0.8), help: "輪のまわりのにじみの広さ（穴の半径に対する割合。0 でなし）" },
    Spec { name: "ring-color", ty: Ty::Color("8f7bff"), help: "縁の光の輪と腕の色" },
    Spec { name: "color", ty: Ty::Color("000000"), help: "穴の色" },
    Spec { name: "move", ty: Ty::Num(0.5, 10.0, 2.5), help: "穴が動く長さ（秒。blackhole-move のときだけ。GDR-ANIM-043）" },
    Spec { name: "move-spin", ty: Ty::Choice(&["reverse", "same"], "reverse"), help: "blackhole-move で組み上げる間の回る向き（reverse 逆・same 同じ）" },
    Spec { name: "flow", ty: Ty::Choice(&["overlap", "sequential"], "overlap"), help: "blackhole-move の流れ（overlap 穴が動きながら吸い込み、吸い込みと組み上げが重なる・sequential 吸い込む → 動く → 組み上げる。GDR-ANIM-044）" },
    Spec { name: "lag", ty: Ty::NumOr(1.0, 60.0, "(T − 2 × (2 + open)) ÷ 3（2 枚の絵では × 0.6）と 2 × fade の大きい方"), help: "overlap で、図形が吸い込まれ始めてから元の場所に戻り終わるまで（秒。短いほど重なりが長い）" },
    Spec { name: "path", ty: Ty::Choice(&["snake", "straight"], "snake"), help: "blackhole-move の穴の動く道筋（snake 蛇のようにうねる・straight まっすぐ）" },
    Spec { name: "snake-amp", ty: Ty::Num(0.0, 0.5, 0.12), help: "うねりの幅（絵の短い辺に対する割合）" },
    Spec { name: "snake-waves", ty: Ty::Num(0.5, 6.0, 1.5), help: "うねりの波の数" },
    Spec { name: "streak", ty: Ty::Num(0.0, 1.0, 0.6), help: "blackhole-move で穴が通った道に残す筋の濃さ（0 でなし）" },
    Spec { name: "streak-width", ty: Ty::Num(0.1, 4.0, 1.4), help: "筋の太さ（穴の半径に対する倍率）" },
    Spec { name: "streak-life", ty: Ty::Num(0.0, 30.0, 5.0), help: "筋が細く薄くなって消えるまで（秒。0 で消えない）" },
    Spec { name: "streak-color", ty: Ty::Color("000000"), help: "筋の色" },
    Spec { name: "to", ty: Ty::Text(""), help: "blackhole-move で組み上がる絵（2 枚目。入力と同じ大きさ・設定で描く。空なら入力の絵。GDR-ANIM-045）" },
    Spec { name: "to-shape", ty: Ty::Text(""), help: "2 枚目の図形の種類（--shape と同じ書き方。digit は使えない。空なら入力と同じ）" },
    Spec { name: "to-n", ty: Ty::NumOr(1.0, 1.0e6, "入力と同じ"), help: "2 枚目の図形の数" },
    Spec { name: "suck", ty: Ty::NumOr(0.2, 1.0, "overlap 0.6・sequential 1"), help: "2 枚の絵のとき、1 枚目の吸い込まれ始めの窓を縮める割合（小さいほど早く吸い込みきる。GDR-ANIM-046）" },
    Spec { name: "trail", ty: Ty::Choice(&["none", "spiral", "golden"], "none"), help: "穴のまわりの軌跡（spiral 黄金螺旋の線・golden 黄金長方形の正方形の区切り付き。GDR-ANIM-042）" },
    Spec { name: "trail-size", ty: Ty::NumOr(2.0, 400.0, "画面全体"), help: "外の長方形の横（穴の半径に対する倍率）。付けなければ、図が回ってもいつも画面全体を覆う大きさにし、螺旋が穴に届くまで正方形を増やす" },
    Spec { name: "trail-squares", ty: Ty::Num(2.0, 40.0, 10.0), help: "正方形の数（整数。画面全体のときは穴に届く数より少なければ増やす）" },
    Spec { name: "trail-in", ty: Ty::Num(0.0, 10.0, 1.5), help: "軌跡が描かれる長さ（秒。0 で穴が開くと同時に全部）" },
    Spec { name: "trail-rotate", ty: Ty::Choice(&["on", "off"], "on"), help: "軌跡が穴と一緒に回るか" },
    Spec { name: "trail-flip", ty: Ty::Choice(&["on", "off"], "off"), help: "巻く向きを逆にする（off は穴の回る向きと逆に巻く・on は同じ向き）" },
    Spec { name: "trail-angle", ty: Ty::Num(-360.0, 360.0, 0.0), help: "軌跡の図の向き（度。反時計回り）" },
    Spec { name: "trail-color", ty: Ty::Color("e8e0ff"), help: "軌跡の線の色" },
    Spec { name: "trail-width", ty: Ty::Num(0.005, 0.3, 0.09), help: "軌跡の線の太さ（穴の半径に対する割合。1 画素より細くしない）" },
    Spec { name: "trail-alpha", ty: Ty::Num(0.0, 1.0, 0.9), help: "螺旋の線の不透明さ" },
    Spec { name: "trail-grid", ty: Ty::Num(0.0, 1.0, 0.6), help: "枠と区切りの線の不透明さ（螺旋に対する割合。golden のときだけ）" },
    Spec { name: "trail-shadow", ty: Ty::Num(0.0, 1.0, 0.7), help: "溝の影の濃さ（右下に 1 画素。0 でなし）" },
];

/// 軌跡の値の名前（trail が none のまま付けたら誤り）
const TRAIL_KEYS: [&str; 12] = ["trail-size", "trail-squares", "trail-in", "trail-rotate", "trail-flip", "trail-angle", "trail-color", "trail-width", "trail-alpha", "trail-grid", "trail-shadow", "trail"];

/// 既定の値の表
pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 写真・移る の区切り（秒。竜巻と共通）
const PHOTO: f64 = 1.0;
const MORPH: f64 = 2.0;

/// 表から読んだ値
#[derive(Clone, Debug)]
pub struct Params {
    pub radius: f64,
    pub spin: f64,
    pub fade: f64,
    pub swirl: f64,
    pub open: f64,
    pub accel: f64,
    pub order: String,
    pub order_size: f64,
    pub close: f64,
    pub hold: f64,
    pub shrink_time: f64,
    pub shrink_fit: f64,
    pub rim_at: f64,
    pub keep: f64,
    pub arms: f64,
    pub arm_light: f64,
    pub ring: f64,
    pub ring_width: f64,
    pub glow: f64,
    pub ring_color: [f64; 3],
    pub color: [f64; 3],
    pub trail: Trail,
    /// 穴が動く長さ（秒）と、組み上げる間に逆に回るか（GDR-ANIM-043）
    pub mv: f64,
    pub mv_reverse: bool,
    /// 流れの型・遅れ（付けなければ NaN）・道筋・黒い筋（GDR-ANIM-044）
    pub overlap: bool,
    pub lag: f64,
    /// 2 枚の絵の 1 枚目の窓の割合（付けなければ NaN。GDR-ANIM-046）
    pub suck: f64,
    /// 組み上がる 2 枚目があるか（`to` が空でない。lag の既定が変わる）
    pub two: bool,
    pub snake: bool,
    pub snake_amp: f64,
    pub snake_waves: f64,
    pub streak: f64,
    pub streak_width: f64,
    pub streak_life: f64,
    pub streak_color: [f64; 3],
}

/// 軌跡の値（GDR-ANIM-042）
#[derive(Clone, Debug)]
pub struct Trail {
    /// none・spiral・golden
    pub kind: String,
    pub size: f64,
    pub squares: f64,
    pub t_in: f64,
    pub rotate: bool,
    pub flip: bool,
    pub angle: f64,
    pub color: [f64; 3],
    pub width: f64,
    pub alpha: f64,
    pub grid: f64,
    pub shadow: f64,
}

impl Params {
    pub fn from(s: &Set) -> Params {
        Params {
            radius: s.num("radius"),
            spin: s.num("spin"),
            fade: s.num("fade"),
            swirl: s.num("swirl"),
            open: s.num("open"),
            accel: s.num("accel"),
            order: s.str("order").to_string(),
            order_size: s.num("order-size"),
            close: s.num("close"),
            hold: s.num("hold"),
            shrink_time: s.num("shrink-time"),
            shrink_fit: s.num("shrink-fit"),
            rim_at: s.num("rim-at"),
            keep: s.num("keep"),
            arms: s.num("arms"),
            arm_light: s.num("arm-light"),
            ring: s.num("ring"),
            ring_width: s.num("ring-width"),
            glow: s.num("glow"),
            ring_color: s.color("ring-color"),
            color: s.color("color"),
            mv: s.num("move"),
            mv_reverse: s.str("move-spin") == "reverse",
            overlap: s.str("flow") == "overlap",
            lag: s.num("lag"),
            suck: s.num("suck"),
            two: !s.str("to").trim().is_empty(),
            snake: s.str("path") == "snake",
            snake_amp: s.num("snake-amp"),
            snake_waves: s.num("snake-waves"),
            streak: s.num("streak"),
            streak_width: s.num("streak-width"),
            streak_life: s.num("streak-life"),
            streak_color: s.color("streak-color"),
            trail: Trail {
                kind: s.str("trail").to_string(),
                size: s.num("trail-size"),
                squares: s.num("trail-squares"),
                t_in: s.num("trail-in"),
                rotate: s.str("trail-rotate") == "on",
                flip: s.str("trail-flip") == "on",
                angle: s.num("trail-angle"),
                color: s.color("trail-color"),
                width: s.num("trail-width"),
                alpha: s.num("trail-alpha"),
                grid: s.num("trail-grid"),
                shadow: s.num("trail-shadow"),
            },
        }
    }

    /// 軌跡の値を、trail が none のまま付けたか（付けた名前）
    pub fn trail_without(s: &Set) -> Option<String> {
        if s.str("trail") != "none" {
            return None;
        }
        TRAIL_KEYS[..11].iter().find(|k| s.is_given(k)).map(|k| format!("{PREFIX}{k}"))
    }

    /// 吸い込まれ始めの幅（秒）。0.5 より短ければ誤り
    pub fn span(&self, total: f64) -> f64 {
        total - MORPH - self.open - self.fade - self.close - self.hold
    }

    /// blackhole-move の前半の長さ Ta と、吸い込まれ始めの幅
    pub fn move_half(&self, total: f64) -> (f64, f64) {
        let ta = (total - self.mv) / 2.0;
        (ta, ta - MORPH - self.open - self.fade)
    }

    /// overlap の S0・E1・遅れ（GDR-ANIM-044）
    pub fn overlap_times(&self, total: f64) -> (f64, f64, f64) {
        let s0 = MORPH + self.open;
        let e1 = total - s0;
        // 既定: 1 枚の絵は窓の 3 分の 1、2 枚の絵は 0.6（2 枚目を遅く出す。ユーザーの「lag11がいいかも」。T 24 で 10.8 秒）
        let k = if self.two { 0.6 } else { 1.0 / 3.0 };
        let lag = if self.lag.is_nan() { ((e1 - s0) * k).max(2.0 * self.fade) } else { self.lag };
        (s0, e1, lag)
    }

    /// blackhole-move の長さの検査（描く前に。GDR-ANIM-043・044）
    pub fn check_move(&self, len: f64) -> Result<(), String> {
        self.check_common()?;
        if self.overlap {
            let (s0, e1, lag) = self.overlap_times(len);
            if lag < 2.0 * self.fade {
                return Err(format!("--effect-hole-lag {lag} 秒が短すぎます（同じ図形が吸い込まれる前に出てこないよう、2 × fade = {} 秒以上に）", 2.0 * self.fade));
            }
            if self.trail.kind != "none" && self.trail.t_in > len / 2.0 - MORPH {
                return Err(format!("--effect-hole-trail-in {} 秒が長すぎます（長さ {len} 秒 ÷ 2 − 2 以下に）", self.trail.t_in));
            }
            if e1 - lag - s0 < 0.5 {
                let need = if !self.lag.is_nan() {
                    2.0 * s0 + lag + 0.5
                } else if self.two {
                    // (L − 0.6 L) ≥ 0.5 と 0.6 L ≥ 2 × fade（L = T − 2 × S0）
                    2.0 * s0 + (0.5 / 0.4f64).max(2.0 * self.fade / 0.6)
                } else {
                    2.0 * s0 + 2.0 * self.fade + 0.5
                };
                return Err(format!(
                    "黒い穴の吸い込む時間が足りません（長さ {len} − 2 × (2 + open {}) − lag {lag:.1} が 0.5 秒より短い）。--effect-len を {:.1} 秒以上にするか、--effect-hole-lag・open を短く",
                    self.open, need.ceil()
                ));
            }
            return Ok(());
        }
        let (ta, span) = self.move_half(len);
        if self.trail.kind != "none" && self.trail.t_in > ta - MORPH {
            return Err(format!("--effect-hole-trail-in {} 秒が長すぎます（前半 {ta:.1} 秒 − 2 以下に）", self.trail.t_in));
        }
        if span < 0.5 {
            let need = 2.0 * (MORPH + self.open + self.fade + 0.5) + self.mv;
            return Err(format!(
                "黒い穴の吸い込む時間が足りません（前半 (長さ {len} − move {}) ÷ 2 − 2 − open {} − fade {} が 0.5 秒より短い）。--effect-len を {:.1} 秒以上にするか、--effect-hole-fade・open・move を短く",
                self.mv, self.open, self.fade, need.ceil()
            ));
        }
        Ok(())
    }

    /// 2 枚の絵の 1 枚目の窓の割合（付けなければ overlap 0.6・sequential 1）
    pub fn suck_of(&self) -> f64 {
        if self.suck.is_nan() {
            if self.overlap {
                0.6
            } else {
                1.0
            }
        } else {
            self.suck
        }
    }

    /// 2 枚の絵の長さの検査: 縮めた 1 枚目の窓が 0.5 秒以上（GDR-ANIM-046）
    pub fn check_suck(&self, len: f64) -> Result<(), String> {
        let span = if self.overlap {
            let (s0, e1, lag) = self.overlap_times(len);
            e1 - lag - s0
        } else {
            self.move_half(len).1
        };
        let k = self.suck_of();
        if span * k < 0.5 {
            return Err(format!("1 枚目の吸い込む時間が足りません（窓 {span:.1} 秒 × suck {k} が 0.5 秒より短い）。--effect-len を延ばすか、--effect-hole-suck を {:.2} 以上に", (0.5 / span.max(1e-9)).min(1.0)));
        }
        Ok(())
    }

    fn check_common(&self) -> Result<(), String> {
        if self.arms.fract() != 0.0 {
            return Err(format!("--effect-hole-arms は 0〜8 の整数です: {}", self.arms));
        }
        if self.trail.squares.fract() != 0.0 {
            return Err(format!("--effect-hole-trail-squares は 2〜40 の整数です: {}", self.trail.squares));
        }
        Ok(())
    }

    /// 長さの検査（描く前に）
    pub fn check(&self, len: f64) -> Result<(), String> {
        self.check_common()?;
        if self.trail.kind != "none" && self.trail.t_in > len - MORPH - self.close - self.hold {
            return Err(format!("--effect-hole-trail-in {} 秒が長すぎます（長さ {len} 秒 − 2 − close {} − hold {} 以下に）", self.trail.t_in, self.close, self.hold));
        }
        if self.span(len) < 0.5 {
            let need = len - self.span(len) + 0.5;
            return Err(format!(
                "黒い穴の吸い込む時間が足りません（長さ {len} 秒 − 2 − open {} − fade {} − close {} − hold {} が 0.5 秒より短い）。--effect-len を {:.1} 秒以上にするか、--effect-hole-fade・open・close・hold を短く",
                self.open, self.fade, self.close, self.hold, need.ceil()
            ));
        }
        Ok(())
    }
}

/// 種類ごとの長さの既定（秒）。blackhole-move だけ 24
pub fn default_len(name: &str) -> f64 {
    if name == "blackhole-move" {
        24.0
    } else {
        15.0
    }
}

/// 穴が動く形（GDR-ANIM-043）
struct Move {
    /// 組み上げる穴の中心（評価の座標）・前半の長さ（sequential）
    g2: (f64, f64),
    ta: f64,
    /// overlap（GDR-ANIM-044）の S0・E1・遅れ
    overlap: bool,
    s0: f64,
    e1: f64,
    lag: f64,
    /// うねりの幅（画素）
    amp: f64,
}

/// ある時刻の様子: 前半か後半か（後半は 1）・その半分の中の時刻（動く間は None）・穴の中心・回った角度（ラジアン）
struct St {
    /// 動画の時刻
    t: f64,
    half: usize,
    lt: Option<f64>,
    c: (f64, f64),
    rot: f64,
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub struct BlackHole<'a> {
    t: Target,
    shapes: &'a [Shape],
    photo: &'a [f64],
    canvas: Vec<f64>,
    full: Vec<f64>,
    alpha: f64,
    scr: Screen,
    p: Params,
    /// 穴の中心（評価の座標）と開いた時の半径（画素）
    g: (f64, f64),
    r0: f64,
    /// 半分ごと（動く形では前半・後半）の、図形ごとの吸い込まれ始めの時刻と渦の向き
    start: Vec<Vec<f64>>,
    dirs: Vec<f64>,
    mv: Option<Move>,
    spin: Vec<f64>,
    total: f64,
    reverse: bool,
    /// 軌跡の形（目を原点にした単位の座標。外の長方形の横が φ）
    shape: Option<Golden>,
    /// 軌跡の単位 → 画面の倍率と、線が伸び始める弧の長さ（画面の外の部分を飛ばす）
    trail_sc: f64,
    trail_from: f64,
    /// 組み上がる 2 枚目（GDR-ANIM-045）
    b: Option<Second<'a>>,
}

/// 組み上がる 2 枚目の絵（GDR-ANIM-045）
struct Second<'a> {
    shapes: &'a [Shape],
    photo: &'a [f64],
    full: Vec<f64>,
    canvas: Vec<f64>,
    spin: Vec<f64>,
    /// overlap: 戻り終わる時刻 e_j ／ sequential: 2 つ目の場所の away の吸い込まれ始め
    times: Vec<f64>,
}

/// 黄金螺旋と黄金長方形の区切り（GDR-ANIM-042）
#[derive(Clone, Debug)]
pub struct Golden {
    /// 螺旋の折れ線（外の端から内へ）と、各点までの弧の長さ
    pub spiral: Vec<(f64, f64)>,
    pub len: Vec<f64>,
    /// 外の長方形の枠と区切りの線
    pub grid: Vec<((f64, f64), (f64, f64))>,
}

/// 黄金の比
pub const PHI: f64 = 1.618_033_988_749_895;

impl Golden {
    /// 横 φ・縦 1 の長方形から、正方形を 左 → 上 → 右 → 下 の順に n 枚切り取り、各正方形に 4 分の 1 円の弧を描く。
    /// 40 回切って残る長方形の中心（目）を原点にする。mirror で上下を返す（左 → 下 → 右 → 上）
    pub fn new(n: usize, mirror: bool) -> Golden {
        let (mut x, mut y, mut w, mut h) = (0.0f64, 0.0f64, PHI, 1.0f64);
        let mut spiral: Vec<(f64, f64)> = Vec::new();
        let mut grid = vec![((0.0, 0.0), (PHI, 0.0)), ((PHI, 0.0), (PHI, 1.0)), ((PHI, 1.0), (0.0, 1.0)), ((0.0, 1.0), (0.0, 0.0))];
        let mut eye = (0.0, 0.0);
        for k in 0..40 {
            let (c, a, b, line, next) = match k % 4 {
                0 => {
                    let s = h;
                    ((x + s, y + s), (x, y + s), (x + s, y), ((x + s, y), (x + s, y + h)), (x + s, y, w - s, h))
                }
                1 => {
                    let s = w;
                    ((x, y + s), (x, y), (x + s, y + s), ((x, y + s), (x + w, y + s)), (x, y + s, w, h - s))
                }
                2 => {
                    let s = h;
                    ((x + w - s, y), (x + w, y), (x + w - s, y + s), ((x + w - s, y), (x + w - s, y + h)), (x, y, w - s, h))
                }
                _ => {
                    let s = w;
                    ((x + s, y + h - s), (x + s, y + h), (x, y + h - s), ((x, y + h - s), (x + w, y + h - s)), (x, y, w, h - s))
                }
            };
            if k < n {
                let r = (a.0 - c.0).hypot(a.1 - c.1);
                let a0 = (a.1 - c.1).atan2(a.0 - c.0);
                let mut d = (b.1 - c.1).atan2(b.0 - c.0) - a0;
                while d > std::f64::consts::PI {
                    d -= TAU;
                }
                while d < -std::f64::consts::PI {
                    d += TAU;
                }
                for j in (if spiral.is_empty() { 0 } else { 1 })..=24 {
                    let th = a0 + d * j as f64 / 24.0;
                    spiral.push((c.0 + r * th.cos(), c.1 + r * th.sin()));
                }
                if k + 1 < n {
                    grid.push(line);
                }
            }
            (x, y, w, h) = next;
            eye = (x + w / 2.0, y + h / 2.0);
        }
        let m = if mirror { -1.0 } else { 1.0 };
        let mv = |p: (f64, f64)| (p.0 - eye.0, m * (p.1 - eye.1));
        let spiral: Vec<(f64, f64)> = spiral.into_iter().map(mv).collect();
        let grid = grid.into_iter().map(|(a, b)| (mv(a), mv(b))).collect();
        let mut len = vec![0.0];
        for i in 1..spiral.len() {
            let (a, b) = (spiral[i - 1], spiral[i]);
            len.push(len[i - 1] + (b.0 - a.0).hypot(b.1 - a.1));
        }
        Golden { spiral, len, grid }
    }
}

/// 線分 a–b からの距離
fn seg_dist(px: f64, py: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((px - a.0) * dx + (py - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (px - a.0 - t * dx).hypot(py - a.1 - t * dy)
}

impl<'a> BlackHole<'a> {
    /// t0 は評価の大きさの描く道具・g は穴の中心（評価の座標）
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new(name: &str, t0: &Target, shapes: &'a [Shape], photo: &'a [f64], base: [f64; 3], scr: Screen, g: (f64, f64), o: &Opts, p: Params) -> BlackHole<'a> {
        Self::with_move(name, t0, shapes, photo, base, scr, g, None, o, p)
    }

    /// g2 は blackhole-move の組み上げる穴の中心（評価の座標）
    #[allow(clippy::too_many_arguments)]
    pub fn with_move(name: &str, t0: &Target, shapes: &'a [Shape], photo: &'a [f64], base: [f64; 3], scr: Screen, g: (f64, f64), g2: Option<(f64, f64)>, o: &Opts, p: Params) -> BlackHole<'a> {
        let canvas: Vec<f64> = (0..t0.w * t0.h * 3).map(|i| base[i % 3]).collect();
        // 吸い込まれる図形は範囲・透明な所で切り抜かない
        let t = Target { w: t0.w, h: t0.h, px: Vec::new(), mask: vec![true; t0.w * t0.h], params: t0.params.clone(), palette: Vec::new(), digit: t0.digit.clone() };
        let mut full = canvas.clone();
        for s in shapes {
            t.apply_alpha(&mut full, s, t.params.alpha);
        }
        let total = o.frames().1;
        let n = shapes.len();
        let order = |g: (f64, f64)| -> Vec<f64> {
            match p.order.as_str() {
            "far" => order_w(shapes, g, p.order_size).iter().map(|q| 1.0 - q).collect(),
            "random" => {
                let mut idx: Vec<(f64, usize)> = (0..n).map(|i| (Rng(o.seed, i as u64, 173).f(), i)).collect();
                idx.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut q = vec![0.0; n];
                for (r, &(_, i)) in idx.iter().enumerate() {
                    q[i] = r as f64 / (n.max(2) - 1) as f64;
                }
                q
            }
            _ => order_w(shapes, g, p.order_size),
            }
        };
        let s0 = MORPH + p.open;
        let mv = (name == "blackhole-move").then(|| {
            let (s0, e1, lag) = p.overlap_times(total);
            let amp = if p.snake { p.snake_amp * t0.w.min(t0.h) as f64 } else { 0.0 };
            Move { g2: g2.unwrap_or((t0.w as f64 - g.0, g.1)), ta: p.move_half(total).0, overlap: p.overlap, s0, e1, lag, amp }
        });
        let span = match &mv {
            Some(m) if m.overlap => m.e1 - m.lag - m.s0,
            Some(_) => p.move_half(total).1,
            None => p.span(total),
        }
        .max(0.0);
        // 始めは少なく後で多く（accel > 1 で後に詰まる）。動く形の後半は 2 つ目の場所で計算し直す
        let sched = |q: Vec<f64>| -> Vec<f64> { q.iter().map(|q| s0 + span * q.powf(1.0 / p.accel)).collect() };
        // 渦の向き（画面の角度の増える向き。y が下向きなので、正の spin = 反時計回り = 角度が減る）
        let d0 = if p.spin < 0.0 { 1.0 } else { -1.0 };
        let (start, dirs) = match &mv {
            None => (vec![sched(order(g))], vec![d0]),
            // 後半: reverse は時間の逆でそのまま逆に回って見える。same は spin を負にした away の逆（渦も穴の向きに）
            // overlap: 吸い込みの時刻の列は 1 つ（戻り終わるのは lag 秒後）。渦は吸い込む向き・出てくる向き
            Some(m) if m.overlap => (vec![sched(order(g))], vec![d0, if p.mv_reverse { d0 } else { -d0 }]),
            Some(m) => (vec![sched(order(g)), sched(order(m.g2))], vec![d0, if p.mv_reverse { d0 } else { -d0 }]),
        };
        let spin = (0..n).map(|i| Rng(o.seed, i as u64, 137).r(-2.0, 2.0)).collect();
        let r0 = p.radius * t0.w.min(t0.h) as f64;
        // 既定は穴の回る向きと逆に巻く（spin ≥ 0 の反時計回りなら、外から内へ時計回り = 返さない）
        let (shape, trail_sc, trail_from) = if p.trail.kind == "none" {
            (None, 0.0, 0.0)
        } else {
            let mirror = (p.spin < 0.0) != p.trail.flip;
            // 穴の中心から画面のいちばん遠い角まで
            // 2 つの場所があれば大きい方
            let far_of = |g: (f64, f64)| {
                let (cx, cy) = (g.0 + scr.ox as f64, g.1 + scr.oy as f64);
                [(0.0, 0.0), (scr.fw as f64, 0.0), (0.0, scr.fh as f64), (scr.fw as f64, scr.fh as f64)].iter().map(|&(x, y)| (x - cx).hypot(y - cy)).fold(0.0, f64::max)
            };
            let far = far_of(g).max(mv.as_ref().map_or(0.0, |m| far_of(m.g2)));
            let (sc, n) = if p.trail.size.is_nan() {
                // 画面全体: 目から外の長方形の辺までのいちばん近い距離が、いちばん遠い角に届く（どう回っても覆う）
                let one = Golden::new(1, mirror);
                let m = one.grid[..4].iter().map(|&(a, b)| seg_dist(0.0, 0.0, a, b)).fold(f64::MAX, f64::min);
                let sc = 1.02 * far / m;
                // k 枚目の正方形の辺は φ^−k（単位）。穴の半径の半分まで届く数
                let need = ((sc / (0.5 * r0)).ln() / PHI.ln()).ceil() as usize + 1;
                (sc, (p.trail.squares as usize).max(need).min(40))
            } else {
                (r0 * p.trail.size / PHI, p.trail.squares as usize)
            };
            let gd = Golden::new(n, mirror);
            // 画面に届かない外の部分は、伸びる時間に数えない
            let i0 = gd.spiral.iter().position(|q| q.0.hypot(q.1) * sc <= far).unwrap_or(0);
            let from = gd.len[i0.saturating_sub(1)];
            (Some(gd), sc, from)
        };
        BlackHole { alpha: t.params.alpha, t, shapes, photo, canvas, full, scr, p, g, r0, start, spin, total, reverse: name == "blackhole-build", shape, trail_sc, trail_from, dirs, mv, b: None }
    }

    /// 組み上がる絵を 2 枚目にする（blackhole-move のとき。GDR-ANIM-045）。2 枚目の順は 2 つ目の場所の away の時刻で、
    /// overlap はその時間の逆 e_j = T − s'_j（S0 + lag〜E1）に戻り終わる
    pub fn with_second(mut self, shapes: &'a [Shape], photo: &'a [f64], base: [f64; 3], seed: u64) -> BlackHole<'a> {
        let Some(m) = &self.mv else { return self };
        let p = &self.p;
        let canvas: Vec<f64> = (0..self.t.w * self.t.h * 3).map(|i| base[i % 3]).collect();
        let mut full = canvas.clone();
        for s in shapes {
            self.t.apply_alpha(&mut full, s, self.alpha);
        }
        let n = shapes.len();
        let q: Vec<f64> = match p.order.as_str() {
            "far" => order_w(shapes, m.g2, p.order_size).iter().map(|q| 1.0 - q).collect(),
            "random" => {
                let mut idx: Vec<(f64, usize)> = (0..n).map(|i| (Rng(seed, i as u64, 179).f(), i)).collect();
                idx.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut q = vec![0.0; n];
                for (r, &(_, i)) in idx.iter().enumerate() {
                    q[i] = r as f64 / (n.max(2) - 1) as f64;
                }
                q
            }
            _ => order_w(shapes, m.g2, p.order_size),
        };
        let s0 = MORPH + p.open;
        let span = if m.overlap { m.e1 - m.lag - m.s0 } else { p.move_half(self.total).1 }.max(0.0);
        let away: Vec<f64> = q.iter().map(|q| s0 + span * q.powf(1.0 / p.accel)).collect();
        let times = if m.overlap { away.iter().map(|s| self.total - s).collect() } else { away };
        let spin = (0..n).map(|i| Rng(seed, i as u64, 139).r(-2.0, 2.0)).collect();
        // 1 枚目の吸い込まれ始めの窓を suck の割合に縮める（GDR-ANIM-046）
        let k = p.suck_of();
        for st in self.start[0].iter_mut() {
            *st = s0 + (*st - s0) * k;
        }
        self.b = Some(Second { shapes, photo, full, canvas, spin, times });
        self
    }

    /// 地（2 枚目があれば、1 枚目の地から 2 枚目の地へなめらかに移る）
    fn canvas_at(&self, t: f64) -> Vec<f64> {
        let (Some(b), Some(m)) = (&self.b, &self.mv) else { return self.canvas.clone() };
        let w = if m.overlap { smooth((t - m.s0) / (m.e1 - m.s0)) } else { smooth((t - m.ta) / self.p.mv) };
        if w <= 0.0 {
            return self.canvas.clone();
        }
        if w >= 1.0 {
            return b.canvas.clone();
        }
        self.canvas.iter().zip(&b.canvas).map(|(a, c)| a + (c - a) * w).collect()
    }

    /// 動画の時刻 t の様子
    fn state(&self, t: f64) -> St {
        let s = self.p.spin * TAU;
        let Some(m) = &self.mv else {
            let tt = if self.reverse { self.total - t } else { t };
            return St { t, half: 0, lt: Some(tt), c: self.g, rot: s * tt };
        };
        if m.overlap {
            // overlap: S0〜E1 にずっと動き、回る速さは spin × cos(π u)（reverse）
            let l = m.e1 - m.s0;
            let u = ((t - m.s0) / l).clamp(0.0, 1.0);
            let pi = std::f64::consts::PI;
            let rot = if !self.p.mv_reverse {
                s * t
            } else if t < m.s0 {
                s * t
            } else if t < m.e1 {
                s * (m.s0 + l * (pi * u).sin() / pi)
            } else {
                s * (m.s0 - (t - m.e1))
            };
            return St { t, half: 2, lt: Some(t), c: self.path(smooth(u)), rot };
        }
        if t < m.ta {
            return St { t, half: 0, lt: Some(t), c: self.g, rot: s * t };
        }
        if t < m.ta + self.p.mv {
            let u = (t - m.ta) / self.p.mv;
            let c = self.path(smooth(u));
            // reverse: 回る速さを spin × cos(π u) にし、動く間の回転の合計を 0 に（後半が 2 つ目の away の時間の逆とそろう）
            let rot = if self.p.mv_reverse { s * (m.ta + self.p.mv * (std::f64::consts::PI * u).sin() / std::f64::consts::PI) } else { s * t };
            return St { t, half: 0, lt: None, c, rot };
        }
        let lt = self.total - t;
        St { t, half: 1, lt: Some(lt), c: m.g2, rot: if self.p.mv_reverse { s * lt } else { s * t } }
    }

    /// 穴の道筋（進み e は 0〜1）。うねりは 2 点を結ぶ線に直角な向きの波で、両端で 0（GDR-ANIM-044）
    fn path(&self, e: f64) -> (f64, f64) {
        let Some(m) = &self.mv else { return self.g };
        let (dx, dy) = (m.g2.0 - self.g.0, m.g2.1 - self.g.1);
        let l = dx.hypot(dy);
        let (nx, ny) = if l > 1e-9 { (-dy / l, dx / l) } else { (0.0, 1.0) };
        let w = m.amp * (TAU * self.p.snake_waves * e).sin() * (std::f64::consts::PI * e).sin();
        (self.g.0 + dx * e + nx * w, self.g.1 + dy * e + ny * w)
    }

    /// 道筋を動く時間（動画の時刻）と、時刻 τ の穴の中心
    fn path_span(&self) -> Option<(f64, f64)> {
        let m = self.mv.as_ref()?;
        Some(if m.overlap { (m.s0, m.e1) } else { (m.ta, m.ta + self.p.mv) })
    }

    /// 様子の穴の半径（動く形は途中で閉じない）
    fn radius_at(&self, st: &St) -> f64 {
        if st.half == 2 {
            // overlap: 頭の 2 + open 秒で開き、終わりの 2 + open 秒で閉じる（対称）
            let t = st.lt.unwrap_or(0.0);
            return self.r0 * smooth((t - MORPH) / self.p.open).min(smooth((self.total - t - MORPH) / self.p.open));
        }
        match (st.lt, &self.mv) {
            (None, _) => self.r0,
            (Some(lt), Some(_)) => self.r0 * smooth((lt - MORPH) / self.p.open),
            (Some(lt), None) => self.radius(lt),
        }
    }

    /// 流れの時刻 tt の穴の半径
    fn radius(&self, tt: f64) -> f64 {
        let opened = smooth((tt - MORPH) / self.p.open);
        let closing = smooth((self.total - self.p.hold - tt) / self.p.close);
        self.r0 * opened.min(closing)
    }

    /// 吸い込まれ始めてから a 秒の図形 i（評価の座標）と不透明さ。消えていれば None。g は穴の中心・dir は渦の向き
    fn flying(&self, i: usize, a: f64, g: (f64, f64), dir: f64) -> Option<(Shape, f64)> {
        self.fly(&self.shapes[i], self.spin[i], a, g, dir)
    }

    /// 図形 s（回る速さ sp）が吸い込まれ始めてから a 秒の形と不透明さ
    fn fly(&self, s: &Shape, sp: f64, a: f64, g: (f64, f64), dir: f64) -> Option<(Shape, f64)> {
        let p = &self.p;
        if !(0.0..p.fade).contains(&a) {
            return None;
        }
        let c = seed_of(s);
        let u = a / p.fade;
        let (dx0, dy0) = (c.x - g.0, c.y - g.1);
        let d0 = dx0.hypot(dy0);
        let th0 = dy0.atan2(dx0);
        // 近づき方: rim_at で縁に着き（だんだん速く）、残りで中心へ
        let rim = (self.r0 * 0.95).min(d0);
        let d = if u < p.rim_at {
            let v = u / p.rim_at;
            rim + (d0 - rim) * (1.0 - v * v)
        } else {
            rim * (1.0 - (u - p.rim_at) / (1.0 - p.rim_at))
        };
        // 渦: 中へ行くほど速く回る
        let th = th0 + dir * p.swirl * TAU * u.powf(1.5);
        let (x, y) = (g.0 + d * th.cos(), g.1 + d * th.sin());
        // 縮み: shrink_time で穴の半径 × shrink_fit まで（1 まで）、中心に着くまでにさらに 0.2 倍へ
        let fit = (p.shrink_fit * self.r0 / c.size.max(1e-6)).min(1.0);
        let k = (1.0 + (fit - 1.0) * smooth(a / p.shrink_time)) * (1.0 - 0.8 * u);
        // 不透明さ: 縁までは keep までゆっくり、縁を越えて 0 へ
        let al = if u < p.rim_at { 1.0 - (1.0 - p.keep) * u / p.rim_at } else { p.keep * (1.0 - (u - p.rim_at) / (1.0 - p.rim_at)) };
        Some((moved(s, x - c.x, y - c.y, k, th - th0 + sp * a), self.alpha * al))
    }

    /// 様子の絵（評価の大きさ）。動く間はキャンバスだけ
    fn picture_at(&self, st: &St) -> Vec<f64> {
        if st.half == 2 {
            return self.picture_overlap(st.lt.unwrap_or(0.0), st.c);
        }
        match st.lt {
            None => self.canvas_at(st.t),
            Some(lt) => self.picture(lt, st.half),
        }
    }

    /// overlap の時刻 t の絵（GDR-ANIM-044）: 図形は s_i で吸い込まれ始め、e_i = s_i + lag に元の場所へ戻り終わる。
    /// 飛ぶ先・出てくる元はその時の穴の中心 c
    fn picture_overlap(&self, t: f64, c: (f64, f64)) -> Vec<f64> {
        let Some(m) = &self.mv else { return self.canvas.clone() };
        let mix = |photo: &[f64], full: &[f64], k: f64| photo.iter().zip(full).map(|(p, f)| p + (f - p) * k).collect::<Vec<f64>>();
        // 終わりは 2 枚目があればその絵と写真
        let (ephoto, efull): (&[f64], &[f64]) = match &self.b {
            Some(b) => (b.photo, &b.full),
            None => (self.photo, &self.full),
        };
        if t < PHOTO {
            return self.photo.to_vec();
        }
        if t >= self.total - PHOTO {
            return ephoto.to_vec();
        }
        if t < MORPH {
            return mix(self.photo, &self.full, smooth(t - PHOTO));
        }
        if t >= self.total - MORPH {
            return mix(ephoto, efull, smooth(self.total - PHOTO - t));
        }
        let fade = self.p.fade;
        if let Some(b) = &self.b {
            // 2 枚: 地 → 1 枚目の全部（置いた順）→ 2 枚目の全部（置いた順）。1 枚目は戻らない
            let mut cur = self.canvas_at(t);
            for (i, s) in self.shapes.iter().enumerate() {
                let si = self.start[0][i];
                if t < si {
                    self.t.apply_alpha(&mut cur, s, self.alpha);
                } else if let Some((sh, al)) = self.fly(s, self.spin[i], t - si, c, self.dirs[0]) {
                    self.t.apply_alpha(&mut cur, &sh, al);
                }
            }
            for (j, s) in b.shapes.iter().enumerate() {
                let ej = b.times[j];
                if t >= ej {
                    self.t.apply_alpha(&mut cur, s, self.alpha);
                } else if let Some((sh, al)) = self.fly(s, b.spin[j], ej - t, c, self.dirs[1]) {
                    self.t.apply_alpha(&mut cur, &sh, al);
                }
            }
            return cur;
        }
        let mut cur = self.canvas.clone();
        for (i, s) in self.shapes.iter().enumerate() {
            let (si, ei) = (self.start[0][i], self.start[0][i] + m.lag);
            if t < si || t >= ei {
                self.t.apply_alpha(&mut cur, s, self.alpha);
            } else if t < si + fade {
                if let Some((sh, al)) = self.flying(i, t - si, c, self.dirs[0]) {
                    self.t.apply_alpha(&mut cur, &sh, al);
                }
            } else if t > ei - fade
                && let Some((sh, al)) = self.flying(i, ei - t, c, self.dirs[1])
            {
                self.t.apply_alpha(&mut cur, &sh, al);
            }
        }
        cur
    }

    /// 穴が通った道の黒い筋（GDR-ANIM-044）。古い所ほど細く薄く、穴の開き具合を掛ける
    fn streak(&self, buf: &mut [u8], st: &St, t: f64) {
        let p = &self.p;
        let Some((a, b)) = self.path_span() else { return };
        if p.streak <= 0.0 || t <= a {
            return;
        }
        let k = self.radius_at(st) / self.r0;
        if k <= 0.0 {
            return;
        }
        let from = if p.streak_life > 0.0 { a.max(t - p.streak_life) } else { a };
        let to = t.min(b);
        if to <= from {
            return;
        }
        let at = |tau: f64| {
            let e = smooth((tau - a) / (b - a));
            let c = self.path(e);
            (c.0 + self.scr.ox as f64, c.1 + self.scr.oy as f64)
        };
        let n = (((to - from) * 30.0).ceil() as usize).max(1);
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let mut cov = vec![0.0f32; fw * fh];
        let (mut bx0, mut by0, mut bx1, mut by1) = (fw, fh, 0usize, 0usize);
        for j in 0..n {
            let (t0, t1) = (from + (to - from) * j as f64 / n as f64, from + (to - from) * (j + 1) as f64 / n as f64);
            let age = t - t1;
            let f = if p.streak_life > 0.0 { (1.0 - age / p.streak_life).clamp(0.0, 1.0) } else { 1.0 };
            if f <= 0.0 {
                continue;
            }
            let hw = p.streak_width * self.r0 / 2.0 * (0.4 + 0.6 * f);
            let al = p.streak * f * k;
            let (pa, pb) = (at(t0), at(t1));
            let pad = hw + 2.0;
            let x0 = (pa.0.min(pb.0) - pad).floor().max(0.0) as usize;
            let y0 = (pa.1.min(pb.1) - pad).floor().max(0.0) as usize;
            let x1 = ((pa.0.max(pb.0) + pad).ceil().max(0.0) as usize).min(fw.saturating_sub(1));
            let y1 = ((pa.1.max(pb.1) + pad).ceil().max(0.0) as usize).min(fh.saturating_sub(1));
            if x0 > x1 || y0 > y1 {
                continue;
            }
            (bx0, by0, bx1, by1) = (bx0.min(x0), by0.min(y0), bx1.max(x1), by1.max(y1));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let d = seg_dist(x as f64 + 0.5, y as f64 + 0.5, pa, pb);
                    // 縁は太さの半分でぼかす
                    let c = (((hw - d) / (0.5 * hw) + 0.5).clamp(0.0, 1.0) * al) as f32;
                    let v = &mut cov[y * fw + x];
                    if c > *v {
                        *v = c;
                    }
                }
            }
        }
        if bx0 > bx1 {
            return;
        }
        for y in by0..=by1 {
            for x in bx0..=bx1 {
                let c = cov[y * fw + x] as f64;
                if c > 0.0 {
                    draw::blend(buf, (y * fw + x) * 3, p.streak_color, c);
                }
            }
        }
    }

    /// 半分 h の流れの時刻 tt の絵（評価の大きさ）
    fn picture(&self, tt: f64, h: usize) -> Vec<f64> {
        // 後半（h = 1）は 2 枚目があればその図形・写真・地（GDR-ANIM-045）
        let (shapes, photo, full, canvas, spin, start): (&[Shape], &[f64], &[f64], &[f64], &[f64], &[f64]) = match (&self.b, h) {
            (Some(b), 1) => (b.shapes, b.photo, &b.full, &b.canvas, &b.spin, &b.times),
            _ => (self.shapes, self.photo, &self.full, &self.canvas, &self.spin, &self.start[h]),
        };
        if tt < PHOTO {
            return photo.to_vec();
        }
        if tt < MORPH {
            let k = smooth(tt - PHOTO);
            return photo.iter().zip(full).map(|(p, f)| p + (f - p) * k).collect();
        }
        let mut cur = canvas.to_vec();
        let g = if h == 0 { self.g } else { self.mv.as_ref().map_or(self.g, |m| m.g2) };
        for (i, s) in shapes.iter().enumerate() {
            if tt < start[i] {
                self.t.apply_alpha(&mut cur, s, self.alpha);
            } else if let Some((m, al)) = self.fly(s, spin[i], tt - start[i], g, self.dirs[h]) {
                self.t.apply_alpha(&mut cur, &m, al);
            }
        }
        cur
    }

    /// 軌跡を画面に描く（GDR-ANIM-042）。線は画素ごとに覆いの最大をとって 1 回で混ぜ、影は右下に 1 画素
    fn trail(&self, buf: &mut [u8], st: &St) {
        let Some(gd) = &self.shape else { return };
        let tr = &self.p.trail;
        let k = self.radius_at(st) / self.r0;
        if k <= 0.0 {
            return;
        }
        let frac = match st.lt {
            None => 1.0,
            Some(_) if tr.t_in <= 0.0 => 1.0,
            // overlap: 頭で描かれ、終わりで逆に消える（対称）
            Some(lt) if st.half == 2 => ((lt - MORPH) / tr.t_in).min((self.total - lt - MORPH) / tr.t_in).clamp(0.0, 1.0),
            Some(lt) => ((lt - MORPH) / tr.t_in).clamp(0.0, 1.0),
        };
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let (cx, cy) = (st.c.0 + self.scr.ox as f64, st.c.1 + self.scr.oy as f64);
        // 単位の座標 → 画面: φ を r0 × size に。角度は反時計回りが正（画面は y が下向きなので符号を返す）
        let sc = self.trail_sc;
        let th = -(tr.angle.to_radians() + if tr.rotate { st.rot } else { 0.0 });
        let (si, co) = th.sin_cos();
        let to = |p: (f64, f64)| (cx + sc * (p.0 * co - p.1 * si), cy + sc * (p.0 * si + p.1 * co));
        // 描く線分（線分と不透明さ）
        let mut segs: Vec<((f64, f64), (f64, f64), f64)> = Vec::new();
        let total = gd.len.last().copied().unwrap_or(0.0);
        let upto = self.trail_from + (total - self.trail_from) * frac;
        let a_sp = tr.alpha * k;
        for i in 1..gd.spiral.len() {
            if gd.len[i - 1] >= upto {
                break;
            }
            let (a, mut b) = (gd.spiral[i - 1], gd.spiral[i]);
            if gd.len[i] > upto {
                let f = (upto - gd.len[i - 1]) / (gd.len[i] - gd.len[i - 1]);
                b = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
            }
            segs.push((to(a), to(b), a_sp));
        }
        if tr.kind == "golden" {
            let a_gr = tr.alpha * tr.grid * k * frac;
            for &(a, b) in &gd.grid {
                segs.push((to(a), to(b), a_gr));
            }
        }
        if segs.is_empty() {
            return;
        }
        let hw = (tr.width * self.r0).max(1.0) / 2.0;
        // 覆い（不透明さ込み）の最大
        let mut cov = vec![0.0f32; fw * fh];
        let (mut bx0, mut by0, mut bx1, mut by1) = (fw, fh, 0usize, 0usize);
        for &(a, b, al) in &segs {
            let pad = hw + 2.0;
            let x0 = (a.0.min(b.0) - pad).floor().max(0.0) as usize;
            let y0 = (a.1.min(b.1) - pad).floor().max(0.0) as usize;
            let x1 = ((a.0.max(b.0) + pad).ceil().max(0.0) as usize).min(fw.saturating_sub(1));
            let y1 = ((a.1.max(b.1) + pad).ceil().max(0.0) as usize).min(fh.saturating_sub(1));
            if x0 > x1 || y0 > y1 {
                continue;
            }
            (bx0, by0, bx1, by1) = (bx0.min(x0), by0.min(y0), bx1.max(x1), by1.max(y1));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let d = seg_dist(x as f64 + 0.5, y as f64 + 0.5, a, b);
                    let c = ((hw + 0.5 - d).clamp(0.0, 1.0) * al) as f32;
                    let v = &mut cov[y * fw + x];
                    if c > *v {
                        *v = c;
                    }
                }
            }
        }
        if bx0 > bx1 {
            return;
        }
        // 影（右下に 1 画素）→ 線
        if tr.shadow > 0.0 {
            for y in (by0 + 1)..=(by1 + 1).min(fh - 1) {
                for x in (bx0 + 1)..=(bx1 + 1).min(fw - 1) {
                    let c = cov[(y - 1) * fw + x - 1] as f64 * tr.shadow;
                    if c > 0.0 {
                        draw::blend(buf, (y * fw + x) * 3, [0.0; 3], c);
                    }
                }
            }
        }
        for y in by0..=by1 {
            for x in bx0..=bx1 {
                let c = cov[y * fw + x] as f64;
                if c > 0.0 {
                    draw::blend(buf, (y * fw + x) * 3, tr.color, c);
                }
            }
        }
    }

    /// 穴を画面に描く（回る腕・縁の光の輪・にじみ）
    fn hole(&self, buf: &mut [u8], st: &St) {
        let r = self.radius_at(st);
        if r < 0.5 {
            return;
        }
        let p = &self.p;
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let (cx, cy) = (st.c.0 + self.scr.ox as f64, st.c.1 + self.scr.oy as f64);
        let k = r / self.r0;
        let rot = st.rot;
        let rw = (p.ring_width * r).max(0.8);
        let reach = r + (3.0 * rw).max(p.glow * r * 3.0);
        let (x0, x1) = (((cx - reach).floor().max(0.0)) as usize, ((cx + reach).ceil().min(fw as f64 - 1.0)).max(0.0) as usize);
        let (y0, y1) = (((cy - reach).floor().max(0.0)) as usize, ((cy + reach).ceil().min(fh as f64 - 1.0)).max(0.0) as usize);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                let d = dx.hypot(dy);
                if d > reach {
                    continue;
                }
                let o = (y * fw + x) * 3;
                let phi = dy.atan2(dx) + rot;
                // 穴の中（縁は 1 画素でなめらかに）
                let cover = (r - d + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let mut col = p.color;
                    if p.arms > 0.0 && p.arm_light > 0.0 {
                        let f = d / r;
                        let w = 0.5 + 0.5 * (p.arms * phi + 5.0 * f).cos();
                        let b = p.arm_light * w.powi(3) * f * (1.0 - f).max(0.0).sqrt() * 2.0;
                        for c in 0..3 {
                            col[c] += (p.ring_color[c] - col[c]) * b.min(1.0);
                        }
                    }
                    draw::blend(buf, o, col, cover);
                }
                // 縁の光の輪（明るさのむらが回る）とにじみ
                if p.ring > 0.0 {
                    let mot = 0.6 + 0.25 * (2.0 * phi + 0.7).cos() + 0.15 * (5.0 * phi + 2.1).cos();
                    let ring = (-((d - r) / rw).powi(2)).exp();
                    // にじみは縁の 1 画素でなめらかに入れる（縁を横切るコマで画素が跳ねない）
                    let glow = if p.glow > 0.0 { 0.35 * (-(d - r).max(0.0) / (p.glow * r)).exp() * (d - r + 0.5).clamp(0.0, 1.0) } else { 0.0 };
                    let a = p.ring * k * mot * (ring + glow);
                    if a > 0.002 {
                        draw::add(buf, o, p.ring_color, a.min(2.0));
                    }
                }
            }
        }
    }
}

impl Fx for BlackHole<'_> {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let st = self.state(t);
        let img = self.scr.render(&self.picture_at(&st));
        buf.copy_from_slice(&img);
        self.streak(buf, &st, t);
        self.trail(buf, &st);
        self.hole(buf, &st);
    }
    fn note(&self) -> String {
        format!(
            "{}・図形 {}・穴の半径 {:.0} 画素・{:.2} 回転毎秒・消えるまで {:.1} 秒",
            if self.mv.is_some() { "黒い穴が動いて組み上げ直す" } else if self.reverse { "黒い穴から組み上がる" } else { "黒い穴に吸い込まれる" },
            self.shapes.len(),
            self.r0,
            self.p.spin,
            self.p.fade
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::sweep::place;
    use super::super::tests::{sh, PINK};
    use super::*;
    use crate::fit::Params as FitParams;

    #[test]
    fn swallows_and_builds() {
        let (w, h) = (60, 40);
        let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
        let shapes: Vec<Shape> = (0..30).map(|i| sh(5.0 + (i % 10) as f64 * 5.0, 8.0 + (i / 10) as f64 * 10.0, 3.0 + (i % 3) as f64, PINK)).collect();
        let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
        let (scr, _, _) = place(w, h, None);
        let blank = vec![0u8; scr.fw * scr.fh * 3];
        let frame = |b: &BlackHole, f: usize| {
            let mut buf = blank.clone();
            b.draw(&mut buf, f as f64 / 30.0);
            buf
        };
        for (len, order) in [(10.0, "near"), (60.0, "far"), (12.0, "random")] {
            let o = Opts { len, ..Opts::default() };
            let (n, total) = o.frames();
            let mut s = defaults();
            s.force("order", order).unwrap();
            // 小さい絵なので前の既定の半径（0.09）で見る
            s.force("radius", "0.09").unwrap();
            let p = Params::from(&s);
            p.check(len).unwrap();
            let mk = |name| BlackHole::new(name, &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, (30.0, 20.0), &o, p.clone());
            let (away, build) = (mk("blackhole-away"), mk("blackhole-build"));
            let (ph, cv) = (scr.render(&photo), scr.render(&away.canvas));
            // 最初は写真・最後のコマはキャンバスだけ（穴は閉じている）・2 秒ちょうどは描き終えた絵
            assert!(frame(&away, 0) == ph && frame(&away, n - 1) == cv, "len {len}");
            assert!(frame(&away, 60) == scr.render(&away.full));
            // 穴が閉じ始める前に図形は全部消える
            assert!(away.start[0].iter().all(|s| s + p.fade <= total - p.hold - p.close + 1e-9), "len {len}");
            // 開いている間は穴の中心が穴の色
            let mid = ((20 + scr.oy) * scr.fw + 30 + scr.ox) * 3;
            assert!(frame(&away, (4.0 * 30.0) as usize)[mid..mid + 3] == [0, 0, 0]);
            // 組み上げる: 時間の逆
            for f in [0, 37, n / 2, n - 1] {
                let mut b = blank.clone();
                away.draw(&mut b, total - f as f64 / 30.0);
                assert!(frame(&build, f) == b, "len {len} f {f}");
            }
        }
        // 吸い込まれる図形: 縁で keep、終わりで中心へ・不透明さ 0 に近づく
        let o = Opts { len: 12.0, ..Opts::default() };
        let p = Params::from(&defaults());
        let b = BlackHole::new("blackhole-away", &t, &shapes, &photo, [0.0; 3], scr, (30.0, 20.0), &o, p.clone());
        let (m, al) = b.flying(0, p.fade * 0.999, b.g, b.dirs[0]).unwrap();
        let c = seed_of(&m);
        assert!((c.x - 30.0).hypot(c.y - 20.0) < 0.1 && al < 0.01);
        assert!(b.flying(0, p.fade, b.g, b.dirs[0]).is_none());
        let (_, al) = b.flying(0, p.fade * p.rim_at, b.g, b.dirs[0]).unwrap();
        assert!((al - b.alpha * p.keep).abs() < 1e-9);
    }

    #[test]
    fn golden_trail() {
        // 区切りの線の片方の端は弧の端（正方形の角）に乗る（もう片方は弧の中心）・目は原点・外の長方形は横 φ
        let g = Golden::new(10, false);
        assert_eq!(g.spiral.len(), 10 * 24 + 1);
        let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-9;
        for &(a, b) in &g.grid[4..] {
            assert!(g.spiral.iter().any(|&p| close(p, a)) != g.spiral.iter().any(|&p| close(p, b)));
        }
        let xs: Vec<f64> = g.grid[..4].iter().map(|l| l.0 .0).collect();
        let w = xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
        assert!((w - PHI).abs() < 1e-9);
        // 目は外の長方形の中（横 72.4% の所）・螺旋は内へ近づく
        let left = g.grid[0].0 .0;
        assert!(((0.0 - left) / PHI - 0.7236).abs() < 1e-3);
        let (a, b) = (g.spiral[0], *g.spiral.last().unwrap());
        assert!(b.0.hypot(b.1) < 0.02 * a.0.hypot(a.1));
        // 上下を返すと y の符号が逆
        let m = Golden::new(10, true);
        assert!(g.spiral.iter().zip(&m.spiral).all(|(p, q)| (p.0 - q.0).abs() < 1e-12 && (p.1 + q.1).abs() < 1e-12));
        // 描く: none は軌跡なし・golden は穴の外の線の所が変わる・spin の符号で巻く向きが替わる
        let (w, h) = (120, 80);
        let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
        let shapes: Vec<Shape> = vec![sh(10.0, 10.0, 3.0, PINK)];
        let photo = vec![100.0; w * h * 3];
        let (scr, _, _) = place(w, h, None);
        let o = Opts { len: 12.0, ..Opts::default() };
        let mk = |kv: &[(&str, &str)]| {
            let mut s = defaults();
            for (k, v) in kv {
                s.force(k, v).unwrap();
            }
            let p = Params::from(&s);
            p.check(12.0).unwrap();
            BlackHole::new("blackhole-away", &t, &shapes, &photo, [100.0; 3], scr, (60.0, 40.0), &o, p)
        };
        let draw = |b: &BlackHole, tt: f64| {
            let mut buf = vec![0u8; scr.fw * scr.fh * 3];
            b.draw(&mut buf, tt);
            buf
        };
        let none = mk(&[]);
        assert!(none.shape.is_none());
        let gold = mk(&[("trail", "golden")]);
        assert!(draw(&gold, 6.0) != draw(&none, 6.0));
        assert!(draw(&gold, 1.5) == draw(&none, 1.5));
        assert!(mk(&[("trail", "spiral"), ("spin", "-0.1")]).shape.unwrap().spiral[3].1 * gold.shape.as_ref().unwrap().spiral[3].1 < 0.0);
        assert!(mk(&[("trail", "spiral"), ("trail-flip", "on")]).shape.unwrap().spiral[3].1 * gold.shape.as_ref().unwrap().spiral[3].1 < 0.0);
        // 画面全体（既定）: 外の長方形の辺はどれも、穴の中心から画面のいちばん遠い角より遠い・螺旋の内の端は穴の中
        let gd = gold.shape.as_ref().unwrap();
        let far = [(0.0, 0.0), (120.0, 0.0), (0.0, 80.0), (120.0, 80.0)].iter().map(|&(x, y): &(f64, f64)| (x - 60.0).hypot(y - 40.0)).fold(0.0, f64::max);
        assert!(gd.grid[..4].iter().all(|&(a, b)| seg_dist(0.0, 0.0, a, b) * gold.trail_sc >= far));
        let last = gd.spiral.last().unwrap();
        assert!(last.0.hypot(last.1) * gold.trail_sc < gold.r0 && gold.trail_from > 0.0);
        // 数を書けば その倍率
        let fixed = mk(&[("trail", "golden"), ("trail-size", "9")]);
        assert!((fixed.trail_sc - fixed.r0 * 9.0 / PHI).abs() < 1e-9 && fixed.shape.as_ref().unwrap().spiral.len() == 10 * 24 + 1);
    }

    #[test]
    fn moves_and_rebuilds() {
        // blackhole-move: 前半は 1 つ目の場所の away・後半は 2 つ目の場所の away の時間の逆・動く間も穴は開いたまま
        let (w, h) = (80, 40);
        let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
        let shapes: Vec<Shape> = (0..40).map(|i| sh(4.0 + (i % 10) as f64 * 8.0, 6.0 + (i / 10) as f64 * 9.0, 3.0 + (i % 3) as f64, PINK)).collect();
        let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
        let (scr, _, _) = place(w, h, None);
        let frame = |b: &BlackHole, tt: f64| {
            let mut buf = vec![0u8; scr.fw * scr.fh * 3];
            b.draw(&mut buf, tt);
            buf
        };
        let (g1, g2) = ((24.0, 20.0), (56.0, 20.0));
        // 長さはコマに割り切れる値（前半 11 秒・比べる away は 12.5 秒）
        let o = Opts { len: 24.5, ..Opts::default() };
        let mut ds = defaults();
        for (k, v) in [("flow", "sequential"), ("path", "straight"), ("streak", "0")] {
            ds.force(k, v).unwrap();
        }
        let p = Params::from(&ds);
        p.check_move(24.5).unwrap();
        let mv = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g1, None, &o, p.clone());
        // 2 つ目を書かなければ左右に返した所
        assert!(mv.mv.as_ref().unwrap().g2 == g2);
        let (n, total) = o.frames();
        let ta = mv.mv.as_ref().unwrap().ta;
        assert!((ta - (total - p.mv) / 2.0).abs() < 1e-9);
        // 最初と最後のコマは写真
        let ph = scr.render(&photo);
        assert!(frame(&mv, 0.0) == ph && frame(&mv, (n - 1) as f64 / 30.0) == ph);
        // 前半・後半は、長さ Ta + close + hold の away（1 つ目・2 つ目の場所）と同じコマ
        let oa = Opts { len: ta + p.close + p.hold, ..Opts::default() };
        let a1 = BlackHole::new("blackhole-away", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g1, &oa, p.clone());
        let a2 = BlackHole::new("blackhole-away", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g2, &oa, p.clone());
        for lt in [0.5, 2.5, 4.0, 6.0, ta - 0.2] {
            assert!(frame(&mv, lt) == frame(&a1, lt), "前半 {lt}");
            assert!(frame(&mv, total - lt) == frame(&a2, lt), "後半 {lt}");
        }
        // 動く間: 穴は開いたまま・中心は 1 つ目から 2 つ目へ・角度は途切れない
        for f in 0..=20 {
            let tt = ta + p.mv * f as f64 / 20.0;
            let st = mv.state(tt);
            assert!((mv.radius_at(&st) - mv.r0).abs() < 1e-9);
            assert!(st.c.0 >= g1.0 - 1e-9 && st.c.0 <= g2.0 + 1e-9);
        }
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(mv.state(ta - 1e-9).rot, mv.state(ta).rot) && near(mv.state(ta + p.mv - 1e-9).rot, mv.state(ta + p.mv).rot));
        // same: 後半も同じ向きに回り続ける・渦の向きも逆
        let mut s = ds.clone();
        s.force("move-spin", "same").unwrap();
        let same = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g1, Some(g2), &o, Params::from(&s));
        assert!(same.state(total - 1.0).rot > same.state(ta + p.mv).rot && same.dirs[1] == -same.dirs[0]);
        // 長さの検査: 既定の値で 14.5 秒が要る
        assert!(p.check_move(14.0).is_err() && p.check_move(15.0).is_ok());
    }

    #[test]
    fn overlaps_while_moving() {
        // overlap（GDR-ANIM-044）: 穴はうねりながらずっと動き、図形は吸い込まれてから lag 秒後に戻る
        let (w, h) = (80, 40);
        let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
        let shapes: Vec<Shape> = (0..40).map(|i| sh(4.0 + (i % 10) as f64 * 8.0, 6.0 + (i / 10) as f64 * 9.0, 3.0 + (i % 3) as f64, PINK)).collect();
        let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
        let (scr, _, _) = place(w, h, None);
        let frame = |b: &BlackHole, tt: f64| {
            let mut buf = vec![0u8; scr.fw * scr.fh * 3];
            b.draw(&mut buf, tt);
            buf
        };
        let o = Opts { len: 24.0, ..Opts::default() };
        let p = Params::from(&defaults());
        assert!(p.overlap && p.snake && (p.radius - 0.06).abs() < 1e-12);
        p.check_move(24.0).unwrap();
        assert!(p.check_move(11.0).is_err() && p.check_move(12.0).is_ok());
        let (g1, g2) = ((24.0, 20.0), (56.0, 20.0));
        let b = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g1, None, &o, p.clone());
        let m = b.mv.as_ref().unwrap();
        // 既定の遅れ (E1 − S0) ÷ 3 = 6 秒・S0 3・E1 21
        assert!((m.s0 - 3.0).abs() < 1e-9 && (m.e1 - 21.0).abs() < 1e-9 && (m.lag - 6.0).abs() < 1e-9);
        let (n, total) = o.frames();
        let ph = scr.render(&photo);
        assert!(frame(&b, 0.0) == ph && frame(&b, (n - 1) as f64 / 30.0) == ph && frame(&b, total - 0.5) == ph);
        // どの図形も、吸い込まれて消えてから出てくる・最後の図形は E1 に戻り終わる
        assert!(b.start[0].iter().all(|s| s + m.lag - p.fade >= s + p.fade - 1e-9));
        assert!(b.start[0].iter().all(|s| s + m.lag <= m.e1 + 1e-9));
        // 重なり: 吸い込まれる図形と出てくる図形が同時に飛ぶ時刻がある
        let both = (0..200).map(|j| m.s0 + (m.e1 - m.s0) * j as f64 / 200.0).any(|tt| {
            let sucking = b.start[0].iter().any(|s| tt > *s && tt < s + p.fade);
            let coming = b.start[0].iter().any(|s| tt > s + m.lag - p.fade && tt < s + m.lag);
            sucking && coming
        });
        assert!(both);
        // 穴: S0〜E1 は開いたまま・道筋は両端で 2 つの場所・横へ止まらず進む・うねりで縦に外れる・角度は途切れない
        let mut last_x = f64::MIN;
        let mut off = 0.0f64;
        for j in 0..=100 {
            let tt = m.s0 + (m.e1 - m.s0) * j as f64 / 100.0;
            let st = b.state(tt);
            assert!((b.radius_at(&st) - b.r0).abs() < 1e-9);
            assert!(st.c.0 >= last_x - 1e-9);
            last_x = st.c.0;
            off = off.max((st.c.1 - 20.0).abs());
            let (r0, r1) = (b.state(tt - 1e-6).rot, b.state(tt + 1e-6).rot);
            assert!((r0 - r1).abs() < 1e-4);
        }
        let near = |a: (f64, f64), c: (f64, f64)| (a.0 - c.0).hypot(a.1 - c.1) < 1e-9;
        assert!(near(b.path(0.0), g1) && near(b.path(1.0), g2) && off > 1.0);
        // 黒い筋: 通った後の道が暗くなる（筋なしと比べる）
        let mut ns = defaults();
        ns.force("streak", "0").unwrap();
        let nb = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [200.0, 200.0, 200.0], scr, g1, None, &o, Params::from(&ns));
        let sb = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [200.0, 200.0, 200.0], scr, g1, None, &o, p.clone());
        let tt = 12.0;
        let c = sb.path(smooth((tt - 1.5 - m.s0) / (m.e1 - m.s0)));
        let px = ((c.1.round() as usize + scr.oy) * scr.fw + c.0.round() as usize + scr.ox) * 3;
        let (fs, fnn) = (frame(&sb, tt), frame(&nb, tt));
        assert!(fs[px] < fnn[px]);
    }

    #[test]
    fn builds_second_picture() {
        // 2 枚目（GDR-ANIM-045）: 最初は 1 枚目の写真・最後は 2 枚目の写真・地はなめらかに移る・2 枚目は 2 つ目の場所に近いほど遅く戻る
        let (w, h) = (80, 40);
        let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
        let sa: Vec<Shape> = (0..40).map(|i| sh(4.0 + (i % 10) as f64 * 8.0, 6.0 + (i / 10) as f64 * 9.0, 3.0 + (i % 3) as f64, PINK)).collect();
        let sb: Vec<Shape> = (0..30).map(|i| sh(6.0 + (i % 10) as f64 * 7.5, 8.0 + (i / 10) as f64 * 11.0, 2.5 + (i % 2) as f64, [40.0, 90.0, 200.0])).collect();
        let pa: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
        let pb: Vec<f64> = (0..w * h * 3).map(|i| (i % 97) as f64 + 100.0).collect();
        let (scr, _, _) = place(w, h, None);
        let frame = |b: &BlackHole, tt: f64| {
            let mut buf = vec![0u8; scr.fw * scr.fh * 3];
            b.draw(&mut buf, tt);
            buf
        };
        let (g1, g2) = ((24.0, 20.0), (56.0, 20.0));
        for flow in ["overlap", "sequential"] {
            let mut s = defaults();
            s.force("flow", flow).unwrap();
            s.force("streak", "0").unwrap();
            let p = Params::from(&s);
            let o = Opts { len: 24.0, ..Opts::default() };
            let (n, total) = o.frames();
            let b = BlackHole::with_move("blackhole-move", &t, &sa, &pa, [20.0, 30.0, 40.0], scr, g1, Some(g2), &o, p.clone()).with_second(&sb, &pb, [200.0, 180.0, 160.0], 0);
            assert!(frame(&b, 0.0) == scr.render(&pa), "{flow}");
            assert!(frame(&b, (n - 1) as f64 / 30.0) == scr.render(&pb), "{flow}");
            // 地: 1 枚目の地 → 2 枚目の地。途中で跳ねない
            let mut prev = b.canvas_at(0.0)[0];
            assert!((prev - 20.0).abs() < 1e-9 && (b.canvas_at(total)[0] - 200.0).abs() < 1e-9);
            for j in 1..=480 {
                let c = b.canvas_at(total * j as f64 / 480.0)[0];
                assert!(c >= prev - 1e-9 && c - prev < 8.0, "{flow} {j}");
                prev = c;
            }
            let sec = b.b.as_ref().unwrap();
            // 1 枚目の窓（GDR-ANIM-046）: overlap は既定 0.6 で縮み、sequential は既定で今と同じ
            let one = BlackHole::with_move("blackhole-move", &t, &sa, &pa, [20.0, 30.0, 40.0], scr, g1, Some(g2), &o, p.clone());
            let s0 = 2.0 + p.open;
            let k = if flow == "overlap" { 0.6 } else { 1.0 };
            assert!(b.start[0].iter().zip(&one.start[0]).all(|(x, y)| (x - (s0 + (y - s0) * k)).abs() < 1e-9), "{flow}");
            if flow == "overlap" {
                let m = b.mv.as_ref().unwrap();
                // e_j は S0 + lag〜E1・2 つ目の場所に近いほど遅い
                assert!(sec.times.iter().all(|e| *e >= m.s0 + m.lag - 1e-9 && *e <= m.e1 + 1e-9));
                // 順は近さ 7 割・小ささ 3 割なので、近い半分が遠い半分より平均して遅く戻る
                let d = |k: usize| (seed_of(&sb[k]).x - g2.0).hypot(seed_of(&sb[k]).y - g2.1);
                let mut idx: Vec<usize> = (0..sb.len()).collect();
                idx.sort_by(|&i, &j| d(i).total_cmp(&d(j)));
                let mean = |v: &[usize]| v.iter().map(|&k| sec.times[k]).sum::<f64>() / v.len() as f64;
                let (near, far) = idx.split_at(idx.len() / 2);
                assert!(mean(near) > mean(far));
                // 飛び始め・戻り終わりの前後で色が跳ねない（置いた順のまま重ねる）
                let s0 = b.start[0][3];
                let (f0, f1) = (frame(&b, s0 - 1e-4), frame(&b, s0 + 1e-4));
                assert!(f0.iter().zip(&f1).all(|(x, y)| (*x as i32 - *y as i32).abs() <= 2));
            }
        }
    }

    #[test]
    fn length_check() {
        let p = Params::from(&defaults());
        assert!(p.check(10.0).is_ok());
        let mut s = defaults();
        s.force("fade", "8").unwrap();
        assert!(Params::from(&s).check(10.0).is_err() && Params::from(&s).check(15.0).is_ok());
        s.force("arms", "2.5").unwrap();
        assert!(Params::from(&s).check(30.0).is_err());
        // 2 枚の絵の lag の既定は窓の 0.6（T 24 で 10.8 秒）
        let mut s2 = defaults();
        s2.force("to", "b.png").unwrap();
        let p2 = Params::from(&s2);
        assert!((p2.overlap_times(24.0).2 - 10.8).abs() < 1e-9 && (p.overlap_times(24.0).2 - 6.0).abs() < 1e-9);
        assert!(p2.check_move(24.0).is_ok() && p2.check_suck(24.0).is_ok());
        // 軌跡: none のまま値を付けたら誤り・正方形は整数・描かれる長さは長さの内
        let mut s = defaults();
        s.force("trail-size", "5").unwrap();
        assert!(Params::trail_without(&s).as_deref() == Some("--effect-hole-trail-size"));
        s.force("trail", "golden").unwrap();
        assert!(Params::trail_without(&s).is_none());
        s.force("trail-squares", "3.5").unwrap();
        assert!(Params::from(&s).check(15.0).is_err());
        s.force("trail-squares", "4").unwrap();
        s.force("trail-in", "10").unwrap();
        assert!(Params::from(&s).check(12.0).is_err() && Params::from(&s).check(15.0).is_ok());
    }
}
