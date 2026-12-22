//! 投げる動画 `--toss`（GDR-ANIM-059）: 1 組の破片（`share`）が、重力と一定の回転だけで絵から絵へ飛び、着地するたびに次の絵になる。
//! 長さの単位は評価の画素で、y は下向き。画面に収まらないときは描くときだけ縮める。

use crate::audio::rise;
use crate::effect::video::{Clip, Timing};
use crate::fit::{Shape, Target};
use crate::geom::{Ellipse, Geom};
use crate::movie::{self, FPS, FrameCfg, Open, Screen, Sink};
use crate::opts::{Set, Spec, Ty};
use crate::rng::hash01;
use crate::share::{self, Piece, Side, Tones};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::ops::Range;
use std::sync::{Arc, Mutex};

/// オプションの頭の名前
pub const PREFIX: &str = "--toss-";

/// `-n` が無いときの破片の数
pub const DEFAULT_SHAPES: usize = 60000;

/// `-a` が無いときの不透明度（薄いと下の破片の、別の絵のための色がにじむ）
pub const DEFAULT_ALPHA: f64 = 0.94;

/// 絵の数の上限（入力を含む）
pub const MAX_PICS: usize = 12;

/// 画面の既定の上限（長い辺と、画素の数。4K。GDR-ANIM-063）
const MAX_LONG: f64 = 3840.0;
const MAX_AREA: f64 = 3840.0 * 2160.0;

/// 1 枚目より前にさかのぼる長さの上限（飛行の長さの倍数）
const BACK_MAX: f64 = 3.0;

/// 裏返るときの幅の下限・コマの中でぶれを撮る割合
const THIN: f64 = 0.06;
const SHUTTER: f64 = 0.6;

/// 動画の絵の止まる長さの下限（秒。絵の既定の長さと同じ）と、細かさを見るコマの数
const HOLD_MIN: f64 = 1.2;
const LOOKS: usize = 8;

/// 乱数の鍵（回転・裏返りの数・裏返りの軸）
const KEY_SPIN: u64 = 0x746f_7373_0001;
const KEY_FLIP: u64 = 0x746f_7373_0002;
const KEY_AXIS: u64 = 0x746f_7373_0003;
/// 飛び立つ・着く時刻のばらつきと、裏返る時刻のばらつき
const KEY_UP: u64 = 0x746f_7373_0004;
const KEY_LAND: u64 = 0x746f_7373_0005;
const KEY_LEAN: u64 = 0x746f_7373_0006;

/// オプションの表（GDR-ANIM-059 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "to", ty: Ty::Text(""), help: "次の絵か動画（必ず書く。カンマで 11 枚まで。順に着地して見せる。同じ絵を何度書いてもよい）" },
    Spec { name: "dir", ty: Ty::Text("auto"), help: "飛ぶ向き。飛行ごとに down・up・right・left・hop（その場で跳ねる）をカンマで。足りなければ最後の語をくり返す。auto は最初が down・その後は hop" },
    Spec { name: "at", ty: Ty::Text(""), help: "絵ごとの表示位置（--toss-dir の代わり。入力の絵から順に「横,縦」を / で並べる。画面の % で、0,0 が左上・100,100 が右下。端でも絵は切れない。足りなければ最後の場所をくり返す。例 0,0/100,100/50,50）" },
    Spec { name: "screen", ty: Ty::Nums(1.0, 12.0, "2,2"), help: "--toss-at の画面の広さ（いちばん大きい絵の、横に何枚ぶん,縦に何枚ぶん。--aspect を付けると、その比まで広げた画面の中の % になる）" },
    Spec { name: "side", ty: Ty::Choice(&["each", "two", "one"], "each"), help: "破片の色の持ち方（each 絵ごとの色。次の色は破片が裏返って出る・two 表と裏の 2 色だけ・one 1 色のまま変わらない。少ないほど絵は粗くなる）" },
    Spec { name: "start", ty: Ty::Choice(&["fly", "rest"], "fly"), help: "1 枚目の見せ方（fly 画面の外から飛んできて、通り過ぎる一瞬だけ絵になる・rest 止まった絵から始まる）" },
    Spec { name: "sec", ty: Ty::Num(0.3, 10.0, 1.2), help: "1 回の飛行の長さ（秒）" },
    Spec { name: "hold", ty: Ty::Num(0.0, 30.0, 1.2), help: "着地して止まる長さ（秒。rest の 1 枚目と最後の絵も）。付けなければ、動画の絵では動画の残りの長さ（1.2 秒〜 --toss-video-max）" },
    Spec { name: "spread", ty: Ty::Num(0.0, 0.8, 0.5), help: "破片ごとの、飛び立つ時刻と着く時刻のばらつき（sec の倍数。0 で全部が同時。大きいほど散らばり、先に着いた破片から絵が組み上がる）" },
    Spec { name: "arc", ty: Ty::Num(0.0, 3.0, 0.25), help: "同じ高さへ跳ぶ弧の高さ（絵の高さの倍数。重力の強さが決まる。0.25 なら down の 1 枚目が弧の頂点になる。0 でまっすぐ）" },
    Spec { name: "gap", ty: Ty::Num(0.0, 1.0, 0.05), help: "絵の場所と場所の間（絵の長い辺の倍数）" },
    Spec { name: "slow", ty: Ty::Num(0.01, 1.0, 0.05), help: "1 枚目を通るときの速さ（1 でスローなし。start fly だけ）" },
    Spec { name: "slow-sec", ty: Ty::Num(0.05, 3.0, 0.35), help: "スローの効く幅（大きいほど長い。start fly だけ）" },
    Spec { name: "spin", ty: Ty::Num(0.0, 10.0, 1.0), help: "1 回の飛行で回る半回転の数の上限（破片ごとに乱数）" },
    Spec { name: "flip", ty: Ty::Num(0.0, 9.0, 3.0), help: "1 回の飛行で裏返る半回転の数の上限（破片ごとに乱数。each・two は奇数だけなので 1 以上）" },
    Spec { name: "flip-spread", ty: Ty::Num(0.0, 0.9, 0.7), help: "破片ごとの、裏返る時刻のばらつき（0 で全部が同時に真横を向く）" },
    Spec { name: "mix", ty: Ty::Num(0.0, 1.0, 0.25), help: "破片どうしの行き先の入り混じり（絵の長い辺の倍数。0 で絵の形のまま動く）" },
    Spec { name: "size", ty: Ty::Num(0.3, 3.0, 1.3), help: "破片の大きさの倍率（小さいと、破片の間に穴が見える）" },
    Spec { name: "clear", ty: Ty::Num(0.0, 3.0, 0.3), help: "着地した破片が元の絵・動画に溶けて澄む長さと、飛び立つ前に破片へ戻る長さ（秒。0 で破片のまま）" },
    Spec { name: "blur", ty: Ty::Num(1.0, 16.0, 6.0), help: "速い所で 1 コマを分けて描く数（1 でぶれなし）" },
    Spec { name: "video-start", ty: Ty::Nums(0.0, 3600.0, "0"), help: "動画の絵を、動画のどの秒から使うか（絵の順に、入力から。絵の所の値は使わない。足りなければ最後の値）" },
    Spec { name: "video-from", ty: Ty::Words(&["land", "fly"], "land"), help: "絵の順に、動画が動き出す時（land 全部の破片が着いてから・fly その絵へ飛び立ってから）" },
    Spec { name: "video-end", ty: Ty::Words(&["stop", "loop"], "stop"), help: "絵の順に、動画が尽きたときの見せ方（stop 最後のコマで止める・loop 使い始めへ戻る）" },
    Spec { name: "video-max", ty: Ty::Num(1.2, 60.0, 8.0), help: "--toss-hold を付けないとき、動画の絵で止まる長さの上限（秒）" },
    Spec { name: "video-audio", ty: Ty::Choice(&["off=none", "on"], "none"), help: "動画の絵の音を入れるか（off 入れない。none も同じ・on 絵と同じ時計で鳴り、飛んでいる間に次の絵の音へ移る）" },
    Spec { name: "video-volume", ty: Ty::Nums(0.0, 2.0, "1"), help: "絵の順に、動画の音の大きさ（0 でその絵だけ消す。足りなければ最後の値。--toss-video-audio on と）" },
    Spec { name: "video-audio-fade-in", ty: Ty::NumsAuto(0.0, 10.0, "auto"), help: "絵の順に、音のフェードインの長さ（秒。0 でなし。auto は 0.2・飛んでいる間に鳴り始めるなら着地まで。足りなければ最後の値。--toss-video-audio on と）" },
    Spec { name: "video-audio-fade-out", ty: Ty::NumsAuto(0.0, 10.0, "auto"), help: "絵の順に、音のフェードアウトの長さ（秒。音が終わる時に 0 になる。0 でなし。auto は飛び立ってから音が終わるまで・短くても 0.5・最後の絵は 1。足りなければ最後の値。--toss-video-audio on と）" },
    Spec { name: "video-audio-curve", ty: Ty::Choice(&["sine", "linear"], "sine"), help: "音のフェードの曲線（sine 入れ替わる間の力が等しい・linear 振幅がまっすぐ。--toss-video-audio on と）" },
    Spec { name: "long", ty: Ty::NumOr(240.0, 3840.0, "4K。3840 で、画素の数が 3840×2160 まで"), help: "動画の画面の長い辺（画素。整数。小さい絵も大きく描く。小さくすると速い）" },
    Spec { name: "back", ty: Ty::Color("121214"), help: "まわりの色" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 飛ぶ向き（隣のマスへの列と行）
fn step(w: &str) -> Option<(i32, i32)> {
    Some(match w {
        "down" => (0, 1),
        "up" => (0, -1),
        "right" => (1, 0),
        "left" => (-1, 0),
        "hop" => (0, 0),
        _ => return None,
    })
}

/// 音のオプション（`--toss-video-audio` と一緒に使う）
const AUDIO: [&str; 4] = ["video-volume", "video-audio-fade-in", "video-audio-fade-out", "video-audio-curve"];

/// おまかせのフェード（秒）: 着地して鳴り始める音の入り・終わりの短いほうの限り・最後の絵の終わり
const FADE_IN: f64 = 0.2;
const FADE_OUT_MIN: f64 = 0.5;
const FADE_OUT_LAST: f64 = 1.0;

/// 絵 1 枚の音の鳴らし方（GDR-IO-029。秒。時刻は出力の頭から）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    /// 動画のどこから使うか・1 周の長さ・くり返すか
    pub start: f64,
    pub lap: f64,
    pub looped: bool,
    /// 鳴り始める時と終わる時・フェードの長さ
    pub begin: f64,
    pub end: f64,
    pub fade: (f64, f64),
    pub volume: f64,
    pub sine: bool,
}

