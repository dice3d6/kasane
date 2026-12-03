//! 部品箱の動画の刺激の演出 `--parts-hype`（GDR-ANIM-028）。値の表と、出来事からの経過で演出の値を返す関数。
//! 描くのは `parts.rs`。ここの関数は描かずに数を返す（単体で確かめられるように）。

use crate::opts::{Set, Spec, Ty};

/// オプションの頭の名前
pub const PREFIX: &str = "--parts-hype-";

/// オプションの表（GDR-ANIM-028 の決定の表と同じ。名前・型と範囲・既定・説明）
pub const SPECS: &[Spec] = &[
    Spec { name: "pop", ty: Ty::Num(0.0, 4.0, 1.0), help: "ポップの拡大の倍率（0.15 × 倍率。0 でなし）" },
    Spec { name: "pop-time", ty: Ty::Num(0.0, 1.0, 0.15), help: "ポップの長さ（秒）" },
    Spec { name: "pop-to", ty: Ty::Num(0.0, 6.0, 2.0), help: "ポップする大きさ（1 特大・2 大 … 6 超極小。この番号まで）" },
    Spec { name: "glow", ty: Ty::Num(0.0, 4.0, 1.0), help: "着いた図形の縁の光の明るさの倍率" },
    Spec { name: "glow-time", ty: Ty::Num(0.0, 2.0, 0.2), help: "光が消えるまで（秒）" },
    Spec { name: "glow-color", ty: Ty::Color("ffffff"), help: "光の色" },
    Spec { name: "glow-to", ty: Ty::Num(0.0, 6.0, 6.0), help: "光る大きさ（この番号まで）" },
    Spec { name: "shake", ty: Ty::Num(0.0, 4.0, 1.0), help: "揺れの振れ幅の倍率（画面の短い辺の 1% × 倍率）" },
    Spec { name: "shake-time", ty: Ty::Num(0.0, 2.0, 0.25), help: "揺れの長さ（秒）" },
    Spec { name: "shake-to", ty: Ty::Num(0.0, 6.0, 2.0), help: "揺らす大きさ（この番号まで）" },
    Spec { name: "shake-target", ty: Ty::Choice(&["screen", "picture"], "screen"), help: "揺らす範囲（画面全体・絵だけ）" },
    Spec { name: "shake-freq", ty: Ty::Num(1.0, 60.0, 18.0), help: "揺れの速さ（回/秒）" },
    Spec { name: "shake-curve", ty: Ty::Num(0.5, 4.0, 2.0), help: "揺れの減り方（(1 − 経過)^この値）" },
    Spec { name: "hold", ty: Ty::Num(0.0, 0.5, 0.1), help: "着く直前の溜めの長さ（秒）" },
    Spec { name: "hold-to", ty: Ty::Num(0.0, 6.0, 1.0), help: "溜める大きさ（この番号まで）" },
    Spec { name: "hold-near", ty: Ty::Num(0.0, 0.5, 0.08), help: "直前の姿の、道のりの残りの割合" },
    Spec { name: "hold-scale", ty: Ty::Num(1.0, 1.5, 1.08), help: "直前の姿の大きさの倍率" },
    Spec { name: "hold-max", ty: Ty::Num(0.0, 0.5, 0.33), help: "溜めの長さの上限（飛ぶ時間に対する割合）" },
    Spec { name: "meter", ty: Ty::Choice(&["on", "off"], "on"), help: "完成度のメーター" },
    Spec { name: "meter-pos", ty: Ty::Choice(&["top", "bottom", "overlay"], "top"), help: "メーターの場所（top 絵と箱の間・bottom 箱の下・overlay 絵の下の端に重ねる）" },
    Spec { name: "meter-percent-text", ty: Ty::Text("完成度 {p}%"), help: "割合の文字（{p} が割合。空で出さない）" },
    Spec { name: "meter-count-text", ty: Ty::Text("×{n} 個"), help: "数の文字（{n} 着いた数・{N} 全部の数。空で出さない）" },
    Spec { name: "meter-height", ty: Ty::Num(16.0, 80.0, 36.0), help: "メーターの帯の高さ（画素）" },
    Spec { name: "meter-bar", ty: Ty::Num(2.0, 30.0, 8.0), help: "棒の太さ（画素）" },
    Spec { name: "meter-font", ty: Ty::Num(8.0, 60.0, 22.0), help: "文字の大きさ（画素）" },
    Spec { name: "meter-color", ty: Ty::Color("ffd84a"), help: "棒の色" },
    Spec { name: "meter-text-color", ty: Ty::Color("ffffff"), help: "文字の色" },
    Spec { name: "meter-digits", ty: Ty::Choice(&["auto", "on", "off"], "auto"), help: "割合と数の文字の代わりに、着いた数字を右から詰めて並べる（あふれたら左から消える。--digit-order pi なら 3.14159…。auto は数字の図形のとき。GDR-FIT-016）" },
    Spec { name: "meter-digits-mark", ty: Ty::Text("auto"), help: "数字の列で色を変える桁（台本の近道。小数の桁の番号の範囲 762-767 をカンマで並べる。1 つ目の範囲は色と時間の効果、2 つ目からは色だけ。auto は src の既定の台本（円周率ならファインマン・ポイント）。off でなし。--parts-script を書けば既定の台本は読まない。GDR-ANIM-040）" },
    Spec { name: "meter-digits-mark-slow", ty: Ty::Choice(&["video", "meter"], "video"), help: "印の桁で遅くするもの（video 動画全体をスローにし、メーターは着いた数どおり・meter メーターの列だけ遅らせて後で追いつく）" },
    Spec { name: "meter-digits-mark-step", ty: Ty::Num(0.0, 2.0, 0.25), help: "色を変える桁を 1 桁ずつ出す間（秒。数字の流れをそこだけ遅くする。0 で遅くしない。台本の slow=auto の値）" },
    Spec { name: "meter-digits-mark-hold", ty: Ty::Num(0.0, 10.0, 1.0), help: "色を変える桁が出そろってから止める長さ（秒。台本の hold=auto の値）" },
    Spec { name: "meter-digits-mark-scroll", ty: Ty::Num(0.0, 2.0, 0.1), help: "止めた後、色を変えた桁が左の端で全部切れるまで 1 桁ずつ流す間（秒。0 ですぐ追いつく。台本の scroll=auto の値）" },
    Spec { name: "meter-digits-catch", ty: Ty::Num(10.0, 5000.0, 600.0), help: "遅らせた後に着いた数へ追いつく速さ（桁/秒）" },
    Spec { name: "meter-digits-mark-color", ty: Ty::Color("ff3b30"), help: "色を変える桁の文字の色（台本の color=auto の値）" },
    Spec { name: "meter-hide", ty: Ty::Choice(&["gap", "reveal", "never"], "reveal"), help: "消える場面（しめの間・答えの始まり・消さない）" },
    Spec { name: "rank", ty: Ty::List(5, "SSR,SR,R,N,N"), help: "大きさごとの札（特大・大・中・小・極小。超極小は極小の札。空はその大きさで出さない）" },
    Spec { name: "rank-time", ty: Ty::Num(0.0, 2.0, 0.4), help: "札が大きく出て縮む長さ（秒）" },
    Spec { name: "rank-size", ty: Ty::Num(16.0, 200.0, 72.0), help: "札の文字の大きさ（出始め。縮んで半分に）" },
    Spec { name: "rank-color", ty: Ty::Color("ffd84a"), help: "札の色" },
    Spec { name: "rank-edge", ty: Ty::Num(0.0, 4.0, 1.0), help: "箱の縁の光の明るさの倍率" },
    Spec { name: "rank-edge-color", ty: Ty::Color("ffd84a"), help: "箱の縁の光の色" },
    Spec { name: "rank-rainbow-to", ty: Ty::Num(0.0, 6.0, 1.0), help: "縁を虹色にする大きさ（この番号まで。0 でなし）" },
    Spec { name: "rank-rainbow-speed", ty: Ty::Num(0.0, 5.0, 0.5), help: "虹色が回る速さ（回/秒）" },
    Spec { name: "charge", ty: Ty::Num(0.0, 4.0, 1.0), help: "正解前の集中線の濃さの倍率" },
    Spec { name: "charge-lines", ty: Ty::Num(0.0, 200.0, 48.0), help: "集中線の本数" },
    Spec { name: "charge-width", ty: Ty::Num(0.5, 10.0, 2.0), help: "集中線の太さ（外の端。画素）" },
    Spec { name: "charge-color", ty: Ty::Color("ffffff"), help: "集中線の色" },
    Spec { name: "charge-spin", ty: Ty::Num(0.0, 2.0, 0.05), help: "集中線が回る速さ（回/秒）" },
    Spec { name: "charge-zoom", ty: Ty::Num(0.0, 0.3, 0.06), help: "寄りの大きさ（1 + この値まで）" },
    Spec { name: "charge-zoom-back", ty: Ty::Num(0.0, 1.0, 0.1), help: "寄りが戻る長さ（秒。答えの始まりから）" },
    Spec { name: "charge-pulses", ty: Ty::Num(0.0, 5.0, 3.0), help: "大きな文字が脈打つ回数" },
    Spec { name: "charge-pulse-size", ty: Ty::Num(0.0, 0.5, 0.12), help: "脈打つ大きさ（1 + この値まで）" },
    Spec { name: "flash", ty: Ty::Num(0.0, 4.0, 1.0), help: "答えの閃光の明るさの倍率" },
    Spec { name: "flash-time", ty: Ty::Num(0.0, 1.0, 0.1), help: "閃光の長さ（秒）" },
    Spec { name: "flash-color", ty: Ty::Color("ffffff"), help: "閃光の色" },
    Spec { name: "confetti", ty: Ty::Num(0.0, 10.0, 3.0), help: "紙吹雪の量（エフェクト confetti の既定の量に掛ける倍率。0 でなし）" },
    Spec { name: "confetti-time", ty: Ty::Num(0.0, 10.0, 4.0), help: "紙吹雪を降らせる長さ（秒。動画の終わりで切れる）" },
    Spec { name: "confetti-fade", ty: Ty::Num(0.0, 3.0, 1.0), help: "紙吹雪が薄れる長さ（秒）" },
    Spec { name: "confetti-colors", ty: Ty::Colors("ff506e,ffc83c,46aaff,78dc6e,c878ff,ff963c"), help: "紙吹雪の色" },
    Spec { name: "confetti-wind", ty: Ty::Num(0.0, 360.0, 220.0), help: "紙吹雪の風の向き（度。0 右へ・90 上へ・270 下へ）" },
];

