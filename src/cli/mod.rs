//! コマンドラインの読み方と、描く・書き出すの流れ（GDR-DEV-003 で src/main.rs から移した）。入口のコードの層（GDR-DEV-007）。
//! 役割ごとのファイル: `args`（引数の読み方）・`check`（検査）・`digits`（字の図形の組み立て）・`grid`（数字の格子）・`run`（描く流れ）・
//! `video`（動画の出口）・`svg`（SVG と metadata）・`usage`（使い方）・`limits`（数の範囲と既定）・`tests`。共有する型（`Opt`・`Work`・`Drawn`・`Common` など）はここに置き、子のファイルは `use super::*` で読む

use crate::effect::Fx as _;
use crate::{anim, audio, bmp, breathe, camera, film, replay, dgrid, digit, effect, finale, fit, glyph, order, grain, ground, hype, iocheck, layers, mask, morph, movie, opts, orbit, palette, parts, platform, prep, quiz, raster, rng, scenario, share, silhouette, song, synth, textblock, textsrc, toss};
use fit::{Geom, Kind, Kinds, Params, Plan, Shape, Target};
use layers::Layer;
use mask::{Area, Fill};
use std::f64::consts::PI;
use std::fmt::Write as _;

/// 表示する（標準出力が閉じていても止まらない。`kasane … | head` で SVG を書く前に落ちないため）
macro_rules! say {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($t)*);
    }};
}

mod args;
mod check;
mod digits;
mod grid;
mod run;
mod video;
mod effects;
mod limits;
mod shows;
mod svg;
mod usage;
use args::*;
use check::*;
use digits::*;
use grid::*;
use run::*;
use video::*;
use effects::*;
use limits::*;
use shows::*;
use svg::*;
use usage::*;