impl Voice {
    /// 出力の時刻 t での大きさ
    pub fn gain(&self, t: f64) -> f64 {
        if t < self.begin || t >= self.end {
            return 0.0;
        }
        let g = |d: f64, len: f64| if len > 0.0 { rise(d / len, self.sine) } else { 1.0 };
        self.volume * g(t - self.begin, self.fade.0) * g(self.end - t, self.fade.1)
    }
}

/// 動画の絵の使い方（GDR-ANIM-060）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Movie {
    pub dur: f64,
    pub start: f64,
    /// 飛び立つ時から動かす（false は着いてから）
    pub fly: bool,
    pub looped: bool,
}

/// 表から読んだ値
#[derive(Clone, Debug, PartialEq)]
pub struct Cfg {
    pub to: Vec<String>,
    /// 飛行ごとの向き
    pub steps: Vec<(i32, i32)>,
    /// 絵ごとの表示位置（0〜1。--toss-at のとき）と、そのときの画面の広さ（絵の何枚ぶん）
    pub at: Option<Vec<(f64, f64)>>,
    pub room: (f64, f64),
    pub side: Side,
    pub rest: bool,
    /// 1 回の飛行と、絵ごとの止まる長さ（コマ）
    pub fly: usize,
    pub holds: Vec<usize>,
    /// 絵ごとの、動画の使い方（絵は None）
    pub movies: Vec<Option<Movie>>,
    pub spread: f64,
    pub arc: f64,
    pub gap: f64,
    pub slow: f64,
    pub slow_sec: f64,
    pub spin: u32,
    pub flip: u32,
    pub flip_spread: f64,
    pub mix: f64,
    pub size: f64,
    pub blur: usize,
    /// 元の絵に溶ける長さ（秒。GDR-ANIM-062）
    pub clear: f64,
    /// 画面の長い辺（--toss-long。None は絵の大きさのまま、MAX_LONG まで）
    pub long: Option<f64>,
    pub back: [f64; 3],
}

impl Cfg {
    pub fn from(s: &Set) -> Result<Cfg, String> {
        if s.str("to").trim().is_empty() {
            return Err("--toss は --toss-to 絵,絵…（次の絵）と一緒に使います".into());
        }
        let to = s.words("to");
        if to.iter().any(|x| x.is_empty()) {
            return Err(format!("--toss-to に空の名前があります（絵をカンマで並べます。名前にカンマのある絵は使えません）: {}", s.str("to")));
        }
        if to.len() >= MAX_PICS {
            return Err(format!("--toss-to は {} 枚までです: {} 枚", MAX_PICS - 1, to.len()));
        }
        let dirs = s.words("dir");
        let mut steps = Vec::new();
        if dirs == ["auto"] {
            steps.push((0, 1));
            steps.resize(to.len(), (0, 0));
        } else {
            for d in &dirs {
                steps.push(step(d).ok_or_else(|| format!("--toss-dir は auto か、down・up・right・left・hop をカンマで並べます: {}", s.str("dir")))?);
            }
            if steps.len() > to.len() {
                return Err(format!("--toss-dir の数（{}）が、飛行の数（--toss-to の {} 枚）より多くあります", steps.len(), to.len()));
            }
            steps.resize(to.len(), steps[steps.len() - 1]);
        }
        let mut at = None;
        if s.is_given("at") {
            if s.is_given("dir") {
                return Err("--toss-at と --toss-dir は一緒に使えません（どちらも絵の場所を決めます）".into());
            }
            let bad = || format!("--toss-at は「横,縦」（0〜100）を / で並べます（例 0,0/100,100/50,50）: {}", s.str("at"));
            let mut v = Vec::new();
            for p in s.str("at").split('/') {
                let n: Vec<f64> = p.split(',').map(|x| x.trim().parse::<f64>().ok().filter(|x| (0.0..=100.0).contains(x)).ok_or_else(bad)).collect::<Result<_, _>>()?;
                let [x, y] = n[..] else { return Err(bad()) };
                v.push((x / 100.0, y / 100.0));
            }
            if v.len() > to.len() + 1 {
                return Err(format!("--toss-at の数（{}）が、絵の数（入力を入れて {} 枚）より多くあります", v.len(), to.len() + 1));
            }
            v.resize(to.len() + 1, v[v.len() - 1]);
            at = Some(v);
        } else if s.is_given("screen") {
            return Err("--toss-screen は --toss-at と一緒に使います".into());
        }
        let [rx, ry] = s.nums("screen")[..] else {
            return Err(format!("--toss-screen は「横,縦」の 2 つの数です（例 2,1）: {}", s.str("screen")));
        };
        for k in ["spin", "flip", "blur", "long"] {
            if s.is_given(k) && s.num(k).fract() != 0.0 {
                return Err(format!("{PREFIX}{k} は整数です: {}", s.num(k)));
            }
        }
        let side = match s.str("side") {
            "two" => Side::Two,
            "one" => Side::One,
            _ => Side::Each,
        };
        if side != Side::One && s.num("flip") < 1.0 {
            return Err(format!("--toss-flip 0 は --toss-side one と一緒に使います（{} は、裏返って次の絵の色を出す）", s.str("side")));
        }
        let rest = s.str("start") == "rest";
        if rest && let Some(k) = ["slow", "slow-sec"].iter().find(|k| s.is_given(k)) {
            return Err(format!("{PREFIX}{k} は --toss-start fly と一緒に使います（rest には通り過ぎる絵が無い）"));
        }
        let f = |k: &str| ((s.num(k) * FPS).round() as usize).max(1);
        let (holds, movies) = (vec![f("hold"); to.len() + 1], vec![None; to.len() + 1]);
        Ok(Cfg { to, steps, at, room: (rx, ry), side, rest, fly: f("sec"), holds, movies, spread: s.num("spread"), arc: s.num("arc"), gap: s.num("gap"), slow: s.num("slow"), slow_sec: s.num("slow-sec"), spin: s.num("spin") as u32, flip: s.num("flip") as u32, flip_spread: s.num("flip-spread"), mix: s.num("mix"), size: s.num("size"), blur: s.num("blur") as usize, clear: s.num("clear"), long: s.is_given("long").then(|| s.num("long")), back: s.color("back") })
    }

    /// 1 枚目を通り過ぎる飛行の、時刻 t の 1 コマで進む秒（1 枚目の前後でゆっくり）
    fn pace(&self, t: f64) -> f64 {
        (self.slow + (t.abs() / self.slow_sec).powf(1.6)).min(1.0) / FPS
    }

    /// 1 枚目を通り過ぎる飛行の、1 枚目ちょうどから着くまでのコマ（時刻と、進む秒）
    fn passing(&self) -> Vec<(f64, f64)> {
        let len = self.fly as f64 / FPS;
        let (mut t, mut o) = (0.0, Vec::new());
        while t < len - 1e-9 {
            let d = self.pace(t).min(len - t);
            o.push((t, d));
            t += d;
        }
        o
    }

    /// 動画の絵の検査（ファイルは開かない）。movie は、絵の番号ごとの、動画か
    pub fn check_movies(&self, s: &Set, movie: &[bool]) -> Result<(), String> {
        if !movie.contains(&true) {
            return match ["video-start", "video-from", "video-end", "video-max", "video-audio"].iter().chain(&AUDIO).find(|k| s.is_given(k)) {
                Some(k) => Err(format!("{PREFIX}{k} は動画の絵（入力か --toss-to の .mp4・.mov・.m4v）と一緒に使います")),
                None => Ok(()),
            };
        }
        if self.side != Side::Each {
            return Err(format!("--toss-side {} は動画の絵と一緒に使えません（ほかの絵と色を分け合うと、コマごとに色を替えられません）", s.str("side")));
        }
        if s.str("video-audio") == "none" && let Some(k) = AUDIO.iter().find(|k| s.is_given(k)) {
            return Err(format!("{PREFIX}{k} は --toss-video-audio on と一緒に使います"));
        }
        let fades = |k| (k, s.nums_auto(k).len());
        for (k, n) in [("video-volume", s.nums("video-volume").len()), fades("video-audio-fade-in"), fades("video-audio-fade-out"), ("video-start", s.nums("video-start").len()), ("video-from", s.words("video-from").len()), ("video-end", s.words("video-end").len())] {
            if n > movie.len() {
                return Err(format!("{PREFIX}{k} の数（{n}）が、絵の数（入力を入れて {} 枚）より多くあります", movie.len()));
            }
        }
        if s.is_given("video-max") && s.is_given("hold") {
            return Err("--toss-video-max は --toss-hold と一緒に使えません（--toss-hold は動画の絵の止まる長さも決めます）".into());
        }
        Ok(())
    }

    /// 絵ごとの動画の長さ（秒。絵は None）から、使い方と止まる長さを決める。返すのは、止まる長さを上限で切った絵の番号と、動画の残りの秒
    pub fn set_movies(&mut self, s: &Set, durs: &[Option<f64>]) -> Result<Vec<(usize, f64)>, String> {
        let (starts, froms, ends, max) = (s.nums("video-start"), s.words("video-from"), s.words("video-end"), s.num("video-max"));
        let mut cut = Vec::new();
        for (k, dur) in durs.iter().enumerate() {
            let Some(dur) = *dur else { continue };
            let m = Movie { dur, start: starts[k.min(starts.len() - 1)], fly: froms[k.min(froms.len() - 1)] == "fly", looped: ends[k.min(ends.len() - 1)] == "loop" };
            if m.start + 1.0 / FPS > dur {
                return Err(format!("--toss-video-start の {} 枚目の {} 秒が、動画の長さ {dur:.2} 秒より前ではありません", k + 1, m.start));
            }
            self.movies[k] = Some(m);
            if !s.is_given("hold") {
                // 飛ぶ間に動いた分は、着いたときにはもう済んでいる（止まった絵から始まる 1 枚目は飛ばずに見える）
                let flown = match k {
                    _ if !m.fly || k == 0 => 0,
                    1 if !self.rest => self.passing().len(),
                    _ => self.fly,
                };
                let left = dur - m.start - flown as f64 / FPS;
                self.holds[k] = (left.clamp(HOLD_MIN, max) * FPS).round() as usize;
                if left > max + 0.5 / FPS && (k > 0 || self.rest) {
                    cut.push((k, left));
                }
            }
        }
        Ok(cut)
    }

