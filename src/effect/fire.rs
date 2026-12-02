//! 崩す族の野火（GDR-ANIM-031）: 一度きり。写真に 1 点から火が付き、燃えやすさのむら・風・飛び火で不規則に燃え広がる。
//! 前線の先は焦げ、前線は燃え、後ろは炭になり、炭が崩れて下のもの（描いた絵か地）が現れる。炎の舌・煙・火の粉を重ねる。
//! 画素ごとに火が届く時刻を 1 度だけ決める（速さの場の最短の時間）ので、どのコマも時刻 t の式で単独に描ける。
//! 値は表から読む `--effect-fire-*`（部品クイズの `--parts-hype-*` と同じ形。GDR-ANIM-028）。

use super::video::Feed;
use super::{draw, rnd, Fx};
use crate::movie::Screen;
use crate::opts::{Set, Spec, Ty};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f64::consts::{PI, TAU};

/// オプションの頭の名前
pub const PREFIX: &str = "--effect-fire-";

/// オプションの表（GDR-ANIM-031 の決定の表と同じ。名前・型と範囲・既定・説明）
pub const SPECS: &[Spec] = &[
    Spec { name: "spread", ty: Ty::NumsOr(3.0, 55.0, "長さから"), help: "段ごとの燃え広がる時間（秒。長いほどゆっくり燃える。--effect-len を付けなければ長さをこれに合わせる）" },
    Spec { name: "hold", ty: Ty::Nums(0.0, 5.0, "1.5"), help: "段ごとの、燃やす絵を見せてから火が付くまでの長さ（秒）" },
    Spec { name: "overlap", ty: Ty::Nums(0.0, 60.0, "0"), help: "段の境ごとに、次の段の火を早める長さ（秒。0 で前の段が燃え尽きて煙も消え、hold だけ見せてから。前の段が燃えている間に次の段が燃え始め、燃え尽きた所から見える）" },
    Spec { name: "fadein", ty: Ty::Num(0.0, 5.0, 1.0), help: "重ねた段の炎・煙・火の粉が現れる長さ（秒。0 ですぐ）" },
    Spec { name: "last", ty: Ty::Choice(&["keep", "burn"], "keep"), help: "--effect-under の最後の絵を残すか（keep）燃やすか（burn。描いた絵か焼け野原が現れる）" },
    Spec { name: "fuel", ty: Ty::Num(0.0, 0.9, 0.6), help: "燃えやすさのむら（0 で丸く広がる）" },
    Spec { name: "patch", ty: Ty::Num(20.0, 400.0, 160.0), help: "むらの大きさ（長い辺 1280 の画面の画素。大きいと太い舌・大きな島）" },
    Spec { name: "bias", ty: Ty::Num(0.0, 0.9, 0.5), help: "風の強さ（--effect-wind の向きの風下へ速く広がる。0 で風なし）" },
    Spec { name: "spots", ty: Ty::Num(0.0, 10.0, 3.0), help: "飛び火の数（整数。前線の先に火が飛ぶ）" },
    Spec { name: "rough", ty: Ty::Num(0.0, 0.5, 0.08), help: "前線のぎざぎざ（秒。0 でなめらか）" },
    Spec { name: "heat", ty: Ty::Num(0.0, 2.0, 0.6), help: "前線の先の焦げ（秒。0 で焦げない）" },
    Spec { name: "burn", ty: Ty::Num(0.1, 3.0, 0.45), help: "燃えている長さ（秒）" },
    Spec { name: "char", ty: Ty::Num(0.0, 5.0, 0.9), help: "炭の長さ（秒）" },
    Spec { name: "fade", ty: Ty::Num(0.1, 3.0, 0.8), help: "炭が崩れて下のものへ移る長さ（秒）" },
    Spec { name: "flame", ty: Ty::Num(0.0, 3.0, 1.0), help: "炎の高さの倍率（1 で長い辺 1280 の画面の 70 画素。0 で炎なし）" },
    Spec { name: "smoke", ty: Ty::Num(0.0, 3.0, 1.0), help: "煙の量の倍率（0 で煙なし）" },
    Spec { name: "sparks", ty: Ty::Num(0.0, 3.0, 1.0), help: "火の粉の量の倍率（--effect-amount と掛ける。0 でなし）" },
    Spec { name: "palette", ty: Ty::Words(&["natural", "blue", "green", "purple", "white", "rainbow"], "natural"), help: "段ごとの炎の色の組（natural は --effect-color の色。rainbow は場所と時刻で色相が回る）" },
    Spec { name: "core-color", ty: Ty::ColorsAuto("auto"), help: "段ごとの炎の芯の色（auto は組から）" },
    Spec { name: "deep-color", ty: Ty::ColorsAuto("auto"), help: "段ごとの炎の終わり（冷めた所）の色（auto は組から）" },
    Spec { name: "cool", ty: Ty::Num(0.0, 1.0, 0.0), help: "遅く燃える所ほど炎が赤く冷める" },
    Spec { name: "tint", ty: Ty::Num(0.0, 1.0, 0.0), help: "炎の色を下に現れる絵の色に寄せる（焼け野原・透明では使わない）" },
    Spec { name: "rise", ty: Ty::Num(40.0, 800.0, 240.0), help: "炎の舌が上へ流れる速さ（長い辺 1280 の画素毎秒）" },
    Spec { name: "tongue-width", ty: Ty::Num(3.0, 40.0, 10.0), help: "炎の舌の幅（画素）" },
    Spec { name: "tongue-len", ty: Ty::Num(10.0, 120.0, 34.0), help: "炎の舌の縦の波の長さ（画素）" },
    Spec { name: "smoke-life", ty: Ty::Num(0.5, 6.0, 2.8), help: "煙の寿命（秒）" },
    Spec { name: "spark-life", ty: Ty::Num(0.5, 6.0, 3.0), help: "火の粉の寿命の上限（秒）" },
    Spec { name: "flicker", ty: Ty::Num(0.0, 1.0, 0.15), help: "炎のちらつき（明るさの揺れ。0 で揺れない）" },
    Spec { name: "gust", ty: Ty::Num(0.0, 1.0, 0.0), help: "突風（炎の傾き・煙・火の粉が時刻で横に揺れる）" },
    Spec { name: "gust-period", ty: Ty::Num(0.5, 10.0, 3.0), help: "突風の周期の目安（秒）" },
    Spec { name: "glow", ty: Ty::Num(0.0, 2.0, 0.6), help: "照り返し（燃えていない絵を炎の色で照らす。0 でなし）" },
    Spec { name: "reach", ty: Ty::Num(10.0, 300.0, 80.0), help: "照り返し・光のにじみ・陽炎の届く半径（長い辺 1280 の画素）" },
    Spec { name: "bloom", ty: Ty::Num(0.0, 2.0, 0.3), help: "炎のまわりの光のにじみ（0 でなし）" },
    Spec { name: "haze", ty: Ty::Num(0.0, 2.0, 0.5), help: "陽炎（炎の上の絵が揺れる。0 でなし）" },
    Spec { name: "haze-len", ty: Ty::Num(10.0, 200.0, 40.0), help: "陽炎の縦の波長（画素）" },
    Spec { name: "haze-speed", ty: Ty::Num(0.0, 600.0, 120.0), help: "陽炎の波が上へ流れる速さ（画素毎秒）" },
    Spec { name: "ignite", ty: Ty::Num(0.0, 2.0, 1.0), help: "火が付く瞬間の光（飛び火にも小さく。0 でなし）" },
    Spec { name: "ignite-len", ty: Ty::Num(0.1, 3.0, 0.6), help: "火が付く瞬間の光の長さ（秒）" },
    Spec { name: "ignite-radius", ty: Ty::Num(20.0, 600.0, 160.0), help: "火が付く瞬間の光の円の半径（画素）" },
    Spec { name: "ignite-shake", ty: Ty::Num(0.0, 20.0, 0.0), help: "火が付く瞬間の画面の揺れ（画素。0 でなし）" },
    Spec { name: "ash", ty: Ty::Num(0.0, 3.0, 1.0), help: "燃え尽きた所から舞い上がる灰の量（0 でなし）" },
    Spec { name: "ash-life", ty: Ty::Num(0.5, 4.0, 2.5), help: "灰の寿命（秒）" },
    Spec { name: "ash-color", ty: Ty::Color("8a8580"), help: "灰の色" },
    Spec { name: "ash-size", ty: Ty::Num(1.0, 8.0, 3.0), help: "灰の薄片の大きさ（画素）" },
    Spec { name: "ash-rise", ty: Ty::Num(5.0, 150.0, 40.0), help: "灰の上がる速さ（画素毎秒）" },
    Spec { name: "style", ty: Ty::Choice(&["forest", "paper"], "forest"), help: "燃え方の型（forest は野火。paper は紙が燃える: 書かなかった値の既定を紙の組にする）" },
    Spec { name: "scorch", ty: Ty::Num(0.0, 1.0, 0.4), help: "前線の先の焦げの濃さ" },
    Spec { name: "scorch-color", ty: Ty::Color("462610"), help: "焦げの色" },
    Spec { name: "sound", ty: Ty::Choice(&["none", "synth"], "none"), help: "燃える音を作るか（synth はパチパチ・ゴー・火が付く音。MP4 に入れる）" },
    Spec { name: "sound-volume", ty: Ty::Num(0.0, 2.0, 1.0), help: "燃える音の大きさ" },
    Spec { name: "crackle", ty: Ty::Num(0.0, 3.0, 1.0), help: "パチパチの多さ" },
    Spec { name: "roar", ty: Ty::Num(0.0, 3.0, 1.0), help: "ゴーの大きさ" },
    Spec { name: "roar-tone", ty: Ty::Num(40.0, 600.0, 140.0), help: "ゴーの高さ（Hz）" },
    Spec { name: "ignite-sound", ty: Ty::Num(0.0, 2.0, 1.0), help: "火が付く音の大きさ" },
    Spec { name: "cues", ty: Ty::Choice(&["off", "on"], "off"), help: "合図の表（{動画の名前}.cues.txt。火・飛び火・いちばん燃えている時刻・段の終わり）を書くか" },
    Spec { name: "char-color", ty: Ty::Color("1a1412"), help: "炭の色" },
    Spec { name: "smoke-color", ty: Ty::Color("4a4542"), help: "煙の色" },
    Spec { name: "ground", ty: Ty::Color("0f0d0c"), help: "wildfire-away の焼け野原の色（透明で書くときは使わない）" },
];

/// 紙が燃える型（`--effect-fire-style paper`）の既定の組（GDR-ANIM-035）: 書かなかった値だけをこの値にする
pub const PAPER: &[(&str, &str)] = &[
    ("heat", "1.4"),
    ("scorch", "0.85"),
    ("scorch-color", "5a3212"),
    ("burn", "0.3"),
    ("char", "0.35"),
    ("fade", "0.2"),
    ("char-color", "1e140c"),
    ("flame", "0.3"),
    ("smoke", "0.35"),
    ("sparks", "0.6"),
    ("ash", "1.6"),
    ("fuel", "0.35"),
    ("patch", "90"),
    ("spots", "0"),
    ("rough", "0.05"),
    ("glow", "0.4"),
    ("bloom", "0.15"),
    ("haze", "0.2"),
    ("crackle", "1.6"),
    ("roar", "0.5"),
    ("roar-tone", "260"),
];

