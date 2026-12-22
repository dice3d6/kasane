//! 黒い穴のオプションの表と値（`--effect-hole-*`・軌跡の値・長さの既定）。`src/effect/hole.rs` から移した（GDR-DEV-013）

use super::*;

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

/// blackhole-move だけの値の名前（使い方から隠す。読み方は変えない。ユーザーの依頼。2026-12-04）
pub const MOVE_KEYS: &[&str] = &["move", "move-spin", "flow", "lag", "path", "snake-amp", "snake-waves", "streak", "streak-width", "streak-life", "streak-color", "to", "to-shape", "to-n", "suck"];

/// 軌跡の値の名前（trail が none のまま付けたら誤り）
pub(super) const TRAIL_KEYS: [&str; 12] = ["trail-size", "trail-squares", "trail-in", "trail-rotate", "trail-flip", "trail-angle", "trail-color", "trail-width", "trail-alpha", "trail-grid", "trail-shadow", "trail"];

/// 既定の値の表
pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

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

    pub(super) fn check_common(&self) -> Result<(), String> {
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
        crate::effect::LEN_DEFAULT
    }
}