    /// 動画の絵 k の、細かさを見る時刻（動画の頭から。見せる間から等間隔に）
    pub fn looks(&self, k: usize) -> Vec<f64> {
        let Some(m) = self.movies[k] else { return Vec::new() };
        let span = ((self.holds[k] + self.fly) as f64 / FPS).min(m.dur - m.start);
        (0..LOOKS).map(|j| m.start + span * j as f64 / LOOKS as f64).collect()
    }
}

/// 1 コマを分けて描く帯の高さ（画素）
const STRIP: usize = 64;

/// 1 コマの時刻
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// 絵 k が、できている
    Still(usize),
    /// 飛行 k の時刻 t（秒。1 枚目より前は負）と、次のコマまでに進む秒
    Fly(usize, f64, f64),
}

/// 動画の絵の色: 使うコマごとの破片の色と、出力のコマごとの、その番号
#[derive(Default)]
struct Reel {
    tones: Vec<Vec<[u8; 3]>>,
    of: Vec<u32>,
}

/// 元の絵（画面に映る大きさの RGB。GDR-ANIM-062）
pub enum Real {
    Photo(Vec<u8>),
    /// 動画と、いま描いている組のコマ（出力のコマの番号ごと）
    Movie(Mutex<(Clip, HashMap<usize, Arc<Vec<u8>>>)>),
}

impl Real {
    pub fn movie(c: Clip) -> Real {
        Real::Movie(Mutex::new((c, HashMap::new())))
    }

    /// 出力のコマ f の絵を use_ に渡す。動画は、並べて描く組のコマ group のうち入り用なもの（need）を時刻の順に読んで置く。
    /// 錠は 1 つで、番を待たせないので、読めないときも誤りで戻る（待ち続けない）
    fn with(&self, f: usize, group: Range<usize>, need: impl Fn(usize) -> bool, use_: impl FnOnce(&[u8])) -> Result<(), String> {
        match self {
            Real::Photo(p) => use_(p),
            Real::Movie(m) => {
                let mut m = m.lock().unwrap();
                let (clip, have) = &mut *m;
                if !have.contains_key(&f) {
                    have.retain(|j, _| group.contains(j));
                    for j in group.filter(|&j| need(j)) {
                        have.insert(j, clip.at(j as f64 / FPS)?.1);
                    }
                }
                let p = have[&f].clone();
                drop(m);
                use_(&p);
            }
        }
        Ok(())
    }
}

/// 場面: 破片と、絵ごとの場所
pub struct Scene {
    v: Vec<Piece>,
    /// 絵ごとの、動画の色（絵は None）
    reels: Vec<Option<Reel>>,
    /// 絵ごとの、元の絵（溶けないなら None）
    pub reals: Vec<Option<Real>>,
    sizes: Vec<(usize, usize)>,
    c: share::Cfg,
    cfg: Cfg,
    /// 絵の左上（まわりの間を含む画面の左上から）
    at: Vec<(f64, f64)>,
    /// マスの高さ・画面の大きさ（縮める前）
    cell_h: f64,
    w: f64,
    h: f64,
}

/// 画面: 縮める倍率と、場面の左上の場所
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub k: f64,
    pub w: usize,
    pub h: usize,
    ox: f64,
    oy: f64,
}

impl Scene {
    /// sizes は絵の大きさ（評価の画素）。aspect は画面の比（表示位置を指定したとき、その比まで広げた中に置く）
    pub fn new(v: Vec<Piece>, sizes: &[(usize, usize)], c: share::Cfg, cfg: Cfg, aspect: Option<(usize, usize)>) -> Scene {
        let (reels, reals, own) = (sizes.iter().map(|_| None).collect(), sizes.iter().map(|_| None).collect(), sizes.to_vec());
        let most = |f: fn(&(usize, usize)) -> usize| sizes.iter().map(f).max().unwrap_or(1) as f64;
        let gap = cfg.gap * most(|s| s.0.max(s.1));
        let (cw, ch) = (most(|s| s.0) + gap, most(|s| s.1) + gap);
        if let Some(p) = &cfg.at {
            let (mut w, mut h) = (cw * cfg.room.0, ch * cfg.room.1);
            if let Some((a, b)) = aspect {
                let r = a as f64 / b as f64;
                (w, h) = (w.max(h * r), h.max(w / r));
            }
            // 0 なら左か上の端・1 なら右か下の端に付く（間の半分だけ空ける）
            let at = p.iter().zip(sizes).map(|(p, s)| (gap / 2.0 + p.0 * (w - gap - s.0 as f64), gap / 2.0 + p.1 * (h - gap - s.1 as f64))).collect();
            return Scene { v, reels, reals, sizes: own, c, cfg, at, cell_h: ch, w, h };
        }
        let mut cells = vec![(0i32, 0i32)];
        for d in &cfg.steps {
            let l = cells[cells.len() - 1];
            cells.push((l.0 + d.0, l.1 + d.1));
        }
        let ends = |f: fn(&(i32, i32)) -> i32| (cells.iter().map(f).min().unwrap(), cells.iter().map(f).max().unwrap());
        let ((x0, x1), (y0, y1)) = (ends(|c| c.0), ends(|c| c.1));
        let at = cells.iter().zip(sizes).map(|(c, s)| (((c.0 - x0) as f64 + 0.5) * cw - s.0 as f64 / 2.0, ((c.1 - y0) as f64 + 0.5) * ch - s.1 as f64 / 2.0)).collect();
        Scene { v, reels, reals, sizes: own, c, cfg, at, cell_h: ch, w: (x1 - x0 + 1) as f64 * cw, h: (y1 - y0 + 1) as f64 * ch }
    }

    /// 絵 k の動画が動き出す、出力の時刻（秒）
    fn begin(&self, times: &[At], k: usize, m: &Movie) -> f64 {
        let first = |f: &dyn Fn(&At) -> bool| times.iter().position(f).unwrap_or(0) as f64 / FPS;
        match (k, m.fly) {
            (0, false) if !self.cfg.rest => first(&|a| matches!(a, At::Fly(0, t, _) if *t >= -self.cfg.slow_sec)),
            (0, _) => 0.0,
            (_, false) => first(&|a| *a == At::Still(k)),
            (_, true) => first(&|a| matches!(a, At::Fly(g, t, _) if *g + 1 == k && *t >= 0.0)),
        }
    }

    /// 動画の絵の時刻の決め方（絵は None）
    pub fn timing(&self, times: &[At], k: usize) -> Option<Timing> {
        self.cfg.movies[k].as_ref().map(|m| Timing { start: m.start, begin: self.begin(times, k, m), looped: m.looped })
    }

    /// 動画の絵 k の音の鳴らし方（絵は None。GDR-IO-029）。鳴る間が無ければ None
    pub fn voice(&self, times: &[At], k: usize, s: &Set) -> Option<Voice> {
        let m = self.cfg.movies[k].as_ref()?;
        let tm = self.timing(times, k)?;
        let sec = |i: usize| i as f64 / FPS;
        let first = |f: &dyn Fn(&At) -> bool| times.iter().position(f).map(sec);
        let all = sec(times.len());
        // 1 枚目を通り過ぎるときは、1 枚目ちょうどの時が、絵がそろう時で、崩れ始める時
        let pass = (k == 0 && !self.cfg.rest).then(|| first(&|a| matches!(a, At::Fly(0, t, _) if *t >= 0.0))).flatten();
        let ready = pass.or_else(|| first(&|a| *a == At::Still(k))).unwrap_or(0.0);
        let leave = pass.or_else(|| first(&|a| matches!(a, At::Fly(g, ..) if *g == k)));
        let lap = m.dur - m.start;
        let next = first(&|a| *a == At::Still(k + 1)).unwrap_or(all);
        let end = if m.looped { next } else { next.min(tm.begin + lap) };
        let len = end - tm.begin;
        if len <= 0.0 {
            return None;
        }
        let at = |v: Vec<Option<f64>>| v[k.min(v.len() - 1)];
        let fi = at(s.nums_auto("video-audio-fade-in")).unwrap_or(if tm.begin < ready { ready - tm.begin } else { FADE_IN });
        let fo = at(s.nums_auto("video-audio-fade-out")).unwrap_or(leave.map_or(FADE_OUT_LAST, |l| (end - l).max(FADE_OUT_MIN)));
        let vol = s.nums("video-volume");
        Some(Voice { start: m.start, lap, looped: m.looped, begin: tm.begin, end, fade: (fi.min(len), fo.min(len)), volume: vol[k.min(vol.len() - 1)], sine: s.str("video-audio-curve") == "sine" })
    }

    /// 出力のコマごとの、元の絵の混ざる割合（0 破片だけ・1 元の絵だけ。GDR-ANIM-062）。
    /// 止まっている間の始めと終わりのコマは破片だけ。出力の頭と終わりは澄んだまま
    pub fn shown(&self, times: &[At]) -> Vec<f64> {
        let n = self.cfg.clear * FPS;
        let mut o = vec![0.0; times.len()];
        let mut a = 0;
        while a < times.len() && n > 0.0 {
            let b = (a..times.len()).find(|&j| times[j] != times[a]).unwrap_or(times.len());
            if matches!(times[a], At::Still(_)) {
                for (j, o) in o.iter_mut().enumerate().take(b).skip(a) {
                    let up = if a == 0 { 1.0 } else { (j - a) as f64 / n };
                    let down = if b == times.len() { 1.0 } else { (b - 1 - j) as f64 / n };
                    let u = up.min(down).min(1.0);
                    *o = u * u * (3.0 - 2.0 * u);
                }
            }
            a = b;
        }
        o
    }