/// 既定の値の表
pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 火の粉が前線から出るまでの遅れの上限（秒）
const SPARK_LAG: f64 = 0.3;
/// 冷めた炎の寄せる先（熾火の色）と寄せる量の上限（GDR-ANIM-033）
const COOL_TO: [f64; 3] = [180.0, 40.0, 15.0];
const COOL_MAX: f64 = 0.8;
/// 突風の正弦（周期の比・振幅）
const GUSTS: [(f64, f64); 3] = [(1.0, 0.5), (0.61, 0.3), (0.37, 0.2)];
/// 火の粉の割合（画素の。量 1 で）
const SPARK_RATE: f64 = 0.0015;
/// 炎の高さ（1280 の画面の画素。倍率 1 で）
const FLAME_H: f64 = 70.0;
/// 終わりの最短（秒）と、広がる時間の最短（秒）
const END_MIN: f64 = 4.0;
pub const SPREAD_MIN: f64 = 3.0;

/// 表の値
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// 燃え広がる時間（付けたとき。秒）。段に分けたときはその段の値
    pub spread_set: Option<f64>,
    /// 火が付く時刻（秒）。段に分けたときはその段の火の時刻
    pub hold: f64,
    /// 段ごとの見せる長さ・燃え広がる時間（GDR-ANIM-032。足りない段は最後の値）
    pub holds: Vec<f64>,
    pub spreads: Vec<f64>,
    /// 段の境ごとに次の段の火を早める長さ（秒。足りない境は最後の値）と、重ねた段の炎・煙・火の粉が現れる長さ（秒）
    pub overlaps: Vec<f64>,
    pub fadein: f64,
    /// 最後の絵も燃やすか
    pub burn_last: bool,
    pub fuel: f64,
    pub patch: f64,
    pub bias: f64,
    pub spots: usize,
    pub rough: f64,
    pub heat: f64,
    pub burn: f64,
    pub char_: f64,
    pub fade: f64,
    pub flame: f64,
    pub smoke: f64,
    pub sparks: f64,
    pub char_color: [f64; 3],
    pub smoke_color: [f64; 3],
    pub ground: [f64; 3],
    /// 焦げの濃さと色・紙の型か（GDR-ANIM-035）
    pub scorch: f64,
    pub scorch_color: [f64; 3],
    pub paper: bool,
    /// 炎の色（段ごと。GDR-ANIM-033）
    pub palettes: Vec<String>,
    pub cores: Vec<Option<[f64; 3]>>,
    pub deeps: Vec<Option<[f64; 3]>>,
    pub cool: f64,
    pub tint: f64,
    /// 炎の動き
    pub rise: f64,
    pub tongue_w: f64,
    pub tongue_l: f64,
    pub smoke_life: f64,
    pub spark_life: f64,
    pub flicker: f64,
    pub gust: f64,
    pub gust_period: f64,
    /// まわりへの効き（GDR-ANIM-034）
    pub glow: f64,
    pub reach: f64,
    pub bloom: f64,
    pub haze: f64,
    pub haze_len: f64,
    pub haze_speed: f64,
    pub ignite: f64,
    pub ignite_len: f64,
    pub ignite_radius: f64,
    pub ignite_shake: f64,
    pub ash: f64,
    pub ash_life: f64,
    pub ash_color: [f64; 3],
    pub ash_size: f64,
    pub ash_rise: f64,
    /// 燃える音（GDR-IO-023）
    pub sound: bool,
    pub sound_cfg: super::fire_sound::SoundCfg,
    pub cues: bool,
    /// 段の番号（0 から。段ごとの色を選ぶ）
    pub index: usize,
}

/// 炎の 3 色（芯・炎・終わり）と、色相が回るか
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pal {
    pub core: [f64; 3],
    pub flame: [f64; 3],
    pub deep: [f64; 3],
    pub rainbow: bool,
}

/// 芯: 明るい成分ほど白へ寄せる（橙なら黄の芯。色の向きを保つ）
fn core_of(flame: [f64; 3]) -> [f64; 3] {
    let mx = flame.iter().cloned().fold(1.0, f64::max);
    flame.map(|c| c + (255.0 - c) * 0.55 * c / mx)
}

fn hsv(h: f64, s: f64, v: f64) -> [f64; 3] {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let f = h6 - h6.floor();
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let c = match h6 as usize {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    };
    c.map(|x| x * 255.0)
}

impl Default for Params {
    fn default() -> Params {
        Params::from(&defaults())
    }
}

impl Params {
    pub fn from(s: &Set) -> Params {
        // 型: 書かなかった値を型の組にする（ここ 1 か所。表の読み方で読む。GDR-ANIM-035）
        let paper;
        let s = if s.str("style") == "paper" {
            let mut t = s.clone();
            for &(k, v) in PAPER.iter().filter(|(k, _)| !s.is_given(k)) {
                t.take(&format!("{PREFIX}{k}"), &mut std::iter::once(v.to_string())).expect("紙の組の値");
            }
            paper = t;
            &paper
        } else {
            s
        };
        let (holds, spreads) = (s.nums("hold"), s.nums("spread"));
        Params {
            spread_set: spreads.first().copied(),
            hold: holds[0],
            holds,
            spreads,
            overlaps: s.nums("overlap"),
            fadein: s.num("fadein"),
            burn_last: s.str("last") == "burn",
            fuel: s.num("fuel"),
            patch: s.num("patch"),
            bias: s.num("bias"),
            spots: s.num("spots").round() as usize,
            rough: s.num("rough"),
            heat: s.num("heat"),
            burn: s.num("burn"),
            char_: s.num("char"),
            fade: s.num("fade"),
            flame: s.num("flame"),
            smoke: s.num("smoke"),
            sparks: s.num("sparks"),
            char_color: s.color("char-color"),
            smoke_color: s.color("smoke-color"),
            ground: s.color("ground"),
            scorch: s.num("scorch"),
            scorch_color: s.color("scorch-color"),
            paper: s.str("style") == "paper",
            palettes: s.words("palette"),
            cores: s.colors_auto("core-color"),
            deeps: s.colors_auto("deep-color"),
            cool: s.num("cool"),
            tint: s.num("tint"),
            rise: s.num("rise"),
            tongue_w: s.num("tongue-width"),
            tongue_l: s.num("tongue-len"),
            smoke_life: s.num("smoke-life"),
            spark_life: s.num("spark-life"),
            flicker: s.num("flicker"),
            gust: s.num("gust"),
            gust_period: s.num("gust-period"),
            glow: s.num("glow"),
            reach: s.num("reach"),
            bloom: s.num("bloom"),
            haze: s.num("haze"),
            haze_len: s.num("haze-len"),
            haze_speed: s.num("haze-speed"),
            ignite: s.num("ignite"),
            ignite_len: s.num("ignite-len"),
            ignite_radius: s.num("ignite-radius"),
            ignite_shake: s.num("ignite-shake"),
            ash: s.num("ash"),
            ash_life: s.num("ash-life"),
            ash_color: s.color("ash-color"),
            ash_size: s.num("ash-size"),
            ash_rise: s.num("ash-rise"),
            sound: s.str("sound") == "synth",
            sound_cfg: super::fire_sound::SoundCfg { volume: s.num("sound-volume"), crackle: s.num("crackle"), roar: s.num("roar"), roar_tone: s.num("roar-tone"), ignite: s.num("ignite-sound") },
            cues: s.str("cues") == "on",
            index: 0,
        }
    }

    /// 終わりの長さ E（秒）: 最後に火が届いた画素が下のものになり、煙・火の粉も消えるまで（既定でちょうど 4 秒）
    pub fn end(&self) -> f64 {
        let mut e = END_MIN.max(self.burn + self.char_ + self.fade + 0.5);
        if self.smoke > 0.0 {
            e = e.max(self.burn + self.smoke_life + 0.5);
        }
        if self.sparks > 0.0 {
            e = e.max(SPARK_LAG + self.spark_life + 0.5);
        }
        if self.ash > 0.0 {
            e = e.max(self.burn + 0.5 * self.char_ + self.ash_life + 0.5);
        }
        e
    }

    /// 広がる時間 S（秒。付けた値か、長さ total から）
    pub fn spread(&self, total: f64) -> f64 {
        self.spread_set.unwrap_or(total - self.hold - self.end())
    }

    /// 段の表（GDR-ANIM-032）: n 段の、段ごとの (火が付く時刻・燃え広がる時間) と動画の長さ（秒）。given は `--effect-len`。
    /// 段は [見せる hold_k][燃え広がる S_k][終わり E] を順に並べる。S を書いたら長さを合わせ（`--effect-len` があれば足りるか確かめ）、
    /// 書かなければ長さ（なければ 15 × 段の数）から S をどの段も同じに割る。長さを合わせるときの上限は 180 秒
    pub fn plan(&self, n: usize, given: Option<f64>) -> Result<(Vec<(f64, f64)>, f64), String> {
        let at = |v: &[f64], k: usize| v[k.min(v.len() - 1)];
        let e = self.end();
        let holds: Vec<f64> = (0..n).map(|k| at(&self.holds, k)).collect();
        let hsum: f64 = holds.iter().sum();
        // 段の境 k（段 k と k + 1 の間）で次の火を早める長さ（GDR-ANIM-032 の追記）
        let ovs: Vec<f64> = (0..n.saturating_sub(1)).map(|k| at(&self.overlaps, k)).collect();
        let osum: f64 = ovs.iter().sum();
        let (spreads, len) = if self.spreads.is_empty() {
            let l = given.unwrap_or(15.0 * n as f64);
            let s = (l - hsum - n as f64 * e + osum) / n as f64;
            if s < SPREAD_MIN {
                let need = hsum + n as f64 * (e + SPREAD_MIN);
                return Err(format!(
                    "野火の広がる時間が足りません（長さ {l} 秒 − 見せる {hsum} 秒 − 終わり {e} 秒 × {n} 段 を {n} 段で割ると 3 秒より短い）。--effect-len を {} 秒以上にするか、--effect-fire-spread で段ごとの時間を書くか、--effect-fire-hold・burn・char・fade を短く",
                    (need * 10.0).ceil() / 10.0
                ));
            }
            (vec![s; n], l)
        } else {
            let sp: Vec<f64> = (0..n).map(|k| at(&self.spreads, k)).collect();
            let need = ((hsum + sp.iter().sum::<f64>() + n as f64 * e - osum) * 30.0).ceil() / 30.0;
            match given {
                None if need > 180.0 => return Err(format!("野火の長さが 180 秒を超えます（見せる {hsum} 秒 + 燃え広がる {} 秒 + 終わり {e} 秒 × {n} 段 = {need:.1} 秒）。--effect-fire-spread を短く", sp.iter().sum::<f64>())),
                None => (sp, need.max(10.0)),
                Some(l) if l + 1e-9 < need => {
                    return Err(format!("野火の長さが足りません（見せる {hsum} 秒 + 燃え広がる {} 秒 + 終わり {e} 秒 × {n} 段 = {need:.2} 秒 > --effect-len {l}）。--effect-len を延ばすか、--effect-len を付けずに長さを合わせる", sp.iter().sum::<f64>()));
                }
                Some(l) => (sp, l),
            }
        };
        let mut cum = 0.0;
        let mut out: Vec<(f64, f64)> = Vec::with_capacity(n);
        for k in 0..n {
            let start = cum + holds[k] - if k > 0 { ovs[k - 1] } else { 0.0 };
            if k > 0 && start < out[k - 1].0 + 1.0 {
                return Err(format!(
                    "--effect-fire-overlap が長すぎます（段 {} の火 {start:.1} 秒が、段 {k} の火 {:.1} 秒から 1 秒も後にならない）。段の境 {k} の値を {:.1} 秒以下に",
                    k + 1,
                    out[k - 1].0,
                    ovs[k - 1] - (out[k - 1].0 + 1.0 - start)
                ));
            }
            out.push((start, spreads[k]));
            cum = start + spreads[k] + e;
        }
        Ok((out, len))
    }

    /// 段の値（火が付く時刻 start・燃え広がる時間 spread を入れた写し）
    pub fn stage(&self, start: f64, spread: f64) -> Params {
        Params { hold: start, spread_set: Some(spread), ..self.clone() }
    }