#[derive(Debug)]
struct Opt {
    input: String,
    output: String,
    shapes: usize,
    every: Option<usize>,
    size: Option<f64>,
    alpha: f64,
    seed: u64,
    searches: Option<usize>,
    batch: Option<usize>,
    pow: f64,
    threads: usize,
    /// 動画のコマを描くスレッドの数（--frame-threads。なければ -j）と、作業用の領域の上限（--frame-memory。バイト。GDR-PERF-003）
    frame_threads: Option<usize>,
    frame_memory: u64,
    /// 精度の段階（LEVELS の添字）と、指定した名前（--draft との食い違いの確かめ）
    quality: usize,
    quality_set: Option<&'static str>,
    movie: Option<String>,
    /// 動画を図形で描き、粒度を時刻で変える動画の出口（GDR-ANIM-037）
    video_out: Option<String>,
    /// その値（`--video-*`）
    grain_set: opts::Set,
    /// 種だけを替えた絵を輪にして回す動画の出口と値（GDR-ANIM-054）
    breathe: Option<String>,
    breathe_set: opts::Set,
    /// 制作の過程の動画の値（`--movie-*`。GDR-IO-028）
    movie_set: opts::Set,
    /// 2 枚の絵の図形を奥行きに並べてカメラが回る動画の出口と値（GDR-ANIM-052）
    orbit: Option<String>,
    orbit_set: opts::Set,
    /// 投げる動画（GDR-ANIM-059）
    toss: Option<String>,
    toss_set: opts::Set,
    /// 曲に合わせて図形が現れる動画の出口と値（GDR-ANIM-053）
    song: Option<String>,
    song_set: opts::Set,
    /// 図形の数を、動画の既定（`show`）で決めた
    show_shapes: bool,
    /// 動画の画面の比（GDR-IO-006）
    aspect: Option<(usize, usize)>,
    /// 層のカメラの動画（GDR-IO-007）
    camera: Option<String>,
    anim: Option<String>,
    /// 地を透明にする（GDR-IO-010）: 指定と、決まった地の色・線の色
    no_paper: bool,
    /// クイズを線画から始める（GDR-ANIM-003）
    quiz_lines: bool,
    /// 線画のクイズの色の区間の倍率（GDR-ANIM-004）
    quiz_color_len: Option<f64>,
    /// 部品箱の動画（GDR-ANIM-005・006）: 出力・文言（7 つの席）・場面ごとに止める長さ
    parts: Option<String>,
    parts_texts: Option<String>,
    /// クイズの 3 つの席の文言（GDR-IO-015）
    quiz_words: Option<[String; 3]>,
    parts_pause: f64,
    parts_avalanche: bool,
    /// --parts-avalanche（Some(true)）・--no-parts-avalanche（Some(false)）の指定
    parts_av: Option<bool>,
    parts_reverse: bool,
    /// 部品の出し方（--parts-ui box|stream|shot。stream は箱なしで列から流す・shot は撃ち込む。GDR-FIT-016 の追記）。None は box
    parts_ui: Option<String>,
    /// 演出の台本（`--parts-script` を書いた順。GDR-ANIM-040）
    parts_script: Vec<String>,
    /// 開始時の下地（`--ground`。GDR-FIT-025）と調整の値
    ground: String,
    ground_set: opts::Set,
    parts_stream: bool,
    stream_set: opts::Set,
    /// 部品が飛ぶ順（--parts-order-*）と雪崩の時間の値（--parts-avalanche-*。GDR-ANIM-056）
    order_set: opts::Set,
    av_set: opts::Set,
    /// 撃ち込む型（--parts-ui shot。GDR-FIT-016 の追記）
    parts_shot: bool,
    shot_set: opts::Set,
    /// --parts-burst（Some(true)）・--no-parts-burst（Some(false)）の指定。既定ははじける（GDR-ANIM-022）
    parts_burst: Option<bool>,
    /// クイズの演出（雪崩が既定・全画面の完成形）。--parts-quiz か --parts-texts quiz（GDR-ANIM-016）
    parts_quiz: bool,
    /// 刺激の演出（GDR-ANIM-028）: --parts-hype と、--parts-hype-* の値
    hype: bool,
    hype_set: opts::Set,
    /// 差し込む曲（GDR-IO-017）: ファイル・ループ・--parts-music-* と --parts-audio-* の値
    music: Option<String>,
    music_loop: bool,
    music_set: opts::Set,
    audio_set: opts::Set,
    /// 合図の表（GDR-ANIM-029）: 書き先・書かない・--parts-cues-* の値
    cues: Option<String>,
    no_cues: bool,
    cue_set: opts::Set,
    /// 効果音（GDR-IO-018）: 種類ごとのファイル・--parts-se-* の値
    se: Option<[Vec<audio::SeFile>; 6]>,
    se_set: opts::Set,
    /// はまる音を図形から作る値（GDR-IO-020）と、答えのジャジャーンの値（GDR-IO-021）
    synth_set: opts::Set,
    fanfare_set: opts::Set,
    drumroll_set: opts::Set,
    whoosh_set: opts::Set,
    /// 完成形に重ねる文字（GDR-ANIM-030）: 段（書いた順）・既定の文言・--parts-finale-text-* の値
    finale_texts: Vec<String>,
    finale_cta: bool,
    finale_set: opts::Set,
    /// ジングル（GDR-IO-019）: 場所ごとのファイル・完成形を延ばす・--parts-jingle-* の値
    jingle: Option<[Vec<audio::SeFile>; 5]>,
    jingle_extend: bool,
    jingle_set: opts::Set,
    /// エフェクトの動画（GDR-ANIM-017）: 出力・種類・範囲・色・共通の指定
    effect: Option<String>,
    effect_type: Option<String>,
    effect_region: Option<String>,
    effect_color: Option<Vec<[f64; 3]>>,
    effect_wind: Option<f64>,
    effect_amount: Option<f64>,
    effect_len: Option<f64>,
    effect_dim: Option<f64>,
    /// 竜巻の足元（元の絵の座標。GDR-ANIM-020）
    effect_at: Option<(f64, f64)>,
    /// 書いた全部の --effect-at（野火の段ごと。GDR-ANIM-032）
    effect_ats: Vec<(f64, f64)>,
    /// エフェクトだけを透明付きの .mov で（GDR-ANIM-021）
    effect_alpha: bool,
    /// そよぐ色の組（GDR-ANIM-027。何回でも）
    effect_sway: Vec<effect::SwayGroup>,
    /// 色の動きの組（GDR-ANIM-047。何回でも）
    effect_motion: Vec<effect::MotionGroup>,
    /// 選ぶ図形を確かめる SVG（GDR-ANIM-048）
    effect_pick: Option<String>,
    /// 花びらの組の量を「画面に同時に出ている枚数の平均」で（GDR-ANIM-025）
    effect_count: Option<usize>,
    /// 砂で絵が流れる向き（度）と速さ（絵の幅の割合毎秒）。none は (0, 0)（GDR-ANIM-023）
    effect_slide: Option<(f64, f64)>,
    /// 野火の値（`--effect-fire-*`。GDR-ANIM-031）
    fire_set: opts::Set,
    /// 黒い穴の値（`--effect-hole-*`。GDR-ANIM-041）
    hole_set: opts::Set,
    /// 動画の層の値（--effect-video-*。GDR-ANIM-036）
    video_set: opts::Set,
    /// 数字の図形の値（`--digit-*`。GDR-FIT-016）
    digit_set: opts::Set,
    /// 野火で下に現れる絵（何回でも。書いた順に燃え継ぐ。GDR-ANIM-031 の追記・GDR-ANIM-032）
    effect_under: Vec<String>,
    paper: Option<([f64; 3], [f64; 3])>,
    morph: Option<String>,
    to: Option<String>,
    /// プレビューをスクロールで動かす（GDR-LAYER-003）
    scroll: bool,
    quiz: Option<String>,
    title: Option<String>,
    answer: Option<String>,
    region: Option<String>,
    holes: Option<String>,
    fill: Fill,
    grow: f64,
    kinds: Kinds,
    colors: Option<usize>,
    palette: Option<Vec<[f64; 3]>>,
    style: Option<&'static Style>,
    /// 細さの下限（スタイルが決める。なければ既定）
    min_r: Option<f64>,
    /// 細長さの下限（スタイルが決める。なければ 1 = 縛らない。GDR-FIT-008）
    elong: f64,
    /// 明示したか（スタイルの値より優先する）
    given: Given,
    layers: Option<String>,
    preview: Option<String>,
    /// 層ごとのオプション（-n・--region・--holes・--fill・--grow・--shape）を指定したか
    per_layer: bool,
    /// `--args` で読んだファイル（`run_args` が入れる。書き出しで上書きしないか確かめる。GDR-CLI-007）
    args_files: Vec<String>,
    /// 書いた手書きのオプションの名前（何回でも書けるものを除く。既定と同じ値を書いたかを見る。GDR-CLI-010）
    written: Vec<&'static str>,
}