    /// 絵 k の、画面での場所と大きさ（画素）
    pub fn frame_of(&self, v: &View, k: usize) -> (i64, i64, usize, usize) {
        let ((x, y), (w, h)) = (self.at[k], self.sizes[k]);
        let len = |a: usize| ((a as f64 * v.k).round() as usize).max(1);
        ((x * v.k + v.ox).round() as i64, (y * v.k + v.oy).round() as i64, len(w), len(h))
    }

    /// 元の絵 px（frame_of の大きさ）だけの画面
    fn real(&self, v: &View, k: usize, px: &[u8], out: &mut Vec<u8>) {
        let back = self.cfg.back.map(|c| c.round() as u8);
        out.clear();
        (0..v.w * v.h).for_each(|_| out.extend_from_slice(&back));
        let (x, y, w, h) = self.frame_of(v, k);
        // 画素に丸めた分だけ、画面の外に出ることがある
        let (a, b) = ((-x).max(0) as usize, (v.w as i64 - x).clamp(0, w as i64) as usize);
        for j in 0..h {
            let q = y + j as i64;
            if (0..v.h as i64).contains(&q) && a < b {
                let to = (q as usize * v.w + (x + a as i64) as usize) * 3;
                out[to..to + (b - a) * 3].copy_from_slice(&px[(j * w + a) * 3..(j * w + b) * 3]);
            }
        }
    }

    /// 絵 k（w×h）の、見える間のコマの色を全部解いて持つ。同じコマは 1 回だけ解き、元の絵だけのコマ（shown が 1）は解かない
    pub fn load(&mut self, times: &[At], shown: &[f64], k: usize, (w, h): (usize, usize), clip: &mut Clip) -> Result<usize, String> {
        let end = times.iter().rposition(|a| matches!(a, At::Still(j) | At::Fly(j, ..) if *j == k)).map_or(0, |e| e + 1);
        let tn = Tones::new(&self.v, k, w, h, &self.c);
        let mut r = Reel::default();
        let mut seen: HashMap<u64, u32> = HashMap::new();
        let mut wait: Vec<Arc<Vec<u8>>> = Vec::new();
        for (f, &u) in shown.iter().enumerate().take(end) {
            if u == 1.0 {
                r.of.push(seen.len().saturating_sub(1) as u32);
                continue;
            }
            let (t, px) = clip.at(f as f64 / FPS)?;
            let n = seen.len() as u32;
            let i = *seen.entry(t.to_bits()).or_insert(n);
            r.of.push(i);
            if i == n {
                wait.push(px);
            }
            if wait.len() == self.c.threads.max(1) {
                r.tones.extend(share::over(&wait, self.c.threads, |px| tn.solve(px)));
                wait.clear();
            }
        }
        r.tones.extend(share::over(&wait, self.c.threads, |px| tn.solve(px)));
        let n = r.tones.len();
        self.reels[k] = Some(r);
        Ok(n)
    }

    /// 出力のコマ f での、破片 i の絵 k の色
    fn tone(&self, i: usize, k: usize, f: usize) -> [f64; 3] {
        match &self.reels[k] {
            Some(r) => r.tones[r.of[f.min(r.of.len() - 1)] as usize][i].map(f64::from),
            None => self.v[i].colors[self.cfg.side.face(k)],
        }
    }

    /// 画面の大きさ。--toss-long（なければ 4K。画素の数でも縛る）を超えないいちばん大きい所まで、場面ごと縮めるか広げる（GDR-ANIM-063）
    pub fn view(&self, aspect: Option<(usize, usize)>) -> View {
        let scr = |k: f64| Screen::new(((self.w * k).round() as usize).max(1), ((self.h * k).round() as usize).max(1), aspect);
        // 倍率は丸める前の長さで決める（丸めた後の長さで決めると、16:9 が 1920×1078 のような半端な大きさになる）
        let r = aspect.map(|(a, b)| a as f64 / b as f64);
        let (w, h) = r.map_or((self.w, self.h), |r| (self.w.max(self.h * r), self.h.max(self.w / r)));
        let (max, area) = self.cfg.long.map_or((MAX_LONG, MAX_AREA), |l| (l, f64::INFINITY));
        let mut k = (max / w.max(h)).min((area / (w * h)).sqrt());
        let mut s = scr(k);
        // 切り上げで上限を超えることがある
        while s.fw.max(s.fh) as f64 > max || (s.fw * s.fh) as f64 > area {
            k *= 0.9998;
            s = scr(k);
        }
        View { k, w: s.fw, h: s.fh, ox: (s.fw as f64 - self.w * k) / 2.0, oy: (s.fh as f64 - self.h * k) / 2.0 }
    }

    /// 1 回の飛行の長さ（秒）と、重力（画素 ÷ 秒²）
    fn flight(&self) -> (f64, f64) {
        let t = self.cfg.fly as f64 / FPS;
        (t, 8.0 * self.cfg.arc * self.cell_h / (t * t))
    }

    /// 破片 i の、絵 k での場所と向き
    fn spot(&self, i: usize, k: usize) -> (f64, f64, f64) {
        let s = self.v[i].spots[k];
        (s.x + self.at[k].0, s.y + self.at[k].1, s.a)
    }

    /// 1 枚目を通り過ぎる飛行か（その前から飛んでいる）
    fn passing(&self, g: usize) -> bool {
        g == 0 && !self.cfg.rest
    }

    fn rand(&self, key: u64, i: usize, g: usize) -> f64 {
        hash01(self.c.seed ^ key, i as u64, g as u64)
    }

    /// 破片 i が、飛行 g で飛び立つ時刻と着く時刻。1 枚目を通り過ぎる飛行は、全部が時刻 0 に 1 枚目の場所にある
    fn window(&self, i: usize, g: usize) -> (f64, f64) {
        let (len, s) = (self.flight().0, self.cfg.spread);
        let r = |key: u64| self.rand(key, i, g) * s * len;
        if self.passing(g) { (0.0, len - r(KEY_LAND)) } else { (r(KEY_UP) / 2.0, len - r(KEY_LAND) / 2.0) }
    }

    /// 破片 i の、飛行 g の時刻 t の進み（0 飛び立つ・1 着く。通り過ぎる飛行の 1 枚目より前は負）
    fn progress(&self, i: usize, g: usize, t: f64) -> f64 {
        let (s, e) = self.window(i, g);
        ((t - s) / (e - s)).clamp(if self.passing(g) { f64::NEG_INFINITY } else { 0.0 }, 1.0)
    }

    /// 破片 i の、飛行 g の時刻 t の場所。飛んでいる間は、最初の速さと重力だけで決まる
    fn place(&self, i: usize, g: usize, t: f64) -> (f64, f64) {
        let gr = self.flight().1;
        let (a, b) = (self.spot(i, g), self.spot(i, g + 1));
        let u = self.progress(i, g, t);
        if u == 1.0 {
            return (b.0, b.1);
        }
        let (s, e) = self.window(i, g);
        let len = e - s;
        let t = u * len;
        (a.0 + (b.0 - a.0) * t / len, a.1 + ((b.1 - a.1) / len - gr * len / 2.0) * t + gr * t * t / 2.0)
    }

    /// 破片 i の、飛行 g の時刻 t の図形（場面の座標）。f は出力のコマ（動画の絵の色を選ぶ）
    fn shape(&self, i: usize, g: usize, t: f64, f: usize) -> Shape {
        let p = &self.v[i];
        let r = |key: u64| self.rand(key, i, g);
        let (x, y) = self.place(i, g, t);
        let u = self.progress(i, g, t);
        // 180 度回しても同じ形なので、向きの差は ±90 度に寄せる
        let (a, b) = (self.spot(i, g).2, self.spot(i, g + 1).2);
        let d = (b - a) - ((b - a) / PI).round() * PI;
        let spin = (r(KEY_SPIN) * (2 * self.cfg.spin + 1) as f64).floor() - self.cfg.spin as f64;
        let one = self.cfg.side == Side::One;
        let flip = if one { (r(KEY_FLIP) * (self.cfg.flip + 1) as f64).floor() } else { 1.0 + 2.0 * (r(KEY_FLIP) * self.cfg.flip.div_ceil(2) as f64).floor() };
        // 裏返る時刻を破片ごとに早めるか遅らせる。そろえると、真ん中で全部が真横を向いて画面が暗くなる
        let lean = (2.0 * r(KEY_LEAN) - 1.0) * self.cfg.flip_spread;
        let turn = u + lean * u * (1.0 - u.max(0.0));
        let co = (PI * flip * turn).cos();
        let q = co.abs().max(THIN);
        let (qx, qy) = if r(KEY_AXIS) < 0.5 { (q, 1.0) } else { (1.0, q) };
        let e = Ellipse { x, y, rx: p.rx * qx, ry: p.ry * qy, a: a + (d + spin * PI) * u };
        Shape { e: share::geom(self.c.rect, e), color: self.tone(i, if co >= 0.0 { g } else { g + 1 }, f), delta: 0.0 }
    }

    /// 全部の破片が、飛行 0 の時刻 t に画面の外にあるか
    fn clear(&self, v: &View, t: f64) -> bool {
        (0..self.v.len()).all(|i| {
            let (x, y) = self.place(i, 0, t);
            let (x, y) = (x * v.k + v.ox, y * v.k + v.oy);
            let r = self.v[i].rx.hypot(self.v[i].ry) * v.k + 1.0;
            x < -r || y < -r || x > v.w as f64 + r || y > v.h as f64 + r
        })
    }

    /// コマの並び。2 つ目は、破片が画面に残ったまま始まるか
    pub fn times(&self, v: &View) -> (Vec<At>, bool) {
        let c = &self.cfg;
        let len = self.flight().0;
        let mut o = Vec::new();
        let mut cut = false;
        let holds = |o: &mut Vec<At>, k: usize| o.extend(std::iter::repeat_n(At::Still(k), c.holds[k]));
        // 等しい刻みの飛行。着地のコマは止まっている絵
        let even = |o: &mut Vec<At>, g: usize| o.extend((1..c.fly).map(|i| At::Fly(g, i as f64 / FPS, 1.0 / FPS)));
        if c.rest {
            holds(&mut o, 0);
            even(&mut o, 0);
        } else {
            // 1 枚目（時刻 0）をちょうど通り、その前後をゆっくりにする
            let mut before = Vec::new();
            let mut t = 0.0;
            loop {
                let d = c.pace(t);
                t -= d;
                before.push(At::Fly(0, t, d));
                if self.clear(v, t) {
                    break;
                }
                if t < -BACK_MAX * len {
                    cut = true;
                    break;
                }
            }
            o.extend(before.into_iter().rev());
            o.extend(c.passing().into_iter().map(|(t, d)| At::Fly(0, t, d)));
        }
        holds(&mut o, 1);
        for g in 1..c.steps.len() {
            even(&mut o, g);
            holds(&mut o, g + 1);
        }
        (o, cut)
    }