    /// 段の番号 k を入れた写し（段ごとの色を選ぶ）
    pub fn nth(mut self, k: usize) -> Params {
        self.index = k;
        self
    }

    /// 段の色の組の名前
    pub fn palette(&self) -> &str {
        &self.palettes[self.index.min(self.palettes.len() - 1)]
    }

    /// 段の炎の 3 色（GDR-ANIM-033）。natural は炎を natural（`--effect-color` の段の色）にし、芯・終わりは式で。芯・終わりの直接の指定が優先する
    pub fn colors(&self, natural: [f64; 3]) -> Pal {
        let pick = |v: &[Option<[f64; 3]>]| v[self.index.min(v.len() - 1)];
        let (core, flame, deep) = match self.palette() {
            "blue" => ([232.0, 244.0, 255.0], [60.0, 140.0, 255.0], [28.0, 44.0, 144.0]),
            "green" => ([234.0, 255.0, 216.0], [60.0, 224.0, 112.0], [12.0, 90.0, 40.0]),
            "purple" => ([246.0, 220.0, 255.0], [176.0, 80.0, 255.0], [70.0, 16.0, 128.0]),
            "white" => ([255.0, 255.0, 255.0], [255.0, 240.0, 216.0], [224.0, 122.0, 40.0]),
            "rainbow" => ([255.0; 3], [255.0, 0.0, 0.0], [115.0, 0.0, 0.0]),
            _ => (core_of(natural), natural, natural.map(|c| c * 0.45)),
        };
        Pal { core: pick(&self.cores).unwrap_or(core), flame, deep: pick(&self.deeps).unwrap_or(deep), rainbow: self.palette() == "rainbow" }
    }

    /// 突風の傾きの足し分 g(t) と、その積分 G(t)（正弦の和。phase は段で共通の位相）
    fn gust_at(&self, t: f64, phase: f64) -> (f64, f64) {
        if self.gust <= 0.0 {
            return (0.0, 0.0);
        }
        let (mut g, mut big) = (0.0, 0.0);
        for (j, &(r, a)) in GUSTS.iter().enumerate() {
            let w = TAU / (self.gust_period * r);
            let ph = phase * (j as f64 + 1.0) * 2.3;
            g += a * (w * t + ph).sin();
            big += -a * (w * t + ph).cos() / w;
        }
        (self.gust * 0.8 * g, self.gust * 0.8 * big)
    }
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn mix(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

/// 場所で決まる値のノイズ（0〜1）。波の長さ l（画素）の格子の乱数をなめらかに補う
fn value_noise(x: f64, y: f64, l: f64, seed: u64, k: u64) -> f64 {
    let (fx, fy) = (x / l, y / l);
    let (ix, iy) = (fx.floor(), fy.floor());
    let (tx, ty) = (smooth(fx - ix), smooth(fy - iy));
    let at = |dx: f64, dy: f64| {
        let (a, b) = ((ix + dx) as i64, (iy + dy) as i64);
        rnd(seed, ((a as u64) << 32) ^ (b as u64 & 0xffff_ffff), k)
    };
    let top = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * tx;
    let bot = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * tx;
    top + (bot - top) * ty
}

/// 燃えやすさのゆらぎ（0〜1）: 3 段（波の長さ l・l/2・l/4、重み 1・1/2・1/4）を重ね、真ん中から広げる
fn fuel_noise(x: f64, y: f64, l: f64, seed: u64) -> f64 {
    let v = (value_noise(x, y, l, seed, 511) + 0.5 * value_noise(x, y, l / 2.0, seed, 512) + 0.25 * value_noise(x, y, l / 4.0, seed, 513)) / 1.75;
    (0.5 + (v - 0.5) * 2.2).clamp(0.0, 1.0)
}

/// 最短の時間の山の 1 つ（時刻の小さい順に出す）
#[derive(PartialEq)]
struct Item(f64, usize);
impl Eq for Item {}
impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// 16 方向（8 方向と桂馬の向き。GDR-ANIM-031 レビュー A-6）
const DIRS: [(i64, i64); 16] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1), (1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)];

/// 火が届く時刻の表（升と画素）。升の値はテストで見る
#[cfg_attr(not(test), allow(dead_code))]
pub struct Front {
    pub w: usize,
    pub h: usize,
    /// 升の大きさ（画素）と数
    cs: usize,
    nx: usize,
    ny: usize,
    /// 升の時刻（秒）
    pub cell: Vec<f64>,
    /// 画素の時刻（秒）
    pub tc: Vec<f64>,
    /// 実際の飛び火の数
    pub spots: usize,
    /// 伸び縮みの掛け率（生の時刻 → 秒）
    pub scale: f64,
    /// 火が付いた所と時刻（画素の座標・秒・本火か。ほかの火に先に飲まれた飛び火は入れない。GDR-ANIM-034）
    pub ignitions: Vec<(f64, f64, f64, bool)>,
}

impl Front {
    /// w×h の絵。g は火の付く所（絵の座標）・wind は風の向き（度）・total は動画の長さ（秒）
    pub fn new(w: usize, h: usize, g: (f64, f64), wind: f64, p: &Params, seed: u64, total: f64) -> Front {
        let u = w.max(h) as f64 / 1280.0;
        let cs = ((4.0 * u).round() as usize).max(1);
        let (nx, ny) = (w.div_ceil(cs).max(1), h.div_ceil(cs).max(1));
        let n = nx * ny;
        let center = |i: usize| (((i % nx) as f64 + 0.5) * cs as f64, ((i / nx) as f64 + 0.5) * cs as f64);
        // 升ごとの燃えやすさ
        let speed: Vec<f64> = (0..n)
            .map(|i| {
                let (x, y) = center(i);
                1.0 + p.fuel * (fuel_noise(x, y, p.patch * u, seed) - 0.5) * 2.0
            })
            .collect();
        let th = wind.to_radians();
        let wd = (th.cos(), -th.sin());
        // 辺ごとの風の寄与（16 方向）
        let wf: Vec<f64> = DIRS
            .iter()
            .map(|&(dx, dy)| {
                let l = ((dx * dx + dy * dy) as f64).sqrt();
                1.0 + p.bias * (dx as f64 * wd.0 + dy as f64 * wd.1) / l
            })
            .collect();
        let dijkstra = |src: &[(usize, f64)]| -> Vec<f64> {
            let mut t = vec![f64::INFINITY; n];
            let mut heap = BinaryHeap::new();
            for &(i, t0) in src {
                if t0 < t[i] {
                    t[i] = t0;
                    heap.push(Item(t0, i));
                }
            }
            while let Some(Item(ti, i)) = heap.pop() {
                if ti > t[i] {
                    continue;
                }
                let (x, y) = ((i % nx) as i64, (i / nx) as i64);
                for (k, &(dx, dy)) in DIRS.iter().enumerate() {
                    let (x2, y2) = (x + dx, y + dy);
                    if x2 < 0 || y2 < 0 || x2 >= nx as i64 || y2 >= ny as i64 {
                        continue;
                    }
                    let j = y2 as usize * nx + x2 as usize;
                    let l = ((dx * dx + dy * dy) as f64).sqrt();
                    let tj = ti + l / (0.5 * (speed[i] + speed[j]) * wf[k]);
                    if tj < t[j] {
                        t[j] = tj;
                        heap.push(Item(tj, j));
                    }
                }
            }
            t
        };
        let gx = (g.0 / cs as f64).floor().clamp(0.0, (nx - 1) as f64) as usize;
        let gy = (g.1 / cs as f64).floor().clamp(0.0, (ny - 1) as f64) as usize;
        let g0 = gy * nx + gx;
        let main = dijkstra(&[(g0, 0.0)]);
        // 飛び火: 本火だけの表から、風下で遅く届く升を選ぶ（飛び火どうしは長い辺の 15% 以上離す）。時刻は本火の 0.55 倍
        let tmax = main.iter().cloned().fold(0.0, f64::max);
        let (cx0, cy0) = center(g0);
        let far = 0.15 * w.max(h) as f64;
        let mut picked: Vec<usize> = Vec::new();
        for downwind in [true, false] {
            if picked.len() >= p.spots || tmax <= 0.0 {
                break;
            }
            let mut cand: Vec<usize> = (0..n)
                .filter(|&i| {
                    let (x, y) = center(i);
                    let down = (x - cx0) * wd.0 + (y - cy0) * wd.1 > 0.0;
                    (!downwind || down) && (0.5 * tmax..=0.9 * tmax).contains(&main[i])
                })
                .collect();
            cand.sort_by(|&a, &b| rnd(seed, a as u64, 521).total_cmp(&rnd(seed, b as u64, 521)));
            for i in cand {
                if picked.len() >= p.spots {
                    break;
                }
                let (x, y) = center(i);
                if picked.iter().all(|&j| {
                    let (a, b) = center(j);
                    (x - a).hypot(y - b) >= far
                }) && (x - cx0).hypot(y - cy0) >= far
                {
                    picked.push(i);
                }
            }
        }
        let raw = if picked.is_empty() {
            main.clone()
        } else {
            let mut src = vec![(g0, 0.0)];
            src.extend(picked.iter().map(|&i| (i, 0.55 * main[i])));
            dijkstra(&src)
        };
        // 一律に伸び縮み: いちばん遅い升が S − rough 秒、火の付く所が hold 秒
        let m = raw.iter().cloned().fold(0.0, f64::max);
        let s = (p.spread(total) - p.rough).max(0.0);
        let k = if m > 0.0 { s / m } else { 0.0 };
        let cell: Vec<f64> = raw.iter().map(|&t| p.hold + t * k).collect();
        let mut ignitions = vec![(center(g0).0, center(g0).1, p.hold, true)];
        for &i in &picked {
            if raw[i] >= 0.55 * main[i] - 1e-12 {
                ignitions.push((center(i).0, center(i).1, cell[i], false));
            }
        }
        // 画素へ双 1 次で補い、遅い側へぎざぎざを足す
        let mut tc = Vec::with_capacity(w * h);
        for y in 0..h {
            let fy = ((y as f64 + 0.5) / cs as f64 - 0.5).clamp(0.0, (ny - 1) as f64);
            let (y0, ty) = (fy.floor() as usize, fy - fy.floor());
            let y1 = (y0 + 1).min(ny - 1);
            for x in 0..w {
                let fx = ((x as f64 + 0.5) / cs as f64 - 0.5).clamp(0.0, (nx - 1) as f64);
                let (x0, tx) = (fx.floor() as usize, fx - fx.floor());
                let x1 = (x0 + 1).min(nx - 1);
                let a = cell[y0 * nx + x0] + (cell[y0 * nx + x1] - cell[y0 * nx + x0]) * tx;
                let b = cell[y1 * nx + x0] + (cell[y1 * nx + x1] - cell[y1 * nx + x0]) * tx;
                tc.push(a + (b - a) * ty + p.rough * rnd(seed, (y * w + x) as u64, 503));
            }
        }
        Front { w, h, cs, nx, ny, cell, tc, spots: picked.len(), scale: k, ignitions }
    }

    /// 絵の座標 (x, y) の時刻（秒。はみ出しは端の画素）
    pub fn time_at(&self, x: f64, y: f64) -> f64 {
        let (i, j) = ((x.max(0.0) as usize).min(self.w - 1), (y.max(0.0) as usize).min(self.h - 1));
        self.tc[j * self.w + i]
    }

    /// 升の数（テスト用）
    #[cfg(test)]
    fn cells(&self) -> (usize, usize, usize) {
        (self.cs, self.nx, self.ny)
    }
}

/// 炎の舌の根元（絵の座標・時刻・乱数）
struct Site {
    x: f64,
    y: f64,
    t: f64,
    r: f64,
}