/// メーターの場所
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MeterPos {
    Top,
    Bottom,
    Overlay,
}

/// メーターが消える場面
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MeterHide {
    Gap,
    Reveal,
    Never,
}

/// 演出の設定（表の値を型にしたもの。秒はコマに丸めてある。番号は 1 特大 … 6 超極小）
#[derive(Clone, Debug, PartialEq)]
pub struct Hype {
    pub pop: f64,
    pub pop_time: f64,
    pub pop_to: usize,
    pub glow: f64,
    pub glow_time: f64,
    pub glow_color: [f64; 3],
    pub glow_to: usize,
    pub shake: f64,
    pub shake_time: f64,
    pub shake_to: usize,
    pub shake_picture: bool,
    pub shake_freq: f64,
    pub shake_curve: f64,
    pub hold: f64,
    pub hold_to: usize,
    pub hold_near: f64,
    pub hold_scale: f64,
    pub hold_max: f64,
    pub meter: bool,
    pub meter_pos: MeterPos,
    pub meter_pct: String,
    pub meter_cnt: String,
    pub meter_h: f64,
    pub meter_bar: f64,
    pub meter_font: f64,
    pub meter_color: [f64; 3],
    pub meter_text_color: [f64; 3],
    pub meter_hide: MeterHide,
    /// メーターに数字を並べる（auto は数字の図形のとき。GDR-FIT-016）
    pub meter_digits: Option<bool>,
    /// 色を変える桁（小数の桁の番号の範囲。auto は None）と色（GDR-FIT-016）
    pub meter_mark: Option<Vec<(usize, usize)>>,
    pub meter_mark_color: [f64; 3],
    /// 印の桁を出す間・出そろってから止める長さ（秒）・追いつく速さ（桁/秒）
    pub meter_mark_step: f64,
    pub meter_mark_hold: f64,
    /// 印の桁で動画全体をスローにするか（false ならメーターの列だけ遅らせる）
    pub meter_mark_video: bool,
    pub meter_mark_scroll: f64,
    pub meter_catch: f64,
    pub rank: [String; 5],
    pub rank_time: f64,
    pub rank_size: f64,
    pub rank_color: [f64; 3],
    pub rank_edge: f64,
    pub rank_edge_color: [f64; 3],
    pub rainbow_to: usize,
    pub rainbow_speed: f64,
    pub charge: f64,
    pub charge_lines: usize,
    pub charge_width: f64,
    pub charge_color: [f64; 3],
    pub charge_spin: f64,
    pub charge_zoom: f64,
    pub charge_zoom_back: f64,
    pub charge_pulses: usize,
    pub charge_pulse_size: f64,
    pub flash: f64,
    pub flash_time: f64,
    pub flash_color: [f64; 3],
    pub confetti: f64,
    pub confetti_time: f64,
    pub confetti_fade: f64,
    pub confetti_colors: Vec<[f64; 3]>,
    pub confetti_wind: f64,
}