    /// 破片を、画面の場所に置いて重ねる順に並べる
    fn layer(&self, v: &View, at: impl Fn(usize) -> Shape) -> Vec<Shape> {
        (0..self.v.len())
            .map(|i| {
                let s = at(i);
                let (Geom::Rect(e) | Geom::Ellipse(e)) = s.e else { unreachable!("破片は長方形か楕円") };
                let e = Ellipse { x: e.x * v.k + v.ox, y: e.y * v.k + v.oy, rx: e.rx * v.k, ry: e.ry * v.k, a: e.a };
                Shape { e: share::geom(self.c.rect, e), ..s }
            })
            .collect()
    }

    /// 絵 k ができているコマ（f は出力のコマ）
    fn still(&self, v: &View, k: usize, f: usize) -> Vec<Vec<Shape>> {
        vec![self.layer(v, |i| {
            let s = self.v[i].shape(k, &self.c);
            Shape { e: s.e.moved(self.at[k].0, self.at[k].1, 0.0), color: self.tone(i, k, f), ..s }
        })]
    }

    /// 飛んでいるコマ。速い所は分けて描いて平均する
    fn flying(&self, v: &View, (g, at, d): (usize, f64, f64), f: usize) -> Vec<Vec<Shape>> {
        let n = ((self.cfg.blur as f64 * d * FPS).round() as usize).max(1);
        (0..n).map(|k| self.layer(v, |i| self.shape(i, g, at + d * SHUTTER * k as f64 / n as f64, f))).collect()
    }

    /// 1 コマを描く: layers（破片の並び）をそれぞれ重ねて平均する。画面を横の帯に分けて描き、作業用の領域を帯の大きさで済ませる（GDR-PERF-003）。
    /// put は帯の色を上から順に受け取る
    fn draw(&self, v: &View, layers: &[Vec<Shape>], mut put: impl FnMut(&[f64])) {
        // 帯ごとの、掛かる破片の番号（重ねる順のまま）
        let bins: Vec<Vec<Vec<u32>>> = layers
            .iter()
            .map(|l| {
                let mut o = vec![Vec::new(); v.h.div_ceil(STRIP)];
                for (i, s) in l.iter().enumerate() {
                    let b = s.e.bbox();
                    let (y0, y1) = (b[1].floor().max(0.0) as usize, b[3].ceil().clamp(0.0, v.h as f64) as usize);
                    if y0 < y1 {
                        o[y0 / STRIP..=(y1 - 1) / STRIP].iter_mut().for_each(|q| q.push(i as u32));
                    }
                }
                o
            })
            .collect();
        let mut t = Target::canvas(v.w, STRIP.min(v.h), self.c.alpha);
        let mut cur = vec![0.0; t.w * t.h * 3];
        let mut sum = vec![0.0; if layers.len() > 1 { cur.len() } else { 0 }];
        for (b, top) in (0..v.h).step_by(STRIP).enumerate() {
            t.h = STRIP.min(v.h - top);
            let len = t.w * t.h * 3;
            sum.fill(0.0);
            for (l, bins) in layers.iter().zip(&bins) {
                cur.as_chunks_mut::<3>().0.iter_mut().for_each(|p| *p = self.cfg.back);
                bins[b].iter().for_each(|&i| t.apply_strip(&mut cur, top, &l[i as usize], self.c.alpha));
                sum.iter_mut().zip(&cur).for_each(|(s, c)| *s += c);
            }
            if layers.len() > 1 {
                cur.iter_mut().zip(&sum).for_each(|(c, s)| *c = *s / layers.len() as f64);
            }
            put(&cur[..len]);
        }
    }

    /// 1 コマを 8 bit の RGB にする
    fn render(&self, v: &View, layers: &[Vec<Shape>], out: &mut Vec<u8>) {
        out.clear();
        self.draw(v, layers, |p| out.extend(p.iter().map(|c| c.round().clamp(0.0, 255.0) as u8)));
    }
}