pub struct Wildfire<'a> {
    front: &'a Front,
    photo: &'a [f64],
    /// 下に現れるもの（描いた絵か地。photo と同じ大きさ）
    under: Vec<f64>,
    scr: Screen,
    p: Params,
    /// 炎の 3 色（段の組。GDR-ANIM-033）
    pal: Pal,
    /// 画素ごとに色を変えるか（rainbow・cool・tint）
    varied: bool,
    /// 突風の位相（段で共通）
    gust_phase: f64,
    /// 風の向き（単位の向き。画面の座標）
    wd: (f64, f64),
    u: f64,
    seed: u64,
    /// 煙・火の粉（始まる時刻の順）
    puffs: Vec<Site>,
    sparks: Vec<Site>,
    /// 灰（始まる時刻の順。GDR-ANIM-034）
    ashes: Vec<Site>,
    /// 余白をこの色で埋める（透明で書くとき）
    margin: Option<[f64; 3]>,
    /// 前の段に重ねたとき、炎・煙・火の粉が火の時刻からこの長さ（秒）で現れる
    fade_in: Option<f64>,
}

impl<'a> Wildfire<'a> {
    /// photo・under は front と同じ w×h。flame は natural の炎の色（段の `--effect-color`）・wind は風の向き（度）・amount は火の粉の量
    #[allow(clippy::too_many_arguments)]
    pub fn new(front: &'a Front, photo: &'a [f64], under: Vec<f64>, scr: Screen, p: &Params, flame: [f64; 3], wind: f64, amount: f64, seed: u64) -> Wildfire<'a> {
        let (w, h) = (front.w, front.h);
        let u = w.max(h) as f64 / 1280.0;
        let th = wind.to_radians();
        let pal = p.colors(flame);
        let varied = pal.rainbow || p.cool > 0.0 || p.tint > 0.0;
        // 突風の位相: 段で共通（段 k の種は --seed + k）
        let gust_phase = TAU * rnd(seed.wrapping_sub(p.index as u64), 0, 671);
        // 間隔 step 画素ごとに 1 つ（升の中でずらす）。時刻は根元の画素の時刻
        let sites = |step: f64, k: u64| -> Vec<Site> {
            let step = (step * u).max(1.0);
            let (mx, my) = ((w as f64 / step).ceil() as usize, (h as f64 / step).ceil() as usize);
            let mut v = Vec::with_capacity(mx * my);
            for j in 0..my {
                for i in 0..mx {
                    let id = (j * mx + i) as u64;
                    let x = ((i as f64 + rnd(seed, id, k)) * step).min(w as f64 - 0.5);
                    let y = ((j as f64 + rnd(seed, id, k + 1)) * step).min(h as f64 - 0.5);
                    v.push(Site { x, y, t: front.time_at(x, y), r: rnd(seed, id, k + 2) });
                }
            }
            v
        };
        // 煙: 燃え終わる少し前から上がる（量は 1 升に floor(smoke) か + 1 つ）
        let mut puffs = Vec::new();
        if p.smoke > 0.0 {
            for (n, s) in sites(24.0, 611).into_iter().enumerate() {
                let m = p.smoke.floor() as usize + (rnd(seed, n as u64, 614) < p.smoke.fract()) as usize;
                for q in 0..m {
                    let r = rnd(seed, (n * 4 + q) as u64, 615);
                    puffs.push(Site { x: s.x, y: s.y, t: s.t + p.burn * (0.6 + 0.4 * r), r: rnd(seed, (n * 4 + q) as u64, 616) });
                }
            }
        }
        // 火の粉: 画素の 0.15% × 量。前線から 0〜0.3 秒で離れる
        let keep = (SPARK_RATE * p.sparks * amount).min(1.0);
        let mut sparks: Vec<Site> = if keep > 0.0 {
            (0..w * h)
                .filter(|&i| rnd(seed, i as u64, 621) < keep)
                .map(|i| Site { x: (i % w) as f64 + 0.5, y: (i / w) as f64 + 0.5, t: front.tc[i] + SPARK_LAG * rnd(seed, i as u64, 622), r: rnd(seed, i as u64, 623) })
                .collect()
        } else {
            Vec::new()
        };
        // 灰: 煙と同じ作りで升 30 画素。炭になって char の半分が過ぎた時刻に離れる
        let mut ashes = Vec::new();
        if p.ash > 0.0 {
            for (n, s) in sites(30.0, 631).into_iter().enumerate() {
                let m = p.ash.floor() as usize + (rnd(seed, n as u64, 634) < p.ash.fract()) as usize;
                for q in 0..m {
                    ashes.push(Site { x: s.x, y: s.y, t: s.t + p.burn + 0.5 * p.char_, r: rnd(seed, (n * 4 + q) as u64, 636) });
                }
            }
        }
        for v in [&mut puffs, &mut sparks, &mut ashes] {
            v.sort_by(|a, b| a.t.total_cmp(&b.t));
        }
        Wildfire { front, photo, under, scr, p: p.clone(), pal, varied, gust_phase, wd: (th.cos(), -th.sin()), u, seed, puffs, sparks, ashes, margin: None, fade_in: None }
    }

    /// 余白を色 c で埋める（透明で書くとき。GDR-ANIM-024）
    pub fn with_margin(mut self, c: [f64; 3]) -> Self {
        self.margin = Some(c);
        self
    }

    /// 炎・煙・火の粉の濃さの倍率（前の段に重ねたとき、火から fade_in 秒で 0 → 1）
    fn presence(&self, t: f64) -> f64 {
        match self.fade_in {
            Some(d) if d > 0.0 => smooth((t - self.p.hold) / d),
            _ => 1.0,
        }
    }

    /// 画素 i（絵の座標 x, y）の炎の 3 色（芯・炎・終わり）: 段の組 → rainbow → cool → tint（GDR-ANIM-033）
    /// tu は tint が読む下の層の絵（GDR-ANIM-036。重ねる前の層のその時刻のコマ）
    fn pal_at(&self, tu: &[f64], i: usize, x: f64, y: f64, t: f64) -> [[f64; 3]; 3] {
        let pl = &self.pal;
        if !self.varied {
            return [pl.core, pl.flame, pl.deep];
        }
        let p = &self.p;
        let mut c = [pl.core, pl.flame, pl.deep];
        if pl.rainbow {
            let (w, h) = (self.front.w as f64, self.front.h as f64);
            let f = hsv(0.6 * x / w + 0.4 * y / h + 0.12 * t, 0.85, 1.0);
            c[1] = f;
            c[2] = f.map(|v| v * 0.45);
        }
        if p.cool > 0.0 {
            let sp = p.spread_set.unwrap_or(1.0).max(1e-6);
            let k = p.cool * COOL_MAX * ((self.front.tc[i] - p.hold) / sp).clamp(0.0, 1.0);
            c = c.map(|v| mix(v, COOL_TO, k));
        }
        if p.tint > 0.0 {
            let o = i * 3;
            let u = [tu[o], tu[o + 1], tu[o + 2]];
            let l = u.iter().cloned().fold(0.0, f64::max);
            if l >= 1.0 {
                let amt = p.tint * (l / 128.0).min(1.0);
                c = c.map(|v| {
                    let m = v.iter().cloned().fold(0.0, f64::max);
                    mix(v, u.map(|q| q * m / l), amt)
                });
            }
        }
        c
    }

    /// ちらつき: 熱に掛ける 1 ± flicker（場所はゆっくり・時刻は速く変わる）
    fn flicker(&self, x: f64, y: f64, t: f64) -> f64 {
        if self.p.flicker <= 0.0 {
            return 1.0;
        }
        let n = value_noise(x + 1300.0 * t * self.u, y + 900.0 * t * self.u, 220.0 * self.u, self.seed, 681);
        1.0 + self.p.flicker * (2.0 * n - 1.0)
    }

    /// 画素 i（絵の座標 x, y）の時刻 t の色。under は下に現れるもの（photo と同じ大きさ）
    #[cfg(test)]
    fn at(&self, under: &[f64], i: usize, x: usize, y: usize, t: f64) -> [f64; 3] {
        self.at_with(self.photo, under, &self.under, i, x, y, t)
    }

    /// photo は燃やす側の絵・under は現れるもの・tu は tint が読む絵（動画の層ではその時刻のコマ。GDR-ANIM-036）
    #[allow(clippy::too_many_arguments)]
    fn at_with(&self, photo: &[f64], under: &[f64], tu: &[f64], i: usize, x: usize, y: usize, t: f64) -> [f64; 3] {
        let p = &self.p;
        let a = t - self.front.tc[i];
        let o = i * 3;
        let photo = [photo[o], photo[o + 1], photo[o + 2]];
        if a <= 0.0 {
            // 焦げ: 火が付いてから heat 秒かけて前線の先へ広がる
            let hw = p.heat.min(t - p.hold);
            if hw > 0.0 && -a < hw {
                let s = 1.0 - -a / hw;
                let r = p.scorch / 0.4;
                return mix(photo.map(|c| c * (1.0 - 0.3 * r * s)), p.scorch_color, p.scorch * s * s);
            }
            return photo;
        }
        let under = [under[o], under[o + 1], under[o + 2]];
        if a < p.burn {
            // 燃える: 芯 → 炎 → 終わりの色。ちらつく
            // 揺らめき: 上へ流れる 2 段のノイズ（0〜1）。熱い所は芯の色へ、冷めた所は終わりの色へ
            let (xs, ys) = (x as f64, y as f64);
            let rs = p.rise / 240.0;
            let n = 0.6 * value_noise(xs, ys + 90.0 * rs * t * self.u, 26.0 * self.u, self.seed, 651) + 0.4 * value_noise(xs, ys + 160.0 * rs * t * self.u, 9.0 * self.u, self.seed, 652);
            let f = a / p.burn;
            let heat = (1.0 - f).powf(1.5) * (0.2 + 1.3 * n) * self.flicker(xs, ys, t);
            let [core, flame, deep] = self.pal_at(tu, i, xs, ys, t);
            let c = if heat > 0.6 { mix(flame, core, ((heat - 0.6) / 0.5).min(1.0)) } else { mix(deep, flame, heat / 0.6) };
            // 燃え始めは、焦げきった色から 0.08 秒で移る
            let dark = 1.0 - 0.3 * (p.scorch / 0.4);
            let burnt = mix(photo.map(|v| v * dark), p.scorch_color, p.scorch);
            return mix(burnt, c, (a / 0.08).min(1.0));
        }
        // 2〜3 画素の塊（熾火・崩れのまだら）
        let blk = (((y as f64 / (2.5 * self.u.max(0.4))) as u64) << 20) ^ ((x as f64 / (2.5 * self.u.max(0.4))) as u64);
        let b = a - p.burn;
        let ch = p.char_color;
        let charred = if b < p.char_ {
            let r = rnd(self.seed, blk, 641);
            if r < 0.06 {
                let k = (1.0 - b / p.char_).powf(2.5) * (0.7 + 0.3 * (11.0 * t + 40.0 * r).sin());
                mix(ch, self.pal_at(tu, i, x as f64, y as f64, t)[1], k * 0.9)
            } else {
                ch
            }
        } else {
            ch
        };
        if b < p.char_ {
            return charred;
        }
        // 炭が崩れる: 塊ごとに時刻をずらして、まだらに下のものへ
        let c = b - p.char_;
        if c >= p.fade {
            return under;
        }
        let k = smooth((c / p.fade) * 1.6 - 0.6 * rnd(self.seed, blk, 642));
        mix(ch, under, k)
    }

    /// 時刻 t の絵（炎の舌まで。煙・火の粉は除く）。under を渡すと、持っている下の絵の代わりにそれが現れる（次の段を重ねたとき）
    fn picture(&self, t: f64, under: Option<&[f64]>) -> Vec<f64> {
        self.picture_with(t, None, under, None)
    }

    /// photo・tu を渡すと、持っている燃やす側の絵・tint が読む絵の代わりにそれを使う（動画の層。GDR-ANIM-036）
    fn picture_with(&self, t: f64, photo: Option<&[f64]>, under: Option<&[f64]>, tu: Option<&[f64]>) -> Vec<f64> {
        let (w, h) = (self.front.w, self.front.h);
        let tu = tu.unwrap_or(&self.under);
        let under = under.unwrap_or(tu);
        let photo = photo.unwrap_or(self.photo);
        let p = &self.p;
        let mut out = Vec::with_capacity(w * h * 3);
        // ① 熱を集める（升 8 画素の中の最大。GDR-ANIM-034）
        let around = p.glow > 0.0 || p.bloom > 0.0 || p.haze > 0.0;
        let gs = ((8.0 * self.u).round() as usize).max(1);
        let (gw, gh) = (w.div_ceil(gs), h.div_ceil(gs));
        let mut grid = if around { vec![0.0; gw * gh] } else { Vec::new() };
        let mut hot = false;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                out.extend(self.at_with(photo, under, tu, i, x, y, t));
                if around {
                    let a = t - self.front.tc[i];
                    if a > 0.0 && a < p.burn {
                        let hv = (1.0 - a / p.burn).powf(0.7) * self.flicker(x as f64, y as f64, t);
                        let g = &mut grid[(y / gs) * gw + x / gs];
                        *g = f64::max(*g, hv);
                        hot = true;
                    }
                }
            }
        }
        let heat = hot.then(|| Heat::new(grid, gw, gh, gs, (p.reach * self.u / gs as f64).round().max(1.0) as usize));
        if let Some(hf) = &heat {
            // ② 照り返し（燃えていない・焦げ・燃え始めの 0.08 秒）③ にじみ（燃えている画素のほか）
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    let hv = hf.at(x as f64, y as f64);
                    if hv <= 0.0 {
                        continue;
                    }
                    let a = t - self.front.tc[i];
                    let fl = self.pal_at(tu, i, x as f64, y as f64, t)[1];
                    let o = i * 3;
                    if p.glow > 0.0 && a < 0.08 {
                        let k = p.glow * 0.6 * hv * if a <= 0.0 { 1.0 } else { 1.0 - a / 0.08 };
                        for q in 0..3 {
                            out[o + q] = (out[o + q] + out[o + q] * fl[q] / 255.0 * k).min(255.0);
                        }
                    }
                    if p.bloom > 0.0 && (a <= 0.0 || a >= p.burn) {
                        let k = (p.bloom * 0.35 * hv).min(1.0);
                        for q in 0..3 {
                            out[o + q] += (fl[q] - out[o + q]) * k;
                        }
                    }
                }
            }
        }
        // ④ 炎の舌
        if p.flame > 0.0 {
            self.tongues(&mut out, t, tu);
        }
        // ⑤ 陽炎: 下の熱を上で拾い、行ごとに横へずらす
        if let Some(hf) = heat.as_ref().filter(|_| p.haze > 0.0) {
            let (u, off) = (self.u, 0.5 * p.reach * self.u);
            let mut row = vec![0.0; w * 3];
            for y in 0..h {
                row.copy_from_slice(&out[y * w * 3..(y + 1) * w * 3]);
                let ph = TAU * (y as f64 + p.haze_speed * u * t) / (p.haze_len * u);
                for x in 0..w {
                    let hv = hf.at(x as f64, y as f64 + off);
                    if hv <= 0.002 {
                        continue;
                    }
                    let n = value_noise(x as f64, y as f64, 64.0 * u, self.seed, 691);
                    let dx = p.haze * 3.0 * u * hv * (ph + TAU * n).sin();
                    let sx = (x as f64 + dx).clamp(0.0, (w - 1) as f64);
                    let (x0, f) = (sx.floor() as usize, sx - sx.floor());
                    let x1 = (x0 + 1).min(w - 1);
                    for q in 0..3 {
                        out[(y * w + x) * 3 + q] = row[x0 * 3 + q] + (row[x1 * 3 + q] - row[x0 * 3 + q]) * f;
                    }
                }
            }
        }
        out
    }

    /// 炎の舌: 燃えている画素から上（風の横の成分で傾ける）へ炎を伸ばす。高さは上へ流れる縦長のノイズで場所ごとにばらつき、
    /// 隙間のある舌になる。傾けた線ごとに下から上へたどり、最後に通った燃えている画素からの距離 d と、その画素の熱で決める。
    /// 半透明で重ねる（下のものについて 1 次。透明で書いても合う）
    fn tongues(&self, pic: &mut [f64], t: f64, tu: &[f64]) {
        let (w, h, u, p) = (self.front.w as i64, self.front.h as i64, self.u, &self.p);
        let m = self.presence(t);
        if m <= 0.0 {
            return;
        }
        let lean = 0.6 * self.wd.0 + p.gust_at(t, self.gust_phase).0;
        let hmax = p.flame * FLAME_H * u * 1.35;
        let shift = (lean * h as f64).round() as i64;
        let (x0, x1) = (shift.min(0) - 1, w + shift.max(0) + 1);
        for xl in x0..x1 {
            // 線の上の点: 下の端 y = h − 1 で x = xl、上へ 1 画素ごとに lean だけ横へ
            let (mut d, mut heat) = (f64::INFINITY, 0.0);
            for y in (0..h).rev() {
                let x = xl + (lean * (h - 1 - y) as f64).round() as i64;
                if x < 0 || x >= w {
                    // 絵の外を通る間も距離は延びる
                    d += 1.0;
                    continue;
                }
                let i = (y * w + x) as usize;
                let a = t - self.front.tc[i];
                if a > 0.0 && a < p.burn {
                    let f = a / p.burn;
                    let hv = (1.0 - f).powf(0.7) * (a / 0.08).min(1.0);
                    if hv >= heat * (1.0 - d / hmax).max(0.0) {
                        heat = hv;
                        d = 0.0;
                    }
                } else {
                    d += 1.0;
                }
                // 燃えている画素そのものは帯の揺らめき（at）を見せる
                if d == 0.0 || d >= hmax || heat <= 0.0 {
                    continue;
                }
                // 舌の高さ: 横に細かく・縦に長く・上へ流れるノイズ
                let (xs, ys) = (x as f64, y as f64);
                let n = value_noise(xs * (p.tongue_l / p.tongue_w), ys + p.rise * u * t, p.tongue_l * u, self.seed, 661);
                let fl = self.flicker(xs, ys, t);
                let hl = p.flame * FLAME_H * u * (0.2 + 1.15 * n.powf(1.5)) * heat * fl;
                if d >= hl {
                    continue;
                }
                let k = d / hl;
                let al = (1.0 - k).powf(0.6) * (1.0 - 0.5 * d / hmax) * heat.min(1.0) * 0.95 * m * fl.min(1.0);
                let [core, flame, deep] = self.pal_at(tu, i, xs, ys, t);
                let c = if k < 0.2 { mix(core, flame, k / 0.2) } else { mix(flame, deep, (k - 0.2) / 0.8) };
                let o = i * 3;
                for q in 0..3 {
                    pic[o + q] += (c[q] - pic[o + q]) * al;
                }
            }
        }
    }
}