/// 明示したオプション（スタイルの値より優先する）。`opts::Set` の `given`・`is_given()` と同じ意味（GDR-DEV-008 で `Set` から名前を変えた）
#[derive(Debug, Default)]
struct Given {
    shapes: bool,
    alpha: bool,
    kinds: bool,
    pow: bool,
    seed: bool,
    searches: bool,
    batch: bool,
}

/// 作風（GDR-CLI-002）。各オプションの既定を決める組。n は normal での数（-q の倍率がかかる）。
/// 値は基準の写真と平たい色の絵で描いて目で見て決めた（スプリント 7 §7）
#[derive(Debug)]
struct Style {
    name: &'static str,
    kinds: &'static str,
    n: usize,
    alpha: f64,
    colors: Option<usize>,
    batch: Option<usize>,
    size: Option<f64>,
    pow: Option<f64>,
    /// 細さの下限（楕円・長方形の半径。三角形の高さはその 2 倍）
    min_r: Option<f64>,
    /// 細長さの下限（GDR-FIT-008）
    elong: Option<f64>,
    /// 下ごしらえ・固定のパレット（rrggbb,…）・下地の色・半径の上限（評価の大きさに対する比）・円に縛る（GDR-FIT-013）
    prep: &'static [prep::Step],
    palette: Option<&'static str>,
    base: Option<[u8; 3]>,
    cap: Option<f64>,
    circle: bool,
    /// 図形の縁の線（色と太さ。太さは評価の大きさに対する比。SVG だけの飾り。GDR-IO-011）
    stroke: Option<([u8; 3], f64)>,
    /// 長方形を升目にそろえる格子（長い辺の升の数。GDR-FIT-015）
    grid: Option<usize>,
    /// 数字の図形の表（`--digit-*`）の値（名前と値。GDR-FIT-018）
    digit: &'static [(&'static str, &'static str)],
}