/// 動画を書く
pub fn write<S: Sink>(sc: &Scene, v: &View, times: &[At], shown: &[f64], fc: &FrameCfg, open: impl Open<S>) -> Result<S::Out, String> {
    // 1 コマの領域: 8 bit の画面と元の絵 2 枚・帯・動きのぶれの枚数ぶんの破片
    let per = (v.w * v.h * 9 + v.w * STRIP * 49 + sc.v.len() * sc.cfg.blur.max(1) * (size_of::<Shape>() + 8)) as u64;
    // 絵の止まっているコマは 1 回描いて写す（動画の絵はコマごとに描く）
    let ks: Vec<usize> = (0..sc.at.len()).collect();
    let stills = share::over(&ks, movie::frame_workers(fc, per, ks.len()).0, |&k| {
        let mut out = Vec::new();
        if sc.reels[k].is_none() {
            sc.render(v, &sc.still(v, k, 0), &mut out);
        }
        out
    });
    let mut mov = open(v.w, v.h, times.len()).map_err(|e| e.to_string())?;
    // 働き手ごとの、コマと、溶けるコマで混ぜる元の絵
    let mut works: Vec<(Vec<u8>, Vec<u8>)> = vec![Default::default(); movie::frame_workers(fc, per, times.len()).0];
    // 並べて描く組の大きさ（push_frames は働き手の数ずつ、頭から順に組にする）
    let team = works.len();
    movie::push_frames(
        &mut mov,
        times.len(),
        &mut works,
        |(out, r), f| {
            let real = |k: usize, out: &mut Vec<u8>| {
                let g = f - f % team;
                let need = |j: usize| times[j] == times[f] && shown[j] > 0.0;
                sc.reals[k].as_ref().ok_or("元の絵がありません")?.with(f, g..(g + team).min(times.len()), need, |px| sc.real(v, k, px, out))
            };
            match times[f] {
                At::Still(k) if shown[f] == 1.0 => real(k, out)?,
                At::Still(k) if sc.reels[k].is_some() => sc.render(v, &sc.still(v, k, f), out),
                At::Still(k) => out.clone_from(&stills[k]),
                At::Fly(g, at, d) => sc.render(v, &sc.flying(v, (g, at, d), f), out),
            }
            if let (At::Still(k), true) = (times[f], shown[f] > 0.0 && shown[f] < 1.0) {
                real(k, r)?;
                out.iter_mut().zip(&*r).for_each(|(a, &b)| *a = (*a as f64 + (b as f64 - *a as f64) * shown[f]).round() as u8);
            }
            Ok(())
        },
        |w| &w.0,
    )?;
    mov.finish().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::share::{Pic, tests::pic};

    fn cfg(s: &str) -> Result<Cfg, String> {
        let mut d = defaults();
        let mut it = s.split_whitespace().map(String::from);
        while let Some(a) = it.next() {
            assert!(d.take(&a, &mut it)?);
        }
        Cfg::from(&d)
    }

    fn scene(s: &str, n: usize, pics: &[Pic]) -> Scene {
        let names = vec!["x.png"; pics.len() - 1].join(",");
        let cfg = cfg(&format!("--toss-to {names} {s}")).unwrap();
        let c = share::Cfg { n, size: cfg.size, alpha: DEFAULT_ALPHA, rect: true, side: cfg.side, mix: cfg.mix, back: cfg.back, seed: 3, threads: 4 };
        let sizes: Vec<_> = pics.iter().map(|p| (p.w, p.h)).collect();
        Scene::new(share::make(pics, &c), &sizes, c, cfg, None)
    }

    fn three() -> [Pic; 3] {
        [pic(60, 50, 0), pic(40, 56, 1), pic(50, 50, 2)]
    }

    /// 画面全体の色
    fn whole(sc: &Scene, v: &View, layers: &[Vec<Shape>]) -> Vec<f64> {
        let mut o = Vec::new();
        sc.draw(v, layers, |p| o.extend_from_slice(p));
        o
    }

    /// 帯に分けて描いた絵は、画面全体に一度に重ねた絵とビット単位で同じ（帯の境目をまたぐ破片も）
    #[test]
    fn strips_draw_the_same_picture() {
        for rect in [true, false] {
            let mut sc = scene("--toss-dir down,right", 300, &three());
            sc.c.rect = rect;
            let v = sc.view(None);
            assert!(v.h > STRIP * 2 && !v.h.is_multiple_of(STRIP), "{v:?}");
            let layers = sc.flying(&v, (0, sc.flight().0 * 0.6, 1.0 / FPS), 0);
            assert!(layers.len() > 1);
            let t = Target::canvas(v.w, v.h, sc.c.alpha);
            let mut sum = vec![0.0; v.w * v.h * 3];
            for l in &layers {
                let mut cur: Vec<f64> = (0..sum.len()).map(|i| sc.cfg.back[i % 3]).collect();
                l.iter().for_each(|s| t.apply(&mut cur, s));
                sum.iter_mut().zip(&cur).for_each(|(s, c)| *s += c);
            }
            sum.iter_mut().for_each(|s| *s /= layers.len() as f64);
            assert_eq!(whole(&sc, &v, &layers), sum);
        }
    }

    const DIRS: [&str; 5] = ["down", "up", "right", "left", "hop"];

    #[test]
    fn checks_values() {
        let err = |s: &str, k: &str| {
            let e = cfg(s).unwrap_err();
            assert!(e.contains(k), "{s}: {e}");
        };
        let c = cfg("--toss-to a,b,c").unwrap();
        assert_eq!(c.steps, [(0, 1), (0, 0), (0, 0)]);
        assert_eq!(cfg("--toss-to a,b,c --toss-dir right,left").unwrap().steps, [(1, 0), (-1, 0), (-1, 0)]);
        assert_eq!((c.fly, c.holds), (36, vec![36; 4]));
        err("", "--toss-to 絵");
        err("--toss-to a,", "空の名前");
        err("--toss-to a,b,c,d,e,f,g,h,i,j,k,l", "11 枚まで");
        err("--toss-to a,b --toss-dir right,", "--toss-dir は auto か");
        err("--toss-to a,b --toss-dir auto,left", "--toss-dir は auto か");
        err("--toss-to a --toss-dir right,left", "より多く");
        let c = cfg("--toss-to a,b,c --toss-at 0,0/100,50").unwrap();
        assert_eq!(c.at.unwrap(), [(0.0, 0.0), (1.0, 0.5), (1.0, 0.5), (1.0, 0.5)]);
        err("--toss-to a --toss-at 0,0/1", "/ で並べます");
        err("--toss-to a --toss-at 0,0/1,101", "/ で並べます");
        err("--toss-to a --toss-at 0,0/", "/ で並べます");
        err("--toss-to a --toss-at 0,0/1,1/2,2", "より多く");
        err("--toss-to a --toss-at 0,0 --toss-dir left", "一緒に使えません");
        err("--toss-to a --toss-screen 2,1", "--toss-at と一緒");
        err("--toss-to a --toss-at 0,0 --toss-screen 2", "2 つの数");
        err("--toss-to a --toss-spin 0.5", "整数");
        err("--toss-to a --toss-flip 1.5", "整数");
        err("--toss-to a --toss-blur 2.5", "整数");
        err("--toss-to a --toss-flip 0", "--toss-side one");
        assert!(cfg("--toss-to a --toss-flip 0 --toss-side one").is_ok());
        err("--toss-to a --toss-start rest --toss-slow 1", "--toss-start fly");
    }

    /// 重力と最初の速さだけを小さい刻みで足し上げても、次の絵の場所に着く
    #[test]
    fn free_flight_lands() {
        for d in DIRS {
            let sc = scene(&format!("--toss-dir {d}"), 40, &three());
            let g = sc.flight().1;
            for k in 0..2 {
                for i in 0..40 {
                    let (n, a) = (2000, sc.spot(i, k));
                    let (from, to) = sc.window(i, k);
                    let len = to - from;
                    let e = sc.place(i, k, from + 1e-6);
                    let dt = len / n as f64;
                    let (vx, mut vy) = ((e.0 - a.0) / 1e-6, (e.1 - a.1) / 1e-6);
                    let (mut x, mut y) = (a.0, a.1);
                    for _ in 0..n {
                        x += vx * dt;
                        y += vy * dt + g * dt * dt / 2.0;
                        vy += g * dt;
                    }
                    let b = sc.spot(i, k + 1);
                    assert!((x - b.0).hypot(y - b.1) < 0.02, "{d}: {x},{y} / {b:?}");
                }
            }
        }
    }

    /// 着地したコマは、その絵の並びをそのまま重ねた絵。飛行の終わりともつながる
    #[test]
    fn lands_on_the_picture() {
        for side in ["each", "two", "one"] {
            for d in DIRS {
                let sc = scene(&format!("--toss-dir {d} --toss-side {side} --toss-gap 0"), 200, &[pic(48, 48, 0), pic(48, 48, 1), pic(48, 48, 2)]);
                // 画素ごとに比べるので、等倍の画面で
                let v = View { k: 1.0, w: sc.w as usize, h: sc.h as usize, ox: 0.0, oy: 0.0 };
                for k in 0..3 {
                    let cur = whole(&sc, &v, &sc.still(&v, k, 0));
                    let flat = share::paint(&sc.v, k, 48, 48, &sc.c);
                    let (ox, oy) = ((sc.at[k].0 + v.ox).round() as usize, (sc.at[k].1 + v.oy).round() as usize);
                    let mut far: f64 = 0.0;
                    for y in 0..48 {
                        for x in 0..48 * 3 {
                            far = far.max((cur[((y + oy) * v.w + ox) * 3 + x] - flat[y * 48 * 3 + x]).abs());
                        }
                    }
                    assert!(far < 1e-6, "{side} {d} {k}: {far}");
                    if k > 0 {
                        // 飛行の終わりの図形は、着地した絵の図形と同じ（向きは半回転の違いを許す）
                        let len = sc.flight().0;
                        let end = whole(&sc, &v, &[sc.layer(&v, |i| sc.shape(i, k - 1, len, 0))]);
                        let far = end.iter().zip(&cur).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
                        assert!(far < 0.01, "{side} {d} {k}: {far}");
                    }
                }
            }
        }
    }

    #[test]
    fn colors_and_sizes_on_the_way() {
        for side in ["each", "two", "one"] {
            let sc = scene(&format!("--toss-side {side}"), 60, &three());
            let len = sc.flight().0;
            for g in 0..2 {
                for i in 0..60 {
                    let p = &sc.v[i];
                    let two = [p.colors[sc.cfg.side.face(g)], p.colors[sc.cfg.side.face(g + 1)]];
                    for u in 0..=20 {
                        let s = sc.shape(i, g, len * u as f64 / 20.0, 0);
                        assert!(two.contains(&s.color));
                        let Geom::Rect(e) = s.e else { panic!() };
                        // 裏返りで細く見えるのは片方の辺だけ
                        assert!(e.rx <= p.rx && e.ry <= p.ry && (e.rx == p.rx || e.ry == p.ry));
                    }
                    assert_eq!(sc.shape(i, g, 0.0, 0).color, two[0]);
                    assert_eq!(sc.shape(i, g, len, 0).color, two[1]);
                }
            }
        }
    }

    /// 飛ぶ道は跳ばない・着いた後は動かない・全部が同時に真横を向かない
    #[test]
    fn moves_without_jumps() {
        for (d, start) in [("down", "fly"), ("right", "fly"), ("left", "rest")] {
            let sc = scene(&format!("--toss-dir {d} --toss-start {start}"), 120, &three());
            let len = sc.flight().0;
            for g in 0..2 {
                let from = if sc.passing(g) { -len } else { 0.0 };
                let mut thin = vec![0; 401];
                for i in 0..120 {
                    let mut last = sc.place(i, g, from);
                    for (k, th) in thin.iter_mut().enumerate() {
                        let t = from + (len - from) * k as f64 / 400.0;
                        let p = sc.place(i, g, t);
                        assert!((p.0 - last.0).hypot(p.1 - last.1) < 8.0, "{d} {g} {i} {t}");
                        last = p;
                        let Geom::Rect(e) = sc.shape(i, g, t, 0).e else { panic!() };
                        *th += (e.rx * e.ry < 0.3 * sc.v[i].rx * sc.v[i].ry) as usize;
                    }
                    let b = sc.spot(i, g + 1);
                    assert_eq!(sc.place(i, g, sc.window(i, g).1 + 1e-9), (b.0, b.1));
                }
                assert!(*thin.iter().max().unwrap() < 80, "{d} {g}: {:?}", thin.iter().max());
            }
        }
    }

    #[test]
    fn starts_outside() {
        for d in DIRS {
            let sc = scene(&format!("--toss-dir {d}"), 80, &three());
            let v = sc.view(None);
            let (ts, cut) = sc.times(&v);
            assert!(!cut, "{d}");
            let At::Fly(0, t0, dt) = ts[0] else { panic!() };
            let cur = whole(&sc, &v, &[sc.layer(&v, |i| sc.shape(i, 0, t0, 0))]);
            assert!(cur.as_chunks::<3>().0.iter().all(|p| *p == sc.cfg.back), "{d}");
            // 1 枚目ちょうどのコマが 1 つあり、そこはぶれない
            let at0: Vec<_> = ts.iter().filter_map(|a| if let At::Fly(0, t, d) = a { (*t == 0.0).then_some(*d) } else { None }).collect();
            assert_eq!(at0.len(), 1);
            assert_eq!(whole(&sc, &v, &sc.flying(&v, (0, 0.0, at0[0]), 0)), whole(&sc, &v, &sc.still(&v, 0, 0)));
            // 時刻は切れ目なく進む
            let mut t = t0;
            assert!(dt > 0.0);
            for a in &ts {
                if let At::Fly(0, u, d) = a {
                    assert!((u - t).abs() < 1e-9);
                    t = u + d;
                }
            }
            assert!((t - sc.flight().0).abs() < 1e-9);
            assert_eq!(ts.iter().filter(|a| **a == At::Still(1)).count(), 36);
            assert_eq!(ts.last(), Some(&At::Still(2)));
        }
        // 重力が無いと、画面から出ない破片がある
        let sc = scene("--toss-dir hop --toss-arc 0", 80, &three());
        assert!(sc.times(&sc.view(None)).1);
        // 止まった絵から始める
        let sc = scene("--toss-start rest --toss-hold 0", 10, &three());
        let ts = sc.times(&sc.view(None)).0;
        assert_eq!((ts[0], ts.len()), (At::Still(0), 3 + 35 * 2));
    }

    /// 表示位置: 端を指定しても絵は画面の中に収まり、比を付ければ広がった画面の端に付く
    #[test]
    fn places_by_percent() {
        let pics = three();
        let sizes: Vec<_> = pics.iter().map(|p| (p.w as f64, p.h as f64)).collect();
        let base = scene("--toss-at 0,0/100,100/50,50 --toss-screen 2,1.5", 20, &pics);
        for a in [None, Some((16, 9)), Some((9, 16))] {
            let small: Vec<_> = pics.iter().map(|p| (p.w, p.h)).collect();
            let sc = Scene::new(base.v.clone(), &small, base.c, base.cfg.clone(), a);
            let gap = 0.05 * 60.0;
            assert_eq!(sc.at[0], (gap / 2.0, gap / 2.0));
            assert!((sc.at[1].0 + sizes[1].0 - (sc.w - gap / 2.0)).abs() < 1e-9 && (sc.at[1].1 + sizes[1].1 - (sc.h - gap / 2.0)).abs() < 1e-9);
            assert!((sc.at[2].0 + 25.0 - sc.w / 2.0).abs() < 1e-9 && (sc.at[2].1 + 25.0 - sc.h / 2.0).abs() < 1e-9);
            if let Some((x, y)) = a {
                assert!((sc.w / sc.h - x as f64 / y as f64).abs() < 1e-9);
            }
            assert!(sc.w >= 2.0 * (60.0 + gap) - 1e-9 && sc.h >= 1.5 * (56.0 + gap) - 1e-9);
            let v = sc.view(a);
            assert!(v.ox >= -1.0 && v.ox < 8.0 && v.oy >= -1.0 && v.oy < 8.0, "{v:?}");
        }
    }

    #[test]
    fn screen_fits() {
        let sc = scene("--toss-dir right", 5, &[pic(60, 50, 0), pic(60, 50, 1), pic(60, 50, 2)]);
        let v = sc.view(None);
        // 小さい場面も 4K に広げる（縦に長くない比なら、長い辺がちょうど）
        assert_eq!((v.w, v.h % 2), (3840, 0));
        assert!(v.k > 10.0);
        // 大きい場面は縮めて収める
        let big = Scene { w: 9000.0, h: 700.0, ..sc };
        assert_eq!([(16, 9), (9, 16), (1, 1)].map(|a| big.view(Some(a))).map(|v| (v.w, v.h)), [(3840, 2160), (2160, 3840), (2880, 2880)]);
        for a in [None, Some((16, 9)), Some((1, 1)), Some((9, 16))] {
            let v = big.view(a);
            assert!(v.k < 0.5 && v.w.max(v.h) <= 3840 && v.w * v.h <= 3840 * 2160 && v.ox >= -1.0 && v.oy >= -1.0, "{v:?}");
        }
    }

    #[test]
    fn writes_the_same_for_any_threads() {
        let pics: Vec<Pic> = (0..12).map(|k| pic(16 + k, 24, k % 3)).collect();
        let get = |threads: usize, n: usize| {
            let sc = scene("--toss-dir right,down,left,up,hop --toss-sec 0.3 --toss-hold 0 --toss-spin 0 --toss-arc 0.3 --toss-long 240 --toss-clear 0", n, &pics);
            let v = sc.view(None);
            let ts = sc.times(&v).0;
            write(&sc, &v, &ts, &sc.shown(&ts), &FrameCfg { threads, memory: 1 << 30 }, |w, h, n| movie::MovWriter::new(Vec::new(), w, h, n)).unwrap()
        };
        assert_eq!(get(1, 30), get(5, 30));
        assert!(!get(3, 1).is_empty());
    }

    /// 偽の動画: fps コマ毎秒・長さ dur。コマの明るさは 時刻 × 20
    struct Fake(f64, f64, usize, f64);

    impl crate::effect::video::Source for Fake {
        fn open(&mut self, start: f64) -> Result<(), String> {
            self.3 = (start * self.0).floor();
            Ok(())
        }
        fn next(&mut self) -> Result<Option<(f64, Vec<u8>)>, String> {
            let t = self.3 / self.0;
            self.3 += 1.0;
            Ok((t < self.1 - 1e-9).then(|| (t, vec![(t * 20.0).round() as u8; self.2 * 3])))
        }
    }

    fn movies(s: &str, durs: &[Option<f64>]) -> Result<(Cfg, Vec<(usize, f64)>), String> {
        let mut d = defaults();
        let mut it = s.split_whitespace().map(String::from);
        while let Some(a) = it.next() {
            assert!(d.take(&a, &mut it)?);
        }
        let mut c = Cfg::from(&d)?;
        c.check_movies(&d, &durs.iter().map(|d| d.is_some()).collect::<Vec<_>>())?;
        let cut = c.set_movies(&d, durs)?;
        Ok((c, cut))
    }

    #[test]
    fn movie_holds() {
        let holds = |s: &str, durs: &[Option<f64>]| movies(&format!("--toss-to a,b {s}"), durs).map(|(c, cut)| (c.holds, cut.len()));
        let d = [None, Some(5.0), Some(20.0)];
        assert_eq!(holds("", &d), Ok((vec![36, 150, 240], 1)));
        assert_eq!(holds("--toss-video-max 30", &d), Ok((vec![36, 150, 600], 0)));
        assert_eq!(holds("--toss-video-start 0,4.5,15", &d), Ok((vec![36, 36, 150], 0)));
        assert_eq!(holds("--toss-start rest --toss-video-from land,fly --toss-video-end loop", &d), Ok((vec![36, 114, 240], 1)));
        // 1 枚目を通り過ぎるスローの分だけ、着くまでに長くかかる
        let slow = movies("--toss-to a,b --toss-video-from fly", &d).unwrap().0;
        assert_eq!(slow.holds[1], 150 - slow.passing().len());
        assert!(slow.passing().len() > 60);
        assert_eq!(holds("--toss-hold 1.2", &d), Ok((vec![36; 3], 0)));
        assert_eq!(holds("--toss-hold 2", &d), Ok((vec![60; 3], 0)));
        let err = |s: &str, d: &[Option<f64>], k: &str| assert!(holds(s, d).unwrap_err().contains(k), "{s}");
        err("--toss-video-start 0,5", &d, "2 枚目の 5 秒");
        err("--toss-video-start 0,0,0,0", &d, "より多く");
        err("--toss-video-end stop,stop,stop,loop", &d, "より多く");
        err("--toss-side two", &d, "動画の絵と一緒に使えません");
        err("--toss-video-max 9 --toss-hold 2", &d, "--toss-hold と一緒に");
        err("--toss-video-from fly", &[None; 3], "動画の絵（");
    }

    /// 出力のコマと動画の時刻の対応と、動画の絵のコマで変わるのは色だけなこと
    #[test]
    fn movie_frames() {
        for fps in [24.0, 30.0, 60.0] {
            for (opt, start) in [("", 0.0), ("--toss-start rest", 0.0), ("--toss-video-from fly --toss-video-start 0.5", 0.5), ("--toss-video-end loop --toss-hold 5", 0.0), ("--toss-start rest --toss-video-from fly", 0.0)] {
                let pics = three();
                let mut sc = scene(opt, 30, &pics);
                let durs = [Some(3.0), Some(2.0), None];
                sc.cfg = movies(&format!("--toss-to x,x {opt}"), &durs).unwrap().0;
                let v = sc.view(None);
                let ts = sc.times(&v).0;
                let rest = sc.cfg.rest;
                for k in 0..2 {
                    let tm = sc.timing(&ts, k).unwrap();
                    // 動き出すコマ
                    let b = (tm.begin * FPS).round() as usize;
                    match (k, sc.cfg.movies[k].unwrap().fly) {
                        (0, false) if !rest => assert!(matches!((ts[b - 1], ts[b]), (At::Fly(0, a, _), At::Fly(0, c, _)) if a < -0.35 && c >= -0.35)),
                        (0, _) => assert_eq!(b, 0),
                        (_, false) => assert!(ts[b] == At::Still(1) && ts[b - 1] != At::Still(1)),
                        (_, true) if rest => assert!(matches!(ts[b], At::Fly(0, ..)) && ts[b - 1] == At::Still(0)),
                        (_, true) => assert!(matches!(ts[b], At::Fly(0, t, _) if t == 0.0)),
                    }
                    let (w, h) = (pics[k].w, pics[k].h);
                    let g = crate::effect::video::Geom { rw: w, rh: h, rot: 0, w, h };
                    let dur = durs[k].unwrap();
                    let mut clip = Clip::new(Box::new(Fake(fps, dur, w * h, 0.0)), g, dur, tm);
                    let n = sc.load(&ts, &vec![0.0; ts.len()], k, (w, h), &mut clip).unwrap();
                    assert!(n as f64 <= (dur - start) * fps + 1.0);
                    let r = sc.reels[k].as_ref().unwrap();
                    // 見えるのは、この絵から飛び立つ飛行の終わりまで
                    assert!(ts[r.of.len()..].iter().all(|a| !matches!(a, At::Still(j) | At::Fly(j, ..) if *j == k)));
                    for f in 0..r.of.len() {
                        let gone = (f as f64 / FPS - tm.begin).max(0.0);
                        let at = if start + gone < dur { start + gone } else if tm.looped { start + gone % (dur - start) } else { dur - 0.5 / fps };
                        let want = ((at * fps + 1e-4).floor() / fps * 20.0).round();
                        // 1 色のコマなので、破片もその色（まわりの色が透ける分だけずれる）
                        let c = sc.tone(0, k, f)[0];
                        assert!((c - want).abs() < 6.0, "{fps} {opt} 絵 {k} コマ {f}: {c} {want}");
                    }
                }
                let i = ts.iter().position(|a| *a == At::Still(1)).unwrap();
                let (a, b) = (sc.shape(3, 0, 9.0, i), sc.shape(3, 0, 9.0, i + 20));
                assert_eq!(a.e, b.e);
                assert!(a.color != b.color || opt.contains("from fly"), "{fps} {opt} {a:?} {b:?}");
                assert_eq!(sc.tone(3, 2, 0), sc.tone(3, 2, ts.len()));
            }
        }
    }

    /// 画面の長い辺を決める（GDR-ANIM-061）
    #[test]
    fn long_side() {
        let pics = three();
        let view = |s: &str, a| {
            let mut sc = scene("", 20, &pics);
            sc.cfg.long = cfg(&format!("--toss-to a,b {s}")).unwrap().long;
            let v = sc.view(a);
            // 場面は画面の中にあり（画素に丸める分だけはみ出しうる）、余白は比の分と、そろえる分だけ
            assert!(v.ox > -0.5 && v.oy > -0.5);
            assert!(a.is_some() || (v.ox < 8.0 && v.oy < 8.0));
            assert_eq!((v.w % 8, v.h % 2), (0, 0));
            v
        };
        for a in [None, Some((16, 9)), Some((9, 16)), Some((1, 1))] {
            for l in [240, 640, 1000, 1920, 2001, 3840] {
                let v = view(&format!("--toss-long {l}"), a);
                let m = v.w.max(v.h);
                assert!(m <= l && m + 8 > l, "{a:?} {l}: {}×{}", v.w, v.h);
                if l % 8 == 0 {
                    assert!(m + 2 >= l, "{a:?} {l}: {}×{}", v.w, v.h);
                }
            }
        }
        let v = view("--toss-long 3840", Some((16, 9)));
        assert_eq!((v.w, v.h), (3840, 2160));
        assert_eq!((view("", Some((1, 1))).w, view("--toss-long 3840", Some((1, 1))).w), (2880, 3840));
        assert!(view("--toss-long 240", None).k < view("", None).k);
        for s in ["239", "3841", "1000.5"] {
            assert!(cfg(&format!("--toss-to a,b --toss-long {s}")).is_err(), "{s}");
        }
    }

    /// 着地したら元の絵に澄む割合（GDR-ANIM-062）
    #[test]
    fn shows_the_real_picture() {
        let run = |opt: &str| {
            let sc = scene(opt, 10, &three());
            let ts = sc.times(&sc.view(None)).0;
            let u = sc.shown(&ts);
            (ts, u)
        };
        for start in ["fly", "rest"] {
            let (ts, u) = run(&format!("--toss-hold 1 --toss-start {start}"));
            for k in 0..3 {
                let on: Vec<f64> = (0..ts.len()).filter(|&j| ts[j] == At::Still(k)).map(|j| u[j]).collect();
                if k == 0 && start == "fly" {
                    assert!(on.is_empty());
                    continue;
                }
                assert_eq!((on.len(), on[15]), (30, 1.0));
                // 始めから止まった絵の頭と、最後の絵の終わりは澄んだまま
                assert_eq!((on[0], on[29]), (if k == 0 { 1.0 } else { 0.0 }, if k == 2 { 1.0 } else { 0.0 }));
                assert!(k == 0 || on[..10].windows(2).all(|w| w[0] < w[1]));
            }
            assert!(ts.iter().zip(&u).all(|(t, u)| matches!(t, At::Still(_)) || *u == 0.0));
        }
        // 短い止まりでは、澄みきる前に戻る。0 なら破片のまま
        let (ts, u) = run("--toss-hold 0.3 --toss-clear 0.5");
        let top = (0..ts.len()).filter(|&j| ts[j] == At::Still(1)).map(|j| u[j]).fold(0.0, f64::max);
        assert!(top > 0.0 && top < 0.5);
        assert!(run("--toss-clear 0").1.iter().all(|u| *u == 0.0));
    }

    /// 澄んだコマは元の絵そのもの。働き手の数で変わらず、読めない動画は誤りで戻る
    #[test]
    fn writes_the_real_picture() {
        struct Keep(Vec<Vec<u8>>);
        impl Sink for Keep {
            type Out = Vec<Vec<u8>>;
            fn push(&mut self, rgb: &[u8]) -> std::io::Result<()> {
                self.0.push(rgb.to_vec());
                Ok(())
            }
            fn finish(self) -> std::io::Result<Self::Out> {
                Ok(self.0)
            }
        }
        struct Broken(Fake, usize);
        impl crate::effect::video::Source for Broken {
            fn open(&mut self, start: f64) -> Result<(), String> {
                self.0.open(start)
            }
            fn next(&mut self) -> Result<Option<(f64, Vec<u8>)>, String> {
                self.1 = self.1.checked_sub(1).ok_or("壊れたコマ")?;
                self.0.next()
            }
        }
        let run = |threads: usize, good: usize| {
            let opt = "--toss-long 240 --toss-sec 0.3 --toss-hold 1.5 --toss-start rest --toss-video-end stop,loop";
            let mut sc = scene(opt, 30, &three());
            let durs = [None, Some(1.0), None];
            sc.cfg = movies(&format!("--toss-to x,x {opt}"), &durs).unwrap().0;
            let v = sc.view(None);
            let ts = sc.times(&v).0;
            let u = sc.shown(&ts);
            let tm = sc.timing(&ts, 1).unwrap();
            let clip = |w: usize, h: usize, good: usize| Clip::new(Box::new(Broken(Fake(30.0, 1.0, w * h, 0.0), good)), crate::effect::video::Geom { rw: w, rh: h, rot: 0, w, h }, 1.0, tm);
            let (w, h) = sc.sizes[1];
            // 元の絵だけのコマの色は解かない
            let n = sc.load(&ts, &u, 1, (w, h), &mut clip(w, h, 999)).unwrap();
            assert!(n > 0 && n <= u.iter().zip(&ts).filter(|(u, t)| **u < 1.0 && matches!(t, At::Still(1) | At::Fly(1, ..))).count() + 1, "{n}");
            for k in 0..3 {
                let (_, _, w, h) = sc.frame_of(&v, k);
                sc.reals[k] = Some(if k == 1 { Real::movie(clip(w, h, good)) } else { Real::Photo(vec![200 + k as u8; w * h * 3]) });
            }
            let out = write(&sc, &v, &ts, &u, &FrameCfg { threads, memory: 1 << 30 }, |_, _, _| Ok(Keep(Vec::new())));
            (sc, v, ts, u, tm, out)
        };
        let (sc, v, ts, u, tm, out) = run(1, 999);
        let out = out.unwrap();
        for f in (0..ts.len()).filter(|&f| u[f] == 1.0) {
            let At::Still(k) = ts[f] else { panic!() };
            let (x, y, w, h) = sc.frame_of(&v, k);
            let at = |x: i64, y: i64| out[f][(y as usize * v.w + x as usize) * 3];
            let want = if k == 1 { ((tm.clip_time(f as f64 / FPS, 1.0) * 30.0 + 1e-4).floor().min(29.0) / 30.0 * 20.0).round() as u8 } else { 200 + k as u8 };
            let (x1, y1) = (x + w as i64 - 1, y + h as i64 - 1);
            assert_eq!([at(x.max(0), y.max(0)), at(x1.min(v.w as i64 - 1), y1.min(v.h as i64 - 1)), at((x + x1) / 2, (y + y1) / 2)], [want; 3], "コマ {f}");
            // 場所は破片の絵と合う
            assert!((x as f64 - (sc.at[k].0 * v.k + v.ox)).abs() <= 0.5 && (w as f64 - sc.sizes[k].0 as f64 * v.k).abs() <= 0.5);
        }
        for threads in [3, 7] {
            assert!(run(threads, 999).5.unwrap() == out, "{threads}");
        }
        assert!(run(4, 12).5.unwrap_err().contains("壊れたコマ"));
    }

    /// 音の始まり・終わり・フェード（GDR-IO-029）
    #[test]
    fn movie_voices() {
        let run = |opt: &str, durs: [Option<f64>; 3]| {
            let mut sc = scene(opt, 30, &three());
            sc.cfg = movies(&format!("--toss-to x,x {opt}"), &durs).unwrap().0;
            let mut d = defaults();
            let mut it = opt.split_whitespace().map(String::from);
            while let Some(a) = it.next() {
                assert!(d.take(&a, &mut it).unwrap());
            }
            let ts = sc.times(&sc.view(None)).0;
            let vs: Vec<_> = (0..3).map(|k| sc.voice(&ts, k, &d)).collect();
            (ts, vs)
        };
        let on = "--toss-video-audio on";
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} {b}");
        let at = |ts: &[At], a: At| ts.iter().position(|x| *x == a).unwrap() as f64 / FPS;
        // 既定の並び: 着地で始まり、尽きる時に終わる。尽きる時と飛び立つ時が前後に半コマずれても、フェードは 0.5 秒のまま
        for d in [2.99, 3.0, 3.01] {
            let (ts, v) = run(on, [None, Some(d), Some(3.0)]);
            let (a, b) = (v[1].unwrap(), v[2].unwrap());
            assert!(v[0].is_none());
            near(a.begin, at(&ts, At::Still(1)));
            near(a.end, a.begin + d);
            assert_eq!(a.fade, (0.2, 0.5));
            near(b.end, ts.len() as f64 / FPS);
            assert_eq!(b.fade, (0.2, 1.0));
            assert!(a.gain(a.begin - 0.01) == 0.0 && a.gain(a.begin + 1.0) == 1.0 && a.gain(a.end) == 0.0 && a.gain(a.end - 0.01) < 0.05);
        }
        // 途中で飛び立ち、次が飛びながら鳴るなら、同じ間に入れ替わる（2 乗の和が 1）。1 枚目を通り過ぎるときも
        let long = [Some(30.0); 3];
        for start in ["fly", "rest"] {
            let (ts, v) = run(&format!("{on} --toss-hold 1 --toss-start {start} --toss-video-from fly"), long);
            let v: Vec<Voice> = v.into_iter().map(Option::unwrap).collect();
            near(v[0].begin, 0.0);
            for k in 0..2 {
                near(v[k].end, at(&ts, At::Still(k + 1)));
                near(v[k].end - v[k].fade.1, v[k + 1].begin);
                near(v[k + 1].begin + v[k + 1].fade.0, v[k].end);
                let t = v[k + 1].begin + 0.4;
                near(v[k].gain(t).powi(2) + v[k + 1].gain(t).powi(2), 1.0);
            }
            if start == "fly" {
                near(v[0].fade.0, v[1].begin);
            } else {
                near(v[0].fade.0, 0.2);
            }
        }
        // 秒の指定・0・足りない値・鳴る長さより長い値・音量・まっすぐ
        let (_, v) = run(&format!("{on} --toss-start rest --toss-video-audio-fade-in 0,auto,10 --toss-video-audio-fade-out 1.5 --toss-video-volume 1,0.5 --toss-video-audio-curve linear"), [Some(3.0); 3]);
        let v: Vec<Voice> = v.into_iter().map(Option::unwrap).collect();
        assert_eq!(v.iter().map(|v| v.volume).collect::<Vec<_>>(), [1.0, 0.5, 0.5]);
        assert_eq!((v[0].fade, v[1].fade), ((0.0, 1.5), (0.2, 1.5)));
        near(v[2].fade.0, 3.0);
        assert_eq!(v[0].gain(0.0), 1.0);
        near(v[1].gain(v[1].end - 0.75), 0.25);
        // くり返す動画は、尽きても次の絵に着くまで鳴る
        let (ts, v) = run(&format!("{on} --toss-hold 5 --toss-video-end loop"), [None, Some(2.0), None]);
        near(v[1].unwrap().end, at(&ts, At::Still(2)));
        let err = |s: &str, d: &[Option<f64>], k: &str| assert!(movies(&format!("--toss-to a,b {s}"), d).unwrap_err().contains(k), "{s}");
        err("--toss-video-volume 1", &long, "--toss-video-audio on と");
        err("--toss-video-audio on", &[None; 3], "動画の絵（");
        err("--toss-video-audio on --toss-video-audio-fade-in 1,1,1,1", &long, "より多く");
        err("--toss-video-audio on --toss-video-audio-fade-out 1,x", &long, "auto をカンマ");
    }
}