/// 熱の場（GDR-ANIM-034）: 升ごとの熱を半径 r 升の箱で 2 回ぼかし、(2r + 1) 倍して 0〜1 に切る（前線のそばでおよそ 1）
struct Heat {
    v: Vec<f64>,
    gw: usize,
    gh: usize,
    gs: f64,
}

impl Heat {
    fn new(mut v: Vec<f64>, gw: usize, gh: usize, gs: usize, r: usize) -> Heat {
        let blur = |v: &mut Vec<f64>, n: usize, stride: usize, lines: usize, step: usize| {
            let mut tmp = vec![0.0; n];
            for l in 0..lines {
                let at = |k: usize| l * step + k * stride;
                let mut sum = 0.0;
                for k in 0..=r.min(n - 1) {
                    sum += v[at(k)];
                }
                for k in 0..n {
                    tmp[k] = sum / (2 * r + 1) as f64;
                    if k + r + 1 < n {
                        sum += v[at(k + r + 1)];
                    }
                    if k >= r {
                        sum -= v[at(k - r)];
                    }
                }
                for k in 0..n {
                    v[at(k)] = tmp[k];
                }
            }
        };
        for _ in 0..2 {
            blur(&mut v, gw, 1, gh, gw);
            blur(&mut v, gh, gw, gw, 1);
        }
        let m = (2 * r + 1) as f64;
        v.iter_mut().for_each(|x| *x = if *x * m < 1e-6 { 0.0 } else { (*x * m).min(1.0) });
        Heat { v, gw, gh, gs: gs as f64 }
    }

    /// 画素 (x, y) の値（双 1 次。外は端）
    fn at(&self, x: f64, y: f64) -> f64 {
        let fx = (x / self.gs - 0.5).clamp(0.0, (self.gw - 1) as f64);
        let fy = (y / self.gs - 0.5).clamp(0.0, (self.gh - 1) as f64);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(self.gw - 1), (y0 + 1).min(self.gh - 1));
        let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
        let g = |x: usize, y: usize| self.v[y * self.gw + x];
        let a = g(x0, y0) + (g(x1, y0) - g(x0, y0)) * tx;
        let b = g(x0, y1) + (g(x1, y1) - g(x0, y1)) * tx;
        a + (b - a) * ty
    }
}

/// 火が付く瞬間の揺れ（GDR-ANIM-034）: 時刻 t に一番近い前の火 ti から 0.5 秒、減衰する揺れで絵をずらす（端は端の画素を延ばす）
fn shake(pic: &mut [f64], w: usize, h: usize, amp: f64, fires: &[f64], t: f64) {
    let Some(e) = fires.iter().map(|&ti| t - ti).filter(|&e| (0.0..0.5).contains(&e)).reduce(f64::min) else { return };
    let a = amp * (1.0 - e / 0.5).powi(2);
    let (dx, dy) = ((a * (TAU * 18.0 * e).sin()).round() as i64, (0.6 * a * (TAU * 13.0 * e).cos()).round() as i64);
    if dx == 0 && dy == 0 {
        return;
    }
    let src = pic.to_vec();
    for y in 0..h as i64 {
        let sy = (y - dy).clamp(0, h as i64 - 1) as usize;
        for x in 0..w as i64 {
            let sx = (x - dx).clamp(0, w as i64 - 1) as usize;
            let (o, so) = ((y as usize * w + x as usize) * 3, (sy * w + sx) * 3);
            pic[o..o + 3].copy_from_slice(&src[so..so + 3]);
        }
    }
}