/// 1 秒のコマの数（部品箱の動画と同じ）
pub const FPS: f64 = 30.0;

/// 長さをコマに丸める（0 はなし。0 でなければ最低 1 コマ）
pub fn secs(x: f64) -> f64 {
    if x <= 0.0 { 0.0 } else { (x * FPS).round().max(1.0) / FPS }
}

impl Hype {
    pub fn from(s: &Set) -> Hype {
        let n = |k: &str| s.num(k);
        let t = |k: &str| secs(s.num(k));
        let u = |k: &str| s.num(k).round() as usize;
        Hype {
            pop: n("pop"),
            pop_time: t("pop-time"),
            pop_to: u("pop-to"),
            glow: n("glow"),
            glow_time: t("glow-time"),
            glow_color: s.color("glow-color"),
            glow_to: u("glow-to"),
            shake: n("shake"),
            shake_time: t("shake-time"),
            shake_to: u("shake-to"),
            shake_picture: s.str("shake-target") == "picture",
            shake_freq: n("shake-freq"),
            shake_curve: n("shake-curve"),
            hold: t("hold"),
            hold_to: u("hold-to"),
            hold_near: n("hold-near"),
            hold_scale: n("hold-scale"),
            hold_max: n("hold-max"),
            meter: s.str("meter") == "on",
            meter_pos: match s.str("meter-pos") {
                "bottom" => MeterPos::Bottom,
                "overlay" => MeterPos::Overlay,
                _ => MeterPos::Top,
            },
            meter_pct: s.str("meter-percent-text").to_string(),
            meter_cnt: s.str("meter-count-text").to_string(),
            meter_h: n("meter-height"),
            meter_bar: n("meter-bar"),
            meter_font: n("meter-font"),
            meter_color: s.color("meter-color"),
            meter_text_color: s.color("meter-text-color"),
            meter_digits: match s.str("meter-digits") {
                "on" => Some(true),
                "off" => Some(false),
                _ => None,
            },
            meter_mark: mark_ranges(s.str("meter-digits-mark")).unwrap_or_default(),
            meter_mark_color: s.color("meter-digits-mark-color"),
            meter_mark_step: n("meter-digits-mark-step"),
            meter_mark_hold: n("meter-digits-mark-hold"),
            meter_mark_video: s.str("meter-digits-mark-slow") == "video",
            meter_mark_scroll: n("meter-digits-mark-scroll"),
            meter_catch: n("meter-digits-catch"),
            meter_hide: match s.str("meter-hide") {
                "gap" => MeterHide::Gap,
                "never" => MeterHide::Never,
                _ => MeterHide::Reveal,
            },
            rank: std::array::from_fn(|i| s.list("rank")[i].clone()),
            rank_time: t("rank-time"),
            rank_size: n("rank-size"),
            rank_color: s.color("rank-color"),
            rank_edge: n("rank-edge"),
            rank_edge_color: s.color("rank-edge-color"),
            rainbow_to: u("rank-rainbow-to"),
            rainbow_speed: n("rank-rainbow-speed"),
            charge: n("charge"),
            charge_lines: u("charge-lines"),
            charge_width: n("charge-width"),
            charge_color: s.color("charge-color"),
            charge_spin: n("charge-spin"),
            charge_zoom: n("charge-zoom"),
            charge_zoom_back: t("charge-zoom-back"),
            charge_pulses: u("charge-pulses"),
            charge_pulse_size: n("charge-pulse-size"),
            flash: n("flash"),
            flash_time: t("flash-time"),
            flash_color: s.color("flash-color"),
            confetti: n("confetti"),
            confetti_time: t("confetti-time"),
            confetti_fade: t("confetti-fade"),
            confetti_colors: s.colors("confetti-colors").to_vec(),
            confetti_wind: n("confetti-wind"),
        }
    }