/// 精度の段階（GDR-CLI-001）。図形の数は normal を 1 とする倍率（num / den）。size が None なら入力の長い辺と 800 の小さいほう。
/// 基準の写真・Apple M4 で draft 0.7 秒・26.5dB / low 3.2 秒・34.3dB / normal 24 秒・40.5dB / high 40 秒・42.5dB / max 117 秒・44.5dB
struct Level {
    name: &'static str,
    size: Option<f64>,
    num: usize,
    den: usize,
    k: usize,
    batch: usize,
}

/// 引数（コマンドの名前を除く）で kasane を走らせる。戻り値は終了コード（0 成功・1 失敗・2 使い方の誤り）と文:
/// 誤りなら誤りの 1 行（使い方の全文は付けない。GDR-CLI-008）、`-h` なら終了コード 0 と案内（話題があればその使い方。GDR-CLI-012）、成功なら空。
/// CLI とアプリの入口（`kasane_run`）が共に使う（GDR-DEV-003）。`kasane -h` の案内は CLI（`cli_main`）だけが足す
pub fn run_args(args: impl Iterator<Item = String>) -> (i32, String) {
    // オプションのファイル（GDR-CLI-006）: 書いた場所に語を差し込む（コマンドに書いたのと同じ扱い）
    let (args, files) = match expand_args(args) {
        Ok(v) => v,
        Err(e) => return (2, e),
    };
    let mut o = match parse_args(args.into_iter()) {
        Ok(o) => o,
        Err(e) if e.starts_with(HELP_ASKED) => return (0, help(&e[HELP_ASKED.len()..])),
        Err(e) if e == VERSION_ASKED => return (0, format!("kasane {}", env!("CARGO_PKG_VERSION"))),
        Err(e) if !files.is_empty() => return (2, format!("{e}（--args で読んだ {} の中身を含みます）", files.join("・"))),
        Err(e) => return (2, e),
    };
    o.args_files = files;
    match run(&o) {
        Ok(()) => (0, String::new()),
        Err(e) => (1, e),
    }
}

/// オプションのファイル `--args ファイル`（GDR-CLI-006）を、書いた場所に語の並びとして差し込む。語の切り方は台本と同じ
/// （`opts::split_lines`）。引用符で囲んでいない語の頭の `~/` は HOME から開く（シェルを通らないため）。ファイルの中の `--args` は誤り。
/// 返すのは引数の列と、読んだファイルの名前
fn expand_args(args: impl Iterator<Item = String>) -> Result<(Vec<String>, Vec<String>), String> {
    let (mut out, mut files) = (Vec::new(), Vec::new());
    let mut it = args;
    while let Some(a) = it.next() {
        if a != "--args" {
            out.push(a);
            continue;
        }
        let path = it.next().ok_or("--args に値がありません")?;
        let b = std::fs::read(&path).map_err(|e| format!("--args {path}: {e}"))?;
        let t = String::from_utf8(b).map_err(|_| format!("--args {path} は UTF-8 として読めません"))?;
        for (no, words) in opts::split_lines(&t).map_err(|e| format!("--args {path} の {e}"))? {
            for w in words {
                if w.text == "--args" {
                    return Err(format!("--args {path} の {no} 行目: ファイルの中の --args は使えません（入れ子にしない）"));
                }
                if !w.quoted && let Some(rest) = w.text.strip_prefix("~/") {
                    let home = std::env::var("HOME").map_err(|_| format!("--args {path} の {no} 行目: ~/ を開く HOME がありません"))?;
                    out.push(format!("{}/{rest}", home.trim_end_matches('/')));
                } else {
                    out.push(w.text);
                }
            }
        }
        files.push(path);
    }
    Ok((out, files))
}