impl Wildfire<'_> {
    /// 煙・火の粉を buf（画面）に重ねる
    fn draw_fx(&self, buf: &mut [u8], t: f64, tu: &[f64]) {
        let m = self.presence(t);
        if m <= 0.0 {
            return;
        }
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let (ox, oy) = (self.scr.ox as f64, self.scr.oy as f64);
        let (u, p) = (self.u, &self.p);
        // 炎の舌（半透明の重ね + 根元の弱い光の加算）: 根元から先へ細くなる。風の横の成分で傾く
        // 煙（半透明。炎の後に重ねる。透明で書いたときに暗い側にだけずれる順）: 上がり、風に流され、広がりながら消える
        // 火が付く瞬間の光（本火と飛び火。芯の色の円が広がって消える。GDR-ANIM-034）
        if p.ignite > 0.0 {
            for &(x, y, ti, main) in &self.front.ignitions {
                let e = t - ti;
                if !(0.0..p.ignite_len).contains(&e) {
                    continue;
                }
                let k = e / p.ignite_len;
                let sc = if main { 1.0 } else { 0.4 };
                let r = p.ignite_radius * u * (0.25 + 0.75 * k) * p.ignite * sc;
                let al = (0.7 * p.ignite).min(1.0) * (1.0 - k).powf(1.5) * sc * m;
                let c = self.pal_at(tu, ((y as usize).min(self.front.h - 1)) * self.front.w + (x as usize).min(self.front.w - 1), x, y, ti)[0];
                draw::disc(buf, fw, fh, ox + x, oy + y, r, 1.0, c, al, false);
            }
        }
        let sl = p.smoke_life;
        // 突風の横の流れ（傾き 1 あたり煙 75・火の粉 83 画素毎秒。積分の差で、生まれてからの分）
        let gbig = |t0: f64| p.gust_at(t0, self.gust_phase).1;
        let gnow = gbig(t);
        let lo = self.puffs.partition_point(|s| s.t < t - sl);
        let hi = self.puffs.partition_point(|s| s.t <= t);
        for s in &self.puffs[lo..hi] {
            let e = t - s.t;
            let k = e / sl;
            let gx = if p.gust > 0.0 { 75.0 * (gnow - gbig(s.t)) } else { 0.0 };
            let x = s.x + (self.wd.0 * 45.0 * e + 14.0 * (2.0 * e + 7.0 * s.r).sin() + gx) * u;
            let y = s.y - (55.0 + 25.0 * s.r) * e * u + self.wd.1 * 20.0 * e * u;
            let r = (12.0 + 34.0 * k) * (0.7 + 0.6 * s.r) * u;
            let al = 0.22 * smooth(e / 0.4) * (1.0 - k).powf(1.3) * m;
            draw::disc(buf, fw, fh, ox + x, oy + y, r, 1.0, p.smoke_color, al, false);
        }
        // 灰（通常の重ね）: 炭から離れ、ゆっくり上がって揺れ・回りながら消える
        let al_ = p.ash_life;
        let lo = self.ashes.partition_point(|s| s.t < t - al_);
        let hi = self.ashes.partition_point(|s| s.t <= t);
        for s in &self.ashes[lo..hi] {
            let e = t - s.t;
            let k = e / al_;
            let ph = TAU * s.r;
            let gx = if p.gust > 0.0 { 75.0 * (gnow - gbig(s.t)) } else { 0.0 };
            let x = s.x + (self.wd.0 * 35.0 * e + 10.0 * (ph + 2.2 * e).sin() + gx) * u;
            let y = s.y - p.ash_rise * (0.75 + 0.5 * s.r) * e * u + self.wd.1 * 15.0 * e * u;
            let sz = 0.5 * p.ash_size * (0.7 + 0.6 * s.r) * u.max(0.5);
            let al = 0.85 * smooth(e / 0.3) * (1.0 - k).powf(1.2) * m;
            draw::rect(buf, fw, fh, (ox + x, oy + y, sz, 0.6 * sz, 90.0 * (ph + 1.7 * e), al), p.ash_color);
        }
        // 火の粉（加算）: 上がって揺れながら冷める
        let lo = self.sparks.partition_point(|s| s.t < t - p.spark_life);
        let hi = self.sparks.partition_point(|s| s.t <= t);
        for s in &self.sparks[lo..hi] {
            let e = t - s.t;
            let life = 0.5 * p.spark_life + 0.5 * p.spark_life * s.r;
            if e >= life {
                continue;
            }
            let k = e / life;
            let ph = TAU * s.r;
            let gx = if p.gust > 0.0 { 83.0 * (gnow - gbig(s.t)) } else { 0.0 };
            let x = s.x + (self.wd.0 * 50.0 * e + 16.0 * (ph + 3.0 * e).sin() + gx) * u;
            let y = s.y - (80.0 + 120.0 * s.r) * e * u * (1.0 - 0.3 * k) + self.wd.1 * 30.0 * e * u;
            let [core, flame, deep] = if self.varied { self.pal_at(tu, ((s.y as usize).min(self.front.h - 1)) * self.front.w + (s.x as usize).min(self.front.w - 1), s.x, s.y, s.t) } else { [self.pal.core, self.pal.flame, self.pal.deep] };
            let col = if k < 0.4 { mix(core, flame, k / 0.4) } else { mix(flame, deep, (k - 0.4) / 0.6) };
            let al = (1.0 - k).powf(0.7) * (0.75 + 0.25 * (17.0 * e + 30.0 * s.r).sin()) * m;
            let sz = (if k < 0.5 { 1.6 } else { 1.1 }) * u.max(0.5);
            draw::rect(buf, fw, fh, (ox + x, oy + y, sz, sz, 45.0 * (ph / PI), al), col);
            // 光る点に見えるよう同じ色を少し足す
            draw::disc(buf, fw, fh, ox + x, oy + y, 2.2 * sz, 1.0, col, 0.25 * al, true);
        }
    }
}

impl Fx for Wildfire<'_> {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let mut pic = self.picture(t, None);
        if self.p.ignite_shake > 0.0 {
            shake(&mut pic, self.front.w, self.front.h, self.p.ignite_shake * self.u, &[self.p.hold], t);
        }
        match self.margin {
            None => buf.copy_from_slice(&self.scr.render(&pic)),
            Some(m) => super::render_margin(&self.scr, &pic, m, buf),
        }
        self.draw_fx(buf, t, &self.under);
    }
    fn note(&self) -> String {
        format!(
            "{}・炎 {}・飛び火 {}・煙 {}・火の粉 {}・灰 {}",
            match (self.margin.is_some(), self.p.paper) {
                (true, true) => "紙が燃える（透明）",
                (true, false) => "野火で燃える",
                (false, true) => "紙が燃える",
                _ => "野火",
            },
            self.p.palette(),
            self.front.spots,
            self.puffs.len(),
            self.sparks.len(),
            self.ashes.len()
        )
    }
}

/// 段ごとに燃え継ぐ（GDR-ANIM-032）: 段 k を、その段の終わり（燃え尽きて煙も消える）まで描き、次の段へ。
/// 次の段の火が前の段の終わりより早いとき（`--effect-fire-overlap`）は、前の段の下に現れるものを、次の段のその時刻の絵にする
/// （前の段が燃え尽きた所から、燃え始めた次の段が見える）。重ねた段の炎・煙・火の粉は fadein 秒で現れる
pub struct Stages<'a> {
    stages: Vec<Wildfire<'a>>,
    /// 段ごとの終わりの時刻（秒）
    ends: Vec<f64>,
    /// 動画の層（層 k は段 k の燃やす側・層 k + 1 はその下。GDR-ANIM-036）
    feed: Option<&'a Feed>,
}