    /// 大きさ g（0 = 特大 … 5 = 超極小）が「番号 to まで」に入るか
    pub fn upto(g: usize, to: usize) -> bool {
        g < to
    }
}

/// 既定の値の表
pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// `--parts-hype-meter-digits-mark` を読む: auto → None・off → 空・「762-767,1000」→ 範囲（両端を含む。GDR-FIT-016）
pub fn mark_ranges(v: &str) -> Result<Option<Vec<(usize, usize)>>, String> {
    match v.trim() {
        "auto" => Ok(None),
        "off" | "" => Ok(Some(Vec::new())),
        v => v
            .split(',')
            .map(|w| {
                let (a, b) = w.split_once('-').unwrap_or((w, w));
                let (a, b) = (a.trim().parse::<usize>(), b.trim().parse::<usize>());
                match (a, b) {
                    (Ok(a), Ok(b)) if a <= b => Ok((a, b)),
                    _ => Err(format!("--parts-hype-meter-digits-mark は auto・off・小数の桁の番号の範囲（762-767 をカンマで並べる）です: {v}")),
                }
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs() {
        // 名前が重ならない・既定の値が範囲の中（Set::new は既定の色が読めないと止まる）
        let s = defaults();
        let mut names: Vec<&str> = SPECS.iter().map(|x| x.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), SPECS.len());
        for x in SPECS {
            if let Ty::Num(lo, hi, d) = x.ty {
                assert!(lo <= d && d <= hi, "{}", x.name);
            }
        }
        assert_eq!(s.list("rank").len(), 5);
        assert_eq!(s.colors("confetti-colors").len(), 6);
        let h = Hype::from(&s);
        assert_eq!((h.pop_to, h.hold_to, h.meter, h.meter_pos), (2, 1, true, MeterPos::Top));
        // 秒はコマに丸める（0 はなし・0 でなければ最低 1 コマ）
        assert_eq!((secs(0.0), secs(0.01), secs(0.1)), (0.0, 1.0 / FPS, 3.0 / FPS));
        assert!(Hype::upto(0, 1) && !Hype::upto(1, 1) && !Hype::upto(0, 0));
    }

    #[test]
    fn reads_mark_ranges() {
        assert_eq!(mark_ranges("auto").unwrap(), None);
        assert_eq!(mark_ranges("off").unwrap(), Some(vec![]));
        assert_eq!(mark_ranges("762-767,1000").unwrap(), Some(vec![(762, 767), (1000, 1000)]));
        assert!(mark_ranges("9-3").is_err());
        assert!(mark_ranges("x").is_err());
    }
}