/// CLI の入口（src/main.rs から呼ぶ）
pub fn cli_main() {
    // 読み戻し（GDR-IO-025）: 文を標準出力に出す。入力・出力・ほかのオプションとは一緒に使わない
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() == 2 && a[0] == "--digit-read" {
        let r = std::fs::read_to_string(&a[1]).map_err(|e| format!("{}: {e}", a[1])).and_then(|s| crate::bits::read_back(&s));
        match r {
            Ok((text, note)) => {
                if let Some(n) = note {
                    eprintln!("{n}");
                }
                println!("{text}");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }
    // 使い方（-h）は標準出力に・誤りは標準エラーに。使い方の誤りには -h の案内を 1 行足す（GDR-CLI-008）
    let (code, msg) = run_args(a.into_iter());
    if code == 0 {
        if !msg.is_empty() {
            println!("{msg}");
        }
    } else {
        eprintln!("{msg}");
        if code == 2 {
            eprintln!("使い方は kasane -h");
        }
    }
    std::process::exit(code);
}

/// 評価の大きさに縮めた絵
struct Work {
    /// 元の絵の大きさ
    ow: usize,
    oh: usize,
    /// 評価の大きさと倍率（評価 = 元 × k）
    w: usize,
    h: usize,
    k: f64,
    /// RGB を並べたもの（長さ w*h*3）
    px: Vec<f64>,
    /// 透明のある絵のとき、評価の画素ごとの不透明（中心の元の画素が不透明。GDR-IO-008）
    opaque: Option<Vec<bool>>,
    /// 下ごしらえの前の絵（作風の下ごしらえがあるとき。クイズの「写真へ」に使う。GDR-FIT-013）
    orig: Option<Vec<f64>>,
    /// 元の解像度の絵（部品箱の全画面の完成形。GDR-ANIM-013）
    hi: Option<(usize, usize, Vec<f64>)>,
}

impl Work {
    /// 2 枚目の絵 px（同じ大きさの評価の画素）を、同じ作風の下ごしらえで描く材料。keep なら下ごしらえの前の絵も残す
    fn second(&self, px: Vec<f64>, style: Option<&Style>, keep: bool) -> Work {
        let mut w = Work { px, ow: self.ow, oh: self.oh, w: self.w, h: self.h, k: self.k, opaque: None, orig: None, hi: None };
        if let Some(st) = style {
            if keep && !st.prep.is_empty() {
                w.orig = Some(w.px.clone());
            }
            prep::apply(&mut w.px, w.w, w.h, st.prep);
        }
        w
    }
}

impl Layer {
    /// 2 枚目の層: 表 s の `to-shape`・`to-n` があれば、図形の種類と数を替える
    fn to(&self, s: &opts::Set) -> Result<Layer, String> {
        let mut l = self.clone();
        let ts = s.str("to-shape").trim();
        if !ts.is_empty() {
            l.kinds = Kinds::parse(ts)?;
        }
        if s.is_given("to-n") {
            l.n = s.num("to-n") as usize;
        }
        Ok(l)
    }
}

/// 描いた層 1 つ
struct Drawn {
    name: String,
    depth: f64,
    /// 下地の色
    avg: [f64; 3],
    /// 下地を残す形の、描く場所の下地の絵（BMP の base64）と metadata の行（GDR-FIT-025）
    ground: Option<(String, String)>,
    /// 切り抜き（`<clipPath>` の中身）。範囲がなければ空
    clip: String,
    /// 図形の要素を並べたもの
    shapes: String,
    count: usize,
    /// 種類ごとに置いた数（楕円・三角形・長方形）
    by_kind: [usize; 4],
    discarded: usize,
    rmse: f64,
    /// 動画の結果（--movie のとき）
    movie: Option<Result<(), String>>,
    /// クイズの動画の結果（--quiz のとき）
    quiz: Option<Result<(), String>>,
    /// 使ったパレット（--palette に渡せる形。なければ空）
    palette: String,
    /// 描き終えた絵と範囲（--camera のとき。GDR-IO-007）
    canvas: Option<(Vec<f64>, Vec<bool>)>,
    /// 置いた順の図形（--morph のとき。GDR-ANIM-002）
    placed: Vec<Shape>,
    /// 探索を始める前の絵（`Extra::keep` のとき）
    start: Vec<f64>,
    /// 層の動画の材料（`--layers` と `--movie`。GDR-ANIM-058）: 当て直しの的（目標の絵は、演出の色を写真から取るのに使う）・始めの絵・置いた図形の記録・探索した数
    film: Option<(Target, Vec<f64>, replay::Rec, usize)>,
}

/// 描き方の足し前（`draw_with`）。既定は何も足さない
#[derive(Default)]
struct Extra<'a> {
    /// 下地の色（パレット・作風の色より優先する。GDR-ANIM-052）
    base: Option<[f64; 3]>,
    /// メモリの中の下地（8 bit に丸めた w×h の絵と、metadata の行。SVG にも入る。GDR-FIT-025 の残す形と同じ道）
    under: Option<(&'a [f64], String)>,
    /// 探索の種を途中から替える（境目の番号・種。GDR-ANIM-054）
    reseed: Option<(usize, u64)>,
    /// 置いた図形・描き終えた絵と範囲・始めの絵を返す
    keep: bool,
    /// 知らせを出さない（同じ設定で描き直すとき）
    quiet: bool,
}

/// 共通の設定
struct Common<'a> {
    o: &'a Opt,
    size: f64,
    batch: usize,
    searches: usize,
    /// 数字の図形の字形と並び（GDR-FIT-016）
    digit: Option<std::sync::Arc<digit::Digits>>,
}

fn psnr(rmse: f64) -> f64 {
    20.0 * (255.0 / rmse.max(1e-9)).log10()
}

fn write_file(name: &str, s: &str) -> Result<(), String> {
    std::fs::write(name, s).map_err(|e| format!("{name}: {e}"))
}

/// 動画の数字の格子（GDR-FIT-018・GDR-IO-025）: コマごとに粒度で列を決め、字を選び（歌詞の時刻の行・並び・選び方）、前のコマの字を保つ
struct GridVideo {
    dg: std::sync::Arc<digit::Digits>,
    /// いちばん細かい格子の列とマスの数
    full: usize,
    cells: usize,
    min: usize,
    order: Vec<u8>,
    pick: dgrid::Pick,
    rank: bool,
    hold: f64,
    offset: f64,
    /// 前のコマ（列・字・基準の値）
    cols: usize,
    rows: usize,
    prev: Vec<u8>,
    base: Vec<f64>,
    changed: usize,
    /// 今のコマの割り付けと見える字のマス（--digit-text は最後のコマを書く。列が 0 のコマは None。GDR-IO-027）
    last: Option<(dgrid::Layout, Vec<bool>)>,
}

impl GridVideo {
    fn new(cm: &Common, dg: &std::sync::Arc<digit::Digits>, w: usize, h: usize) -> Result<GridVideo, String> {
        let ds = &cm.o.digit_set;
        let full = ds.num("grid") as usize;
        // いちばん細かい格子で字の大きさを確かめる（粗い段は字が大きい）
        let lay = grid_layout(cm, dg, w, h, full)?;
        if let Some(l) = dg.order.lyrics() {
            let over = l.lines.iter().filter(|x| x.1.as_ref().is_some_and(|s| crate::bits::bits(s).len() > lay.len())).count();
            if over > 0 {
                say!("歌詞の {over} 行は、いちばん細かい数字の格子（{} マス）にも入りきりません", lay.len());
            }
        }
        Ok(GridVideo {
            dg: dg.clone(),
            full,
            cells: lay.len(),
            min: ds.num("grid-min") as usize,
            order: dgrid::by_ink(&dg.set, |d| dg.glyphs.ink(d as usize)),
            pick: grid_pick(ds, dg, true),
            rank: ds.str("grid-norm") == "rank",
            hold: ds.num("grid-hold"),
            offset: ds.num("message-offset"),
            cols: 0,
            rows: 0,
            prev: Vec::new(),
            base: Vec::new(),
            changed: 0,
            last: None,
        })
    }

    /// 粒度 g・入力の動画の時刻 at のコマの字（地の色の上で色を合わせる）
    fn frame(&mut self, cm: &Common, t: &Target, avg: [f64; 3], g: f64, at: f64) -> Result<Vec<Shape>, String> {
        let cols = dgrid::grain_cols(self.full, self.min, g);
        if cols == 0 {
            self.cols = 0;
            self.changed = 0;
            self.last = None;
            return Ok(Vec::new());
        }
        let lay = grid_layout(cm, &self.dg, t.w, t.h, cols)?;
        let cur: Vec<f64> = (0..t.w * t.h * 3).map(|i| avg[i % 3]).collect();
        // 歌詞はその時刻の行（文なしは 0 の画面）・並びの縛り・埋めた文
        let seq: Option<Vec<u8>> = match self.dg.order.lyrics() {
            Some(l) => Some(l.at(at + self.offset).map_or(vec![0], crate::bits::bits)),
            None => (!self.dg.order.is_free()).then(|| self.dg.order.seq.clone()),
        };
        let (mut ds, v) = dgrid::choose(t, &cur, &lay, &self.order, seq.as_deref(), self.pick, self.rank, avg, cm.o.threads);
        self.changed = if seq.is_none() && cols == self.cols && self.prev.len() == ds.len() {
            if self.pick == dgrid::Pick::Delta {
                // 合う字は残りの差で保つ（GDR-FIT-019）
                self.base = v;
                dgrid::hold_delta(t, &cur, &lay, &mut ds, &self.prev, self.hold)
            } else {
                dgrid::hold(&mut ds, &v, &self.prev, &mut self.base, self.order.len(), self.hold)
            }
        } else {
            self.base = v;
            if cols == self.cols && self.prev.len() == ds.len() { ds.iter().zip(&self.prev).filter(|(a, b)| a != b).count() } else { ds.len() }
        };
        self.cols = cols;
        self.rows = lay.rows;
        self.prev = ds.clone();
        let painted = dgrid::paint(t, &cur, &lay, &ds, cm.o.threads);
        self.last = Some((lay, visible_cells(&painted, avg)));
        Ok(painted.into_iter().flatten().collect())
    }
}

/// 埋める文（GDR-IO-025）
enum Msg {
    Text(String),
    Timed(crate::bits::Lyrics),
}

/// `--digit-message`・`--digit-message-file` を読む（時刻の印があれば時刻付きの歌詞）
fn message(o: &Opt) -> Result<Option<Msg>, String> {
    let ds = &o.digit_set;
    if ds.is_given("message") {
        return Ok(Some(Msg::Text(crate::bits::clean(ds.str("message"))?)));
    }
    if !ds.is_given("message-file") {
        return Ok(None);
    }
    let t = crate::bits::read_file(ds.str("message-file"))?;
    Ok(Some(match crate::bits::Lyrics::parse(&t) {
        Some(l) => {
            if l.skipped > 0 {
                say!("歌詞の時刻の印のない行 {} 行は読みません", l.skipped);
            }
            if l.all().is_empty() {
                return Err("歌詞に文のある行がありません".into());
            }
            Msg::Timed(l)
        }
        None => Msg::Text(t),
    }))
}

#[cfg(test)]
mod tests;
