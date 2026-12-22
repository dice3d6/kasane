//! 野火のオプションの表と値（`--effect-fire-*`・紙の組・風の息・炎の色の組）。`src/effect/fire.rs` から移した（GDR-DEV-013）

use super::*;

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
    Spec { name: "se", ty: Ty::Text(""), help: "差し込む音（種類=ファイル[@倍率] をカンマで。種類は ignite（段の火）・spot（飛び火）・peak（いちばん燃えている時）・end（段の終わり）に 1 回、burn は燃えている間に繰り返す。倍率 0〜2。MP4 に入れる）" },
    Spec { name: "se-volume", ty: Ty::Num(0.0, 2.0, 1.0), help: "差し込んだ音の大きさ" },
    Spec { name: "se-follow", ty: Ty::Num(0.0, 1.0, 1.0), help: "burn の大きさを燃えている広さに合わせる強さ（0 で一定）" },
    Spec { name: "se-xfade", ty: Ty::Num(0.0, 5.0, 0.5), help: "burn の繰り返しの継ぎ目の重ね（秒）" },
    Spec { name: "se-fade-in", ty: Ty::Num(0.0, 5.0, 0.3), help: "burn の頭のフェード（秒）" },
    Spec { name: "se-fade-out", ty: Ty::Num(0.005, 5.0, 0.3), help: "burn の終わりと、動画の終わりで切れる音のフェード（秒）" },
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
];

/// 既定の値の表
pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 突風の正弦（周期の比・振幅）
pub(super) const GUSTS: [(f64, f64); 3] = [(1.0, 0.5), (0.61, 0.3), (0.37, 0.2)];
/// 終わりの最短（秒）と、広がる時間の最短（秒）
pub(super) const END_MIN: f64 = 4.0;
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
    /// 差し込む音の値と合図の表（GDR-IO-023・024）
    pub se_cfg: super::super::fire_sound::SeCfg,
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
pub(super) fn core_of(flame: [f64; 3]) -> [f64; 3] {
    let mx = flame.iter().cloned().fold(1.0, f64::max);
    flame.map(|c| c + (255.0 - c) * 0.55 * c / mx)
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
            se_cfg: super::super::fire_sound::SeCfg { volume: s.num("se-volume"), follow: s.num("se-follow"), xfade: s.num("se-xfade"), fade_in: s.num("se-fade-in"), fade_out: s.num("se-fade-out") },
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
            let l = given.unwrap_or(crate::effect::LEN_DEFAULT * n as f64);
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
                None => (sp, need.max(crate::effect::LEN.0)),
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
    pub(super) fn gust_at(&self, t: f64, phase: f64) -> (f64, f64) {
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