impl<'a> Stages<'a> {
    pub fn new(mut stages: Vec<Wildfire<'a>>, ends: Vec<f64>, fadein: f64) -> Stages<'a> {
        for k in 1..stages.len() {
            if stages[k].p.hold < ends[k - 1] {
                stages[k].fade_in = Some(fadein);
            }
        }
        Stages { stages, ends, feed: None }
    }

    /// 動画の層を使う（動画の層はコマごとの絵になる。GDR-ANIM-036）
    pub fn with_feed(mut self, feed: &'a Feed) -> Self {
        self.feed = Some(feed);
        self
    }

    /// 層 k の時刻 t のコマ（動画の層のとき）
    fn layer(&self, k: usize, t: f64) -> Option<Vec<f64>> {
        self.feed.and_then(|f| f.video_at(k, t))
    }

    /// 段 k から奥の段を重ねた時刻 t の絵（次の段に火が付いていれば、それを下に現れるものにする）
    fn picture(&self, k: usize, t: f64) -> Vec<f64> {
        let next = (k + 1 < self.stages.len() && t >= self.stages[k + 1].p.hold).then(|| self.picture(k + 1, t));
        let (photo, tu) = (self.layer(k, t), self.layer(k + 1, t));
        self.stages[k].picture_with(t, photo.as_deref(), next.as_deref(), tu.as_deref())
    }
}

impl Fx for Stages<'_> {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let k = self.ends.iter().position(|&e| t < e).unwrap_or(self.stages.len() - 1);
        let top = &self.stages[k];
        let video = self.feed.is_some_and(|f| f.has_video());
        if !video && (k + 1 == self.stages.len() || t < self.stages[k + 1].p.hold) && top.p.ignite_shake <= 0.0 {
            top.draw(buf, t);
            return;
        }
        let mut pic = self.picture(k, t);
        if top.p.ignite_shake > 0.0 {
            let fires: Vec<f64> = self.stages.iter().map(|s| s.p.hold).collect();
            shake(&mut pic, top.front.w, top.front.h, top.p.ignite_shake * top.u, &fires, t);
        }
        match top.margin {
            None => buf.copy_from_slice(&top.scr.render(&pic)),
            Some(m) => super::render_margin(&top.scr, &pic, m, buf),
        }
        // 煙・火の粉は奥の段から
        for (j, s) in self.stages.iter().enumerate().skip(k).rev().filter(|(_, s)| t >= s.p.hold) {
            let tu = self.layer(j + 1, t);
            s.draw_fx(buf, t, tu.as_deref().unwrap_or(&s.under));
        }
    }
    fn prepare(&self, ts: &[f64]) -> std::io::Result<()> {
        match self.feed {
            Some(f) => f.prepare(ts).map_err(std::io::Error::other),
            None => Ok(()),
        }
    }
    fn note(&self) -> String {
        self.stages.iter().enumerate().map(|(k, s)| format!("段 {}: {}", k + 1, s.note())).collect::<Vec<_>>().join(" ／ ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::Opts;

    fn set(args: &[(&str, &str)]) -> Params {
        let mut s = defaults();
        for (k, v) in args {
            let mut it = std::iter::once(v.to_string());
            assert!(s.take(&format!("{PREFIX}{k}"), &mut it).unwrap());
        }
        Params::from(&s)
    }

    #[test]
    fn end_and_spread() {
        let p = Params::default();
        // 既定で終わりはちょうど 4 秒
        assert!((p.end() - 4.0).abs() < 1e-9, "{}", p.end());
        assert!((p.spread(15.0) - 9.5).abs() < 1e-9);
        let q = set(&[("burn", "3"), ("char", "5"), ("fade", "3")]);
        assert!((q.end() - 11.5).abs() < 1e-9);
        assert!(q.plan(1, Some(10.0)).is_err());
    }

    #[test]
    fn spread_sets_speed() {
        // 燃え広がる時間を付けると、長さを付けなければ合わせる・付けたら足りるか確かめる。いちばん遅い画素は hold + spread
        let len = |p: &Params, n: usize, g: Option<f64>| p.plan(n, g).map(|x| x.1);
        let p = set(&[("spread", "20")]);
        assert_eq!(len(&p, 1, None).unwrap(), 25.5);
        assert!(len(&p, 1, Some(25.0)).is_err() && len(&p, 1, Some(30.0)).unwrap() == 30.0);
        assert_eq!(len(&set(&[("spread", "3")]), 1, None).unwrap(), 10.0);
        // 上限は段の数によらず 180 秒（GDR-ANIM-032）
        assert!(len(&set(&[("spread", "55")]), 1, None).unwrap() == 60.5 && len(&set(&[("spread", "55")]), 4, None).is_err());
        assert!(len(&Params::default(), 1, None).unwrap() == 15.0 && len(&Params::default(), 1, Some(30.0)).unwrap() == 30.0);
        let total = 30.0;
        let f = Front::new(60, 40, (30.0, 36.0), 90.0, &p, 1, total);
        let hi = f.tc.iter().cloned().fold(0.0, f64::max);
        assert!(hi <= p.hold + 20.0 + 1e-9 && hi > p.hold + 20.0 - p.rough - 0.01 && hi <= total - p.end(), "{hi}");
    }

    #[test]
    fn stage_plan() {
        // 段の表: [hold][S][E] を並べる・足りない段は最後の値・長さの決め方 3 通り
        let d = Params::default();
        let (st, l) = d.plan(1, None).unwrap();
        assert!(st == vec![(1.5, 9.5)] && l == 15.0);
        let (st, l) = d.plan(3, None).unwrap();
        assert!(l == 45.0 && st.iter().all(|s| (s.1 - 9.5).abs() < 1e-9) && (st[1].0 - (1.5 + 9.5 + 4.0 + 1.5)).abs() < 1e-9);
        let p = set(&[("spread", "25,15"), ("hold", "1,2")]);
        let (st, l) = p.plan(3, None).unwrap();
        assert_eq!(st, vec![(1.0, 25.0), (1.0 + 25.0 + 4.0 + 2.0, 15.0), (32.0 + 15.0 + 4.0 + 2.0, 15.0)]);
        assert!((l - (st[2].0 + 15.0 + 4.0)).abs() < 1e-9);
        let (st, l) = d.plan(2, Some(40.0)).unwrap();
        assert!(l == 40.0 && (st[0].1 - (40.0 - 3.0 - 8.0) / 2.0).abs() < 1e-9);
        assert!(d.plan(3, Some(20.0)).is_err());
    }

    #[test]
    fn stages_frames() {
        // 段: 段 2 の火の前は 1 枚目の絵で止まり、最後のコマは最後の絵。1 段目の始めは写真
        let (w, h) = (40, 30);
        let l0: Vec<f64> = (0..w * h * 3).map(|i| (i % 200) as f64).collect();
        let (l1, l2) = (vec![60.0; w * h * 3], vec![200.0; w * h * 3]);
        let p = set(&[("spread", "4"), ("hold", "1")]);
        let (plan, len) = p.plan(2, None).unwrap();
        let o = Opts { len, ..Opts::default() };
        let (n, total) = o.frames();
        let scr = Screen::new(w, h, None);
        let fr: Vec<Front> = plan.iter().enumerate().map(|(k, &(st, sp))| Front::new(w, h, (20.0, 27.0), 90.0, &p.stage(st, sp), k as u64, total)).collect();
        let layers = [&l0, &l1, &l2];
        let stages = (0..2).map(|k| Wildfire::new(&fr[k], layers[k], layers[k + 1].clone(), scr, &p.stage(plan[k].0, plan[k].1), [255.0, 140.0, 40.0], 90.0, 1.0, k as u64)).collect();
        let ends = plan.iter().map(|&(st, sp)| st + sp + p.end()).collect();
        let fx = Stages::new(stages, ends, 1.0);
        let at = |t: f64| {
            let mut b = vec![0u8; scr.fw * scr.fh * 3];
            fx.draw(&mut b, t);
            b
        };
        assert!(at(0.0) == scr.render(&l0));
        assert!(at(plan[1].0 - 0.05) == scr.render(&l1));
        assert!(at((n - 1) as f64 / 30.0) == scr.render(&l2));
        assert!(fx.stages[1].fade_in.is_none());
    }

    #[test]
    fn overlap_plan_and_frames() {
        // 重ね: 次の火を overlap 秒早め、長さもその分短い。早めすぎ（前の火から 1 秒未満）は誤り
        let p = set(&[("spread", "10"), ("hold", "1"), ("overlap", "8")]);
        let (plan, len) = p.plan(2, None).unwrap();
        assert!((plan[1].0 - (1.0 + 10.0 + 4.0 + 1.0 - 8.0)).abs() < 1e-9 && (len - (plan[1].0 + 10.0 + 4.0)).abs() < 1e-9);
        assert!(set(&[("spread", "10"), ("overlap", "15")]).plan(2, None).is_err());
        let (pl, l) = set(&[("overlap", "6")]).plan(2, Some(30.0)).unwrap();
        assert!(l == 30.0 && (pl[0].1 - (30.0 - 3.0 - 8.0 + 6.0) / 2.0).abs() < 1e-9);
        // 前の段が燃えている間に次の段が燃え始め、前の段の燃え尽きた所には次の段の絵が見える
        let (w, h) = (40, 30);
        let l0 = vec![30.0; w * h * 3];
        let (l1, l2) = (vec![60.0; w * h * 3], vec![200.0; w * h * 3]);
        let p = set(&[("spread", "4"), ("hold", "1"), ("overlap", "7"), ("smoke", "0"), ("sparks", "0"), ("flame", "0"), ("glow", "0"), ("bloom", "0"), ("haze", "0"), ("ignite", "0"), ("ash", "0")]);
        let (plan, len) = p.plan(2, None).unwrap();
        let o = Opts { len, ..Opts::default() };
        let (n, total) = o.frames();
        let scr = Screen::new(w, h, None);
        let fr: Vec<Front> = plan.iter().enumerate().map(|(k, &(st, sp))| Front::new(w, h, (20.0, 27.0), 90.0, &p.stage(st, sp), k as u64, total)).collect();
        let layers = [&l0, &l1, &l2];
        let stages = (0..2).map(|k| Wildfire::new(&fr[k], layers[k], layers[k + 1].clone(), scr, &p.stage(plan[k].0, plan[k].1), [255.0, 140.0, 40.0], 90.0, 1.0, k as u64)).collect();
        let ends: Vec<f64> = plan.iter().map(|&(st, sp)| st + sp + p.end()).collect();
        assert!(plan[1].0 < ends[0]);
        let fx = Stages::new(stages, ends.clone(), 1.0);
        assert!(fx.stages[1].fade_in == Some(1.0));
        let t = plan[1].0 + 1.3;
        assert!(t < ends[0]);
        let mut b = vec![0u8; scr.fw * scr.fh * 3];
        fx.draw(&mut b, t);
        let next = fx.stages[1].picture(t, None);
        let done = (0..w * h).filter(|&i| t - fr[0].tc[i] > p.burn + p.char_ + p.fade).collect::<Vec<_>>();
        let unburnt = (0..w * h).filter(|&i| fr[0].tc[i] > t + p.heat).collect::<Vec<_>>();
        assert!(!done.is_empty() && !unburnt.is_empty());
        // 段 2 の画素で、まだ写真（60）でないものが前の段の燃え尽きた所に見える
        assert!(done.iter().all(|&i| (0..3).all(|q| b[i * 3 + q] as f64 == next[i * 3 + q].round())));
        assert!(done.iter().any(|&i| next[i * 3] != 60.0));
        assert!(unburnt.iter().all(|&i| b[i * 3] == 30));
        let mut last = vec![0u8; scr.fw * scr.fh * 3];
        fx.draw(&mut last, (n - 1) as f64 / 30.0);
        assert!(last == scr.render(&l2));
    }

    /// 燃えている最中のコマの値（FNV-1a。GDR-ANIM-033 の前の見た目の控え。ちらつき 0 で同じになる）
    fn look_hashes(extra: &[(&str, &str)]) -> Vec<u64> {
        look_at(extra, &[1.5, 2.5, 4.0])
    }

    /// まわりへの効き（GDR-ANIM-034）を全部なしにする値
    const QUIET: [(&str, &str); 5] = [("glow", "0"), ("bloom", "0"), ("haze", "0"), ("ignite", "0"), ("ash", "0")];

    fn look_at(extra: &[(&str, &str)], times: &[f64]) -> Vec<u64> {
        let (w, h) = (64, 48);
        let photo: Vec<f64> = (0..w * h * 3).map(|i| ((i * 7) % 230) as f64).collect();
        let under = vec![90.0; w * h * 3];
        let mut args = vec![("spread", "4"), ("hold", "0.5")];
        args.extend_from_slice(extra);
        let p = set(&args);
        let scr = Screen::new(w, h, None);
        let f = Front::new(w, h, (32.0, 44.0), 70.0, &p.stage(0.5, 4.0), 3, 10.0);
        let fx = Wildfire::new(&f, &photo, under, scr, &p.stage(0.5, 4.0), [255.0, 140.0, 40.0], 70.0, 1.0, 3);
        times
            .iter()
            .map(|&t| {
                let mut b = vec![0u8; scr.fw * scr.fh * 3];
                fx.draw(&mut b, t);
                b.iter().fold(0xcbf29ce484222325u64, |h, &v| (h ^ v as u64).wrapping_mul(0x100000001b3))
            })
            .collect()
    }

    #[test]
    fn flame_colors() {
        // 色の組の解決（GDR-ANIM-033）: natural は渡した色・組の色・直接の指定が優先・auto は組から・足りない段は最後の値
        let nat = [255.0, 140.0, 40.0];
        let d = Params::default().colors(nat);
        assert!(d.flame == nat && d.deep == nat.map(|c| c * 0.45) && d.core == core_of(nat) && !d.rainbow);
        let p = set(&[("palette", "natural,blue"), ("core-color", "auto,ffffff"), ("deep-color", "102030")]);
        let (c0, c1, c2) = (p.clone().nth(0).colors(nat), p.clone().nth(1).colors(nat), p.clone().nth(2).colors(nat));
        assert!(c0.flame == nat && c0.core == core_of(nat) && c0.deep == [16.0, 32.0, 48.0]);
        assert!(c1.flame == [60.0, 140.0, 255.0] && c1.core == [255.0; 3] && c1 == c2);
        assert!(set(&[("palette", "rainbow")]).colors(nat).rainbow);
        // 寿命で終わりの長さが延びる
        assert!(set(&[("smoke-life", "6")]).end() > Params::default().end());
        // ちらつき・突風・色を変えるとコマが変わる。rainbow は場所で色が変わる
        let base = look_hashes(&[("flicker", "0")]);
        for extra in [vec![("flicker", "0.5")], vec![("gust", "1"), ("flicker", "0")], vec![("palette", "rainbow"), ("flicker", "0")], vec![("cool", "1"), ("flicker", "0")], vec![("tint", "1"), ("flicker", "0")], vec![("rise", "500"), ("flicker", "0")]] {
            assert_ne!(look_hashes(&extra), base, "{extra:?}");
        }
    }

    #[test]
    fn surroundings() {
        // まわりへの効き（GDR-ANIM-034）: 1 つずつ付けるとコマが変わる。火が付く瞬間は火の直後のコマで見る
        fn q<'a>(more: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
            let mut v: Vec<(&str, &str)> = QUIET.iter().filter(|(k, _)| !more.iter().any(|(m, _)| m == k)).cloned().collect();
            v.extend_from_slice(more);
            v
        }
        let base = look_hashes(&q(&[]));
        for one in ["glow", "bloom", "haze", "ash"] {
            assert_ne!(look_hashes(&q(&[(one, "1")])), base, "{one}");
        }
        let at0 = look_at(&q(&[]), &[0.6]);
        assert_ne!(look_at(&q(&[("ignite", "1")]), &[0.6]), at0);
        assert_ne!(look_at(&q(&[("ignite-shake", "20")]), &[0.52]), look_at(&q(&[]), &[0.52]));
        // 既定の E は 4 秒のまま・灰の寿命で延びる
        assert!(Params::default().end() == 4.0 && set(&[("ash-life", "4")]).end() > 4.0);
        // 熱の場: 燃えている升のそばで 1 に近く、遠くで 0
        let mut g = vec![0.0; 40 * 40];
        for y in 0..40 {
            g[y * 40 + 5] = 1.0;
        }
        let hf = Heat::new(g, 40, 40, 8, 4);
        let (a, b, c) = (hf.at(5.5 * 8.0, 160.0), hf.at(30.0 * 8.0, 160.0), hf.at(8.5 * 8.0, 160.0));
        assert!(a > 0.9 && b == 0.0 && c > 0.2 && c < a, "{a} {b} {c}");
        // 照り返しは燃えた後の所（下のもの）に掛からない: 照り返しだけ付けても、燃え尽きたコマは下のもの
        let (w, h) = (48, 32);
        let photo = vec![120.0; w * h * 3];
        let p = set(&q(&[("glow", "2")]));
        let f = Front::new(w, h, (24.0, 28.0), 90.0, &p.stage(0.5, 3.0), 1, 10.0);
        let fx = Wildfire::new(&f, &photo, vec![50.0; w * h * 3], Screen::new(w, h, None), &p.stage(0.5, 3.0), [255.0, 140.0, 40.0], 90.0, 1.0, 1);
        let pic = fx.picture(3.0, None);
        let i = 28 * w + 24;
        assert!(f.tc[i] + p.burn + p.char_ + p.fade < 3.0 && pic[i * 3] == 50.0);
        assert!(f.ignitions[0].3 && f.ignitions[0].2 == 0.5);
    }

    #[test]
    fn paper_style() {
        // 紙の型（GDR-ANIM-035）: 書かなかった値は組の値・書いた値が優先（forest の既定と同じ値でも）・E は 4 秒のまま
        let paper = set(&[("style", "paper")]);
        let mut all: Vec<(&str, &str)> = PAPER.to_vec();
        all.push(("style", "paper"));
        assert_eq!(paper, set(&all));
        // 組の 18 の値を全部書いた forest と、型のほかは同じ
        let f = set(PAPER);
        assert!(!f.paper && paper.paper && Params { paper: true, ..f } == paper);
        assert_eq!(set(&[("style", "paper"), ("burn", "0.45")]).burn, 0.45);
        assert!(paper.end() == 4.0 && paper.spots == 0);
        // 焦げの値でコマが変わる
        assert_ne!(look_hashes(&[("scorch", "0.9")]), look_hashes(&[]));
    }

    #[test]
    fn look_unchanged() {
        assert_eq!(look_hashes(&[[("flicker", "0")].as_slice(), &QUIET].concat()), vec![18380196959126940402, 3051585032570186980, 4976567531724974642]);
    }

    #[test]
    fn round_without_fuel_wind() {
        // むら・風・飛び火なしでは升の時刻 ÷ 距離が 1〜1.03 倍（16 方向）
        let p = set(&[("fuel", "0"), ("bias", "0"), ("spots", "0"), ("rough", "0")]);
        let (w, h) = (400, 300);
        let f = Front::new(w, h, (200.0, 150.0), 90.0, &p, 1, 15.0);
        let (cs, nx, ny) = f.cells();
        let (gx, gy) = (200 / cs, 150 / cs);
        let k = f.cell.iter().cloned().fold(0.0, f64::max) - p.hold;
        let far = (0..nx * ny).map(|i| ((i % nx) as f64 - gx as f64).hypot((i / nx) as f64 - gy as f64)).fold(0.0, f64::max);
        let mut ratios = Vec::new();
        for i in 0..nx * ny {
            let d = ((i % nx) as f64 - gx as f64).hypot((i / nx) as f64 - gy as f64);
            if d > 5.0 {
                ratios.push((f.cell[i] - p.hold) / k / (d / far));
            }
        }
        let (lo, hi) = ratios.iter().fold((f64::MAX, 0.0f64), |(a, b), &r| (a.min(r), b.max(r)));
        assert!(hi / lo < 1.03 + 1e-9, "{lo} {hi}");
    }

    #[test]
    fn wind_and_spots_and_ends() {
        let (w, h) = (200, 120);
        // 風下（上へ）が風上より先
        let p = set(&[("fuel", "0"), ("spots", "0"), ("rough", "0"), ("bias", "0.6")]);
        let f = Front::new(w, h, (100.0, 60.0), 90.0, &p, 3, 15.0);
        assert!(f.time_at(100.0, 20.0) < f.time_at(100.0, 100.0));
        // 同じ種で同じ・違う種で違う
        let d = Params::default();
        let a = Front::new(w, h, (100.0, 108.0), 90.0, &d, 5, 15.0);
        let b = Front::new(w, h, (100.0, 108.0), 90.0, &d, 5, 15.0);
        let c = Front::new(w, h, (100.0, 108.0), 90.0, &d, 6, 15.0);
        assert!(a.tc == b.tc && a.tc != c.tc);
        // 両端: いちばん早いのは hold・いちばん遅い画素は T − E まで（10 秒と 30 秒・値の端でも）
        for (len, q) in [(10.0, d.clone()), (30.0, d.clone()), (30.0, set(&[("fuel", "0.9"), ("bias", "0.9"), ("spots", "10"), ("heat", "0"), ("char", "0")]))] {
            for at in [(0.0, 0.0), (w as f64, h as f64), (100.0, 108.0)] {
                let f = Front::new(w, h, at, 0.0, &q, 9, len);
                let lo = f.cell.iter().cloned().fold(f64::MAX, f64::min);
                let hi = f.tc.iter().cloned().fold(0.0, f64::max);
                assert!((lo - q.hold).abs() < 1e-9 && hi <= len - q.end() + 1e-9 && f.tc.iter().all(|t| t.is_finite()), "{len} {at:?} {lo} {hi}");
            }
        }
    }

    #[test]
    fn spots_not_later() {
        // 飛び火を足した表は、どの升も本火だけの表より遅くない（伸び縮みの前の時刻で）
        let (w, h) = (240, 160);
        let d = Params::default();
        let a = Front::new(w, h, (120.0, 150.0), 90.0, &d, 2, 15.0);
        let b = Front::new(w, h, (120.0, 150.0), 90.0, &Params { spots: 0, ..d.clone() }, 2, 15.0);
        assert!(a.spots >= 1 && b.spots == 0);
        let raw = |f: &Front, i: usize| (f.cell[i] - d.hold) / f.scale;
        assert!((0..a.cell.len()).all(|i| raw(&a, i) <= raw(&b, i) + 1e-9));
        assert!((0..a.cell.len()).any(|i| raw(&a, i) < raw(&b, i) - 1e-6));
    }

    fn frames(fx: &Wildfire, scr: Screen, fs: &[usize]) -> Vec<Vec<u8>> {
        fs.iter()
            .map(|&f| {
                let mut b = vec![0u8; scr.fw * scr.fh * 3];
                fx.draw(&mut b, f as f64 / 30.0);
                b
            })
            .collect()
    }

    #[test]
    fn starts_photo_ends_under() {
        let (w, h) = (80, 50);
        let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
        let under = vec![10.0; w * h * 3];
        for (len, p, aspect) in [(10.0, Params::default(), None), (10.0, set(&[("style", "paper")]), None), (30.0, set(&[("heat", "2"), ("burn", "3"), ("smoke", "3"), ("sparks", "3"), ("flame", "3")]), Some((9, 16)))] {
            let o = Opts { len, ..Opts::default() };
            let (n, total) = o.frames();
            let scr = Screen::new(w, h, aspect);
            let f = Front::new(w, h, (40.0, 45.0), 90.0, &p, 4, total);
            let fx = Wildfire::new(&f, &photo, under.clone(), scr, &p, [255.0, 140.0, 40.0], 90.0, 1.0, 4);
            let v = frames(&fx, scr, &[0, n - 1]);
            assert!(v[0] == scr.render(&photo), "len {len}");
            assert!(v[1] == scr.render(&under), "len {len}");
            // 燃え尽きた画素は、その後どのコマでも下のもの
            let t0 = f.tc[0] + p.burn + p.char_ + p.fade;
            for t in [t0 + 0.01, t0 + 0.5] {
                if t < total {
                    assert_eq!(fx.at(&fx.under, 0, 0, 0, t), [10.0; 3]);
                }
            }
        }
    }

    #[test]
    fn alpha_matches() {
        // 透明: 炎・火の粉なしなら下のものに重ねると付けないときと合う。ありなら暗い側にだけずれる（煙の丸めの分は許す）
        let (w, h) = (64, 40);
        let photo: Vec<f64> = (0..w * h * 3).map(|i| ((i * 37) % 251) as f64).collect();
        let under: Vec<f64> = (0..w * h * 3).map(|i| ((i * 11) % 200 + 30) as f64).collect();
        let scr = Screen::new(w, h, Some((16, 9)));
        let o = Opts { len: 10.0, ..Opts::default() };
        let (n, total) = o.frames();
        // 煙は半透明の円を何枚も重ね、そのたびに 8 ビットに丸めるので、許しを 6 にする（丸めの積み重ね。式は 1 次）
        // 陽炎は透けた所の下を揺らさないので、模様の下では haze 0、一様な下で haze あり（GDR-ANIM-034）
        let flat: Vec<f64> = vec![120.0; w * h * 3];
        for (exact, tol, p, uni) in [
            (true, 3, set(&[("flame", "0"), ("sparks", "0"), ("smoke", "0"), ("haze", "0"), ("ash", "0")]), false),
            (true, 6, set(&[("flame", "0"), ("sparks", "0"), ("haze", "0")]), false),
            (true, 6, set(&[("flame", "0"), ("sparks", "0"), ("haze", "2"), ("char", "0")]), true),
            (false, 3, set(&[("haze", "0")]), false),
        ] {
            let under = if uni { &flat } else { &under };
            let f = Front::new(w, h, (32.0, 36.0), 90.0, &p, 7, total);
            let mk = |u: Vec<f64>| Wildfire::new(&f, &photo, u, scr, &p, [255.0, 140.0, 40.0], 90.0, 1.0, 7);
            let (fx, fb, fw) = (mk(under.clone()), mk(vec![0.0; w * h * 3]).with_margin([0.0; 3]), mk(vec![255.0; w * h * 3]).with_margin([255.0; 3]));
            let len = scr.fw * scr.fh * 3;
            for fr in [0usize, 60, 100, 150, 200, n - 1] {
                let (mut a, mut b, mut c) = (vec![0u8; len], vec![0u8; len], vec![0u8; len]);
                let t = fr as f64 / 30.0;
                fx.draw(&mut a, t);
                fb.draw(&mut b, t);
                fw.draw(&mut c, t);
                let m = super::super::matte(&b, &c);
                let mut opaque = 0;
                for y in 0..h {
                    for x in 0..w {
                        let i = (y + scr.oy) * scr.fw + x + scr.ox;
                        let px = &m[i * 4..i * 4 + 4];
                        opaque += (px[3] == 255) as usize;
                        for k in 0..3 {
                            let v = (px[k] as f64 * px[3] as f64 / 255.0 + under[(y * w + x) * 3 + k] * (1.0 - px[3] as f64 / 255.0)).round() as i32;
                            let d = v - a[i * 3 + k] as i32;
                            if exact {
                                assert!(d.abs() <= tol, "frame {fr}: {d}");
                            } else {
                                assert!(d <= tol + 3, "frame {fr}: {d}");
                            }
                        }
                    }
                }
                if fr == 0 {
                    assert_eq!(opaque, w * h);
                }
                if fr == n - 1 {
                    assert!(m.chunks(4).all(|p| p[3] == 0));
                }
            }
        }
    }

    #[test]
    fn small_and_edges() {
        // 小さい絵・端の火・値の端でも落ちない
        for (w, h) in [(3, 2), (60, 40)] {
            for at in [(0.0, 0.0), (w as f64, h as f64)] {
                let p = set(&[("fuel", "0.9"), ("bias", "0.9"), ("spots", "10"), ("heat", "0"), ("char", "0"), ("flame", "0"), ("smoke", "0"), ("sparks", "0")]);
                let f = Front::new(w, h, at, 270.0, &p, 1, 15.0);
                assert!(f.tc.iter().all(|t| t.is_finite()));
                let scr = Screen::new(w, h, None);
                let photo = vec![100.0; w * h * 3];
                let fx = Wildfire::new(&f, &photo, vec![0.0; w * h * 3], scr, &p, [255.0, 140.0, 40.0], 270.0, 1.0, 1);
                let _ = frames(&fx, scr, &[0, 100, 449]);
            }
        }
    }
}
