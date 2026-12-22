//! コマンドラインの読み方と、描く・書き出すの流れ（GDR-DEV-003 で src/main.rs から移した）。入口のコードの層（GDR-DEV-007）。
//! 役割ごとのファイル: `args`（引数の読み方）・`check`（検査）・`digits`（字の図形の組み立て）・`grid`（数字の格子）・`run`（描く流れ）・
//! `video`（動画の出口）・`svg`（SVG と metadata）・`tests`。共有する型（`Opt`・`Work`・`Drawn`・`Common` など）はここに置き、子のファイルは `use super::*` で読む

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
mod shows;
mod svg;
use args::*;
use check::*;
use digits::*;
use grid::*;
use run::*;
use video::*;
use effects::*;
use shows::*;
use svg::*;

const USAGE: &str = "使い方: kasane 入力 出力.svg [オプション]
      kasane --digit-read 絵.svg  数字の図形の SVG に埋めた文（--digit-message）を読み戻して出す
      kasane --version   版を出す（-V）
      kasane --help      この使い方を出す（-h）

  -q, --quality 段階 精度（draft・low・normal・high・max。既定 normal）。-n と層の n には段階の倍率がかかる
  -n, --shapes N     探索する図形の数の上限（normal での数。既定 45000。重なりで捨てた分だけ、置く数は少し減る。
                     評価の RMSE が 0.4 以下で差がどこでも 8 階調以下になったら、そこで止める）
  -e, --every N      N 枚ごとに途中の SVG も書く（出力_N.svg）
  -s, --size N       評価と書き出しの大きさ（長い辺の画素。既定は入力の長い辺と 800 の小さいほう）
  -a, --alpha A      図形の不透明度（既定 0.5）
      --seed N       乱数の種（既定 0。同じ版・同じ環境・同じ設定なら -j によらず同じ結果）
  -k, --searches K   1 枚あたりの探索の数（既定は段階による。normal は 4。多いほど良く、遅い）
      --batch M      1 回に同時に探す数（既定は段階による。normal は 16。重ならないものだけ置く）
      --pow P        図形の大きさの移り方（大きいほど早く細かくなる。既定 12）
  -j, --threads N    スレッドの数（既定 CPU の数。結果は変わらず、速さだけが変わる）
      --frame-threads N  動画のコマを描くスレッドの数（部品箱など。既定は -j。結果は変わらない）
      --frame-memory 大きさ  動画のコマを描く作業用の記憶の上限（512m・1g など。既定 1g。超えないようにスレッドを減らす）
      --args FILE    オプションを書いたファイル。中の語をその場所に差し込む（何回でも。コマンドのオプションと混ぜられる。# から行末はコメント）
      --draft        -q draft の別名（速く粗く試す）
      --movie FILE   制作の過程を動画（11 秒ほど）に書く。.mp4 か、描く所の外が透明な .mov（ProRes 4444）。値は --movie-*（使い方の終わり。macOS・iOS だけ）
      --video FILE   入力の動画（.mp4・.mov・.m4v）の各コマを図形で描いた MP4。図形の粒度が時刻で変わる（粗い → 細かい など。
                    値は --video-*。使い方の終わり）。--movie は 1 枚の絵の制作の過程、--video は動画そのものを描く。
                    図形の数の既定は 12000・評価の大きさの既定は 480。SVG は最後のコマの図形
      --toss FILE    投げる動画: 1 組の破片が飛んで、入力の絵になり、--toss-to の絵,絵…に順に着地する（動画も渡せて、着地した絵の中で動く。上から下・左から右・右から左・その場。
                    絵ごとの表示位置は --toss-at。値は --toss-*。使い方の終わり）。破片の数の既定は 60000・形は長方形（楕円も）。SVG は同じ破片で描いた入力の絵。
                    探索を使わないので -k・--batch・--pow・--style・--colors・--palette とは使えない
      --orbit FILE   彫刻の動画: 重ねた順に奥行きへ並べた図形の雲をカメラが回り込み、正面は入力・真裏は --orbit-to の絵になる
                    （--orbit-to 絵 が要る。値は --orbit-*。使い方の終わり）。図形の数の既定は 15000。SVG は入力の絵
      --song FILE    曲が描く絵の動画: 曲の音の立ち上がりに合わせて図形が現れ（低い音で大きい図形・高い音で小さい図形）、曲の終わりに絵が完成する
                    （--song-music 曲 が要る。値は --song-*。使い方の終わり）。図形の数の既定は 10000。SVG は完成した絵
      --breathe FILE  種だけを替えて描いた同じ絵を輪にして回し、止まった絵が息をするように揺れる動画（値は --breathe-*。使い方の終わり）。
                    図形の数の既定は 2500。SVG は輪の 0 枚目
      --quiz FILE    クイズの演出の動画（21 秒ほど。題 → 図形が飛んできて収まる → 白黒から色へ鮮明に → ヒント → 正解は… → 写真へ）
      --aspect 幅:高さ 動画の画面の比（例 9:16・1:1・4:5。余白はぼかした絵で埋める。既定は絵の形）
                    （--parts は 9:16（縦長。既定）か 16:9（横長 1280×720）だけ）
      --camera FILE  層の奥行きで横に流れ、ゆっくり寄るカメラの動画（8 秒ほど。--layers と一緒に使う）
      --no-paper     地を透明にして線だけ残す（sketch・pencil・blueprint・chalk の作風）
      --anim FILE    層の動き（層の設定の move=blink・nod）の動画（6 秒。--layers と一緒に使う）
      --morph FILE --to B  入力の絵から B の絵へ、図形が動いて変わる動画（6 秒。B も同じ設定で描く）
      --parts FILE   部品箱から図形を運んで絵を完成させる動画（720×1280・75 秒ほど。図形 6000 枚まで。3000 枚を超えると超極小の箱が加わる）
      --parts-texts 文言,…|quiz  部品箱の動画の文言（箱 1〜5・しめの間・完成形の 7 つ。quiz で基本の組とクイズの演出）
      --parts-quiz   部品箱の動画をクイズの演出に（雪崩が既定・完成形は文字なしで写真を画面いっぱいに）。
                    文言は --parts-texts で（付けなければ文字なし。自分の文言の 7 つ目は出さない）
      --parts-pause 秒  部品箱の動画で場面ごとに止める長さ（既定 0.5）
      --parts-reverse  部品箱の動画を逆向きに: 写真 → 集まる → 雪崩で部品が箱へ戻る → キャンバス（文言なし。雪崩が既定）
      --parts-avalanche  部品箱の動画で、大の箱の後に残りの部品をまとめ、中・小・極小の 3 つの雪崩を重ねて運ぶ
                    （--parts-quiz・--parts-texts quiz のときは既定。--no-parts-avalanche で雪崩なし。飛ぶ順は --parts-order-*・時間は --parts-avalanche-*。終わりの節）
      --parts-music FILE  部品箱の動画に曲を差し込む（始まり・音量・フェード・ループは --parts-music-*。終わりの節）
      --parts-se 種類=ファイル,…  部品箱の動画の合図（はまる・大物・箱・溜め・答え・完成形）の時刻に効果音を鳴らす（--parts-se-*。終わりの節）
      --parts-jingle 場所=ファイル,…  部品箱の動画の場面（頭・溜め・答え・完成形・終わり）でジングルを鳴らす（--parts-jingle-*。終わりの節）
      --parts-finale-text 文字  部品箱の動画の完成形（写真）に重ねる文字（何回でも。--parts-finale-cta で誘導の既定の 2 段。終わりの節）
      --parts-hype   部品箱の動画に刺激の演出（ポップ・揺れ・溜め・メーター・札・正解前の集中線・閃光と紙吹雪。値は --parts-hype-*。終わりの節）
      --no-parts-burst  部品箱の動画の終わりで図形をはじけさせず、その場で薄れて写真へ（時刻は同じ。--parts-burst ではじける。既定）
      --parts-script FILE|none  部品箱の動画の演出の台本（どの部品で何が起きるか。何回でも。none で文の源の隣の既定の台本を読まない）
      --quiz-from lines|shapes  クイズの始まり方（lines: 線画が描かれてから色が重なる ／ shapes: 既定）
      --quiz-color-len 倍率     線画のクイズの、色が付いていく区間の長さ（0.5〜3。既定 1 = 6 秒）
      --title 文字   クイズの題（既定「これは何でしょう？」）。部品箱の動画では絵のまわりの余白に出す（「上の行|下の行」で 2 行）
      --answer 文字  クイズの答え（最後に写真に重ねる）
      --quiz-texts 文言,文言,文言  クイズの 3 つの席（ヒント 1・ヒント 2・正解は…）の文言（既定「ヒント 1,ヒント 2,正解は…」。空なら文字なしで止める）
  エフェクト（描いた図形と元の写真から作るループの動画。GDR-ANIM-017）:
      --effect FILE  エフェクトの動画（MP4。画面の長い辺は 1920 まで。元の写真の上で図形の写しが動く）
      --effect-type 名前  種類（既定 sakura。散る: sakura 桜・petals 花びら・leaves 落ち葉・embers 火の粉・tornado 竜巻 ／
                    降る: snow 雪・rain 雨・confetti 紙吹雪・sakura-storm 桜吹雪・bubbles シャボン玉 ／
                    光る: fireflies 蛍・aurora オーロラ・rainbow 虹・meteor 流れ星・meteor-shower 流星群・
                    lightning 雷・sparkle 光の粒・stars 星空・moon 月・sun 太陽・butterflies 蝶 ／ 揺らす: mirage 蜃気楼・ripple 波紋・sway そよぐ・motion 色の動き ／
                    崩す（一度きり）: tornado-away 竜巻で崩れる・tornado-build 竜巻が組み上げる・sand 砂になって描いた絵へ・sand-away 砂になって消える・
                    wildfire 野火で描いた絵へ・wildfire-away 野火で燃え尽きる（値は --effect-fire-*。使い方の終わり）・
                    blackhole-away 黒い穴に吸い込まれる・blackhole-build 黒い穴から組み上がる（値は --effect-hole-*。使い方の終わり））
      --effect-under FILE  野火で下に現れる絵（描いた絵・焼け野原の代わり。写真の縦横比に真ん中で切り抜く。--effect-alpha とは使えない）。
                    何回でも書け、書いた順に 写真 → 1 枚目 → 2 枚目 … と燃え継ぐ（8 枚まで。最後の絵は残す。燃やすなら --effect-fire-last burn）。
                    段ごとの火の付く所は --effect-at を段の数だけ（書かなければ 下の真ん中 → 左下 → 右下 を回す）
      --effect-region FILE  範囲（--region と同じ形）。散る: 写しにする図形を選ぶ範囲 ／ 光る・揺らす: 出る所（既定は種類ごと。空は絵の上半分など）
                    （降る族は使わない）
      --effect-color 色  色（rrggbb をカンマで）。散る: 写しにする図形の色（塗りの色との差 48 以内。既定は種類の色）／
                    光る: 光の色 ／ 紙吹雪・蝶: 紙と羽の色（既定は写真から取る）
      --effect-wind 度  風の向き（0 右へ・90 上へ・180 左へ・270 下へ。既定は種類ごと。sakura 180）
      --effect-amount 倍率  量（0.1〜5。既定 1）
      --effect-count 枚数  量を「画面の中に同時に出ている枚数の平均」で（1〜10000。sakura・petals・leaves。--effect-amount とは一緒に使えない）
      --effect-len 秒  長さ（10〜60。既定 15。頭と終わりがつながる。崩す族は一度きり）。散り方は --seed で変わる
      --effect-dim 割合  背景を暗くする（0〜1。既定 0。光る族を明るい写真で見せるとき）
      --effect-alpha  エフェクトだけを透明付きの動画で（--effect は .mov。ProRes 4444。写真は入れない。編集ソフトで写真と重ねる。散る・降る・光る族と sway・motion・砂・野火。sway・motion は描く所の外が透明。砂・野火は崩れた所・燃え尽きた所が透明で、野火の重ね方は通常だけ）
      --effect-slide 向き[,速さ]|none  砂で絵が流れる向き（度。0 右へ・90 上へ・180 左へ・270 下へ）と速さ（絵の幅の割合毎秒。0〜0.5。既定 180,0.09。
                    none で流れない。sand・sand-away・sakura・petals・leaves（花びらの組はループがつながるよう速さを丸める）。砂の粒は、--effect-wind を付けなければ流れの向きへ飛ぶ）
      --effect-sway 組  sway でそよがせる色の組（何回でも）。組 = 色,色,…[:tol=許す差][:amp=強さ][:speed=速さ][:near=近くの範囲][:region=ファイル+ファイル…]
                    （既定 tol=48・amp=1・speed=1・near=0.022。region はその組だけの範囲で --region と同じ形（いくつでも。region= の繰り返しでもよい。どれかの中なら選ぶ）。
                    --effect-region は全部の組の範囲。--effect-color 色 だけでも 1 組になる）
      --effect-motion 組  motion で動かす色の組（何回でも）。組 = 色,色,…[:move=型][:キー=値]…。型は spin 自転・swing 首振り・orbit ぐるぐる・
                    turn まとめて回る・pulse 脈打つ・bob 弾む。キーは使い方の終わり。--effect-color 色 だけなら move=spin の 1 組。GDR-ANIM-047）
      --effect-pick FILE.svg  sway・motion で選ぶ図形を確かめる SVG だけを書く（選んだ図形は元の色・ほかは薄い灰色・box は枠。動画は書かない。GDR-ANIM-048）
      --effect-at X,Y  竜巻の足元・砂の崩れの始まり・野火の火の付く所・黒い穴の中心（元の絵の座標。tornado・tornado-away・tornado-build・sand・sand-away・wildfire・wildfire-away・
                    blackhole-away・blackhole-build。既定は種類ごと。竜巻は下の端の真ん中・砂と黒い穴は真ん中・野火は横 0.5・縦 0.9。
      --shape 種類   図形の種類（ellipse・triangle・rect をカンマで並べる。mix は 3 種。digit は数字の形で単独。既定 ellipse）
      --colors N     絵から N 色（2〜64）を選び、図形の色をその中から選ぶ
      --palette 色   図形の色を指定の色から選ぶ（rrggbb をカンマで並べる。# は付けなくてよい）
      --style 名前   作風（poster・woodcut・lowpoly・mosaic・abstract・icon・brush・placeholder・
                     sketch・pencil・pointillism・watercolor・mono・sepia・blueprint・chalk・popart・comic・
                     stainedglass・colorpencil・neon・pixelart・binary）。明示したオプションが勝つ
                     （binary は 0/1 の画面: 数字の格子に 0 と 1 を並べ、色を絵に合わせる。地は黒）
      --ground auto|rrggbb|画像|動画  図形を置き始める前の下地（既定 auto = 描く範囲の平均の色。値は --ground-*。使い方の終わり）
      --region FILE  描く範囲（多角形か白黒の絵。外は描かず、SVG でも切り抜く）
      --holes FILE   穴（多角形か白黒の絵。まわりの色で埋めてから描く。手前の層に隠れる所）
      --fill h|v|s   穴の埋め方（h：左右から混ぜる・既定 ／ v：下から写す ／ s：まわりからなめらかに）
      --grow N       穴を広げる幅（元の絵の画素。既定 3）
      --layers FILE  層の設定ファイル。層を順に描き、1 つの SVG と層ごとの SVG を書く
      --preview FILE 層を重ねて動かして見る HTML を書く（--layers と一緒に使う）
      --preview-mode mouse|scroll  プレビューの動かし方（scroll はスクロールで動き、ページに貼れる形。層の SVG を img で読む）

入力は BMP。ほかの形式（JPEG・PNG・HEIC など）は macOS・iOS の ImageIO で読む（向きを直し、色は sRGB に）。
多角形のファイルは 1 行に 1 つ、元の絵の座標で x y x y …
絵の範囲・穴は元の絵と同じ大きさで、明るい所（明るさが半分以上）が内側。
層の設定は 1 行に 1 層「名前 キー=値 …」（キー: n region holes input fill grow depth shape colors palette。input はその層だけの目標の絵）。上の行が奥。";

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

/// 使い方の文（表から読むオプションの節を足す。GDR-ANIM-028）
fn usage() -> String {
    let music = opts::Set::new(audio::MUSIC_PREFIX, audio::MUSIC_SPECS).usage();
    let au = opts::Set::new(audio::AUDIO_PREFIX, audio::AUDIO_SPECS).usage();
    let cu = opts::Set::new(parts::CUE_PREFIX, parts::CUE_SPECS).usage();
    let se = opts::Set::new(audio::SE_PREFIX, audio::SE_SPECS).usage();
    let sy = opts::Set::new(synth::PREFIX, synth::SPECS).usage();
    let ff = opts::Set::new(synth::FANFARE_PREFIX, synth::FANFARE_SPECS).usage();
    let dr = opts::Set::new(synth::DRUMROLL_PREFIX, synth::DRUMROLL_SPECS).usage();
    let wh = opts::Set::new(synth::WHOOSH_PREFIX, synth::WHOOSH_SPECS).usage();
    let fi = opts::Set::new(finale::PREFIX, finale::SPECS).usage();
    let ji = opts::Set::new(audio::JINGLE_PREFIX, audio::JINGLE_SPECS).usage();
    let fire = effect::fire::defaults().usage();
    let hole = effect::hole::defaults().usage_without(effect::hole::MOVE_KEYS);
    let motion = effect::motion::keys_help();
    let video = effect::video::defaults().usage();
    let grain = grain::defaults().usage();
    let digit = digit::defaults().usage();
    let stream = parts::stream::defaults().usage();
    let order = parts::pattern::defaults().usage();
    let avu = parts::pattern::av_defaults().usage();
    let br = breathe::defaults().usage();
    let ob = orbit::defaults().usage();
    let tos = toss::defaults().usage();
    let so = song::defaults().usage();
    let mv = replay::defaults().usage();
    let gr = ground::defaults().usage();
    format!(
        "{USAGE}\n\n部品箱の刺激の演出（--parts-hype と一緒に。倍率は 0 でなし・1 で既定。秒はコマに丸める。番号は 1 特大 … 6 超極小）:\n{}\n部品箱の動画に差し込む曲（MP4 に AAC で入れる。GDR-IO-017）:\n      --parts-music ファイル  曲（MP3・M4A・WAV・AIFF など OS が読める音。曲の条件は使う人の責任）\n      --parts-music-loop  使う区間が動画より短いとき繰り返す\n{music}{au}\n部品箱の動画の合図の表（{{名前}}.cues.txt。時刻・種類 land big box charge reveal finale・強さ。GDR-ANIM-029）:\n      --parts-cues ファイル  書き先（既定は動画の名前.cues.txt）\n      --no-parts-cues  書かない\n{cu}\n部品箱の動画の効果音（合図の表の行の時刻に鳴らす。GDR-IO-018）:\n      --parts-se 種類=ファイル[@倍率]+ファイル…,…  種類は land big box charge reveal finale。+ で並べると選び方で替わる。big を書かなければ land の音。
                    ファイルの代わりに synth で kasane が作る音・none で音無し。=のない synth は 5 種類（finale 以外）をまとめて synth に（書いた種類が勝つ）\n{se}\nはまる音を図形から作る（--parts-se の land・big に synth と書く。叩いた膜の固有振動の比を形から・基音を大きさから・音色と響きを色から・左右を位置から。GDR-IO-020）:\n{sy}\n答えのジャジャーン（--parts-se の reveal・finale に synth と書く。金管の和音・シンバル・キック・締めのティンパニ。GDR-IO-021）:\n{ff}\nドラムロール（--parts-se の charge に synth と書く。答えの瞬間に鳴り終わる。GDR-IO-021）:\n{dr}\n箱の音（--parts-se の box に synth と書く。風が通る音。GDR-IO-021）:\n{wh}\n部品箱の動画の完成形（写真）に重ねる文字（何段でも。段は順に出る。段ごとの値はカンマで。GDR-ANIM-030）:\n      --parts-finale-text 文字  1 段（何回でも書ける。| でも段を分ける）\n      --parts-finale-cta  既定の文言 2 段（「詳細は説明欄に ↓」・「チャンネル登録・高評価もよろしくね」）\n{fi}部品箱の動画のジングル（場面で 1 回鳴らす短い曲。鳴っている間は曲を止める。GDR-IO-019）:\n      --parts-jingle 場所=ファイル[@倍率]+ファイル…,…  場所は open charge reveal finale end（end は鳴り終わりを動画の終わりに合わせる）。+ で並べると動画ごとに替わる（--parts-jingle-index）\n      --parts-jingle-extend  最後のジングルが鳴り終わるまで完成形を延ばす\n{ji}\n野火（--effect-type wildfire・wildfire-away と一緒に。秒の値で長さが足りなければ誤り。GDR-ANIM-031）:\n{fire}\n色の動きの組のキー（--effect-motion 色,…:キー=値:…。その型で使わないキーは誤り。GDR-ANIM-047）:\n{motion}\n黒い穴（--effect-type blackhole-away・blackhole-build と一緒に。穴の中心は --effect-at・既定は絵の真ん中。秒の値で長さが足りなければ誤り。GDR-ANIM-041）:\n{hole}\n野火の動画の層（入力・--effect-under に動画 .mp4・.mov・.m4v を書いたとき。層 0 が入力・層 k が k 番目の --effect-under。層ごとの値はカンマで。GDR-ANIM-036）:\n{video}\n動画を図形で描き、図形の粒度を時刻で変える（--video と一緒に。各コマはその時刻の粒度で描き上げた絵。図形はコマをまたいで引き継ぐ。GDR-ANIM-037・GDR-FIT-017）:\n{grain}\n数字の図形（--shape digit と一緒に。GDR-FIT-016）:\n{digit}\n部品箱の動画の部品の出し方（--parts と一緒に）:\n      --parts-ui box|stream  box は箱 UI（既定。箱から部品を運ぶ）・stream はストリーム UI（箱を使わず、右から流れる列の部品が左の端から絵へはまる。数字の図形なら数字の列が数字の図形に変わる）\nストリーム UI の値（--parts-ui stream と一緒に）:\n{stream}\n部品が飛ぶ順（雪崩・ストリーム UI と一緒に。順の値を図形ごとに求めて、雪崩は段ごとに・ストリーム UI は全部を 1 つの順（--parts-order-group size で大きさの段ごと）で飛ばす。完成形は SVG と同じ。GDR-ANIM-056）:\n{order}\n雪崩の時間（雪崩と一緒に。既定は今の雪崩）:\n{avu}\n彫刻（--orbit と一緒に。GDR-ANIM-052・055）:\n{ob}\n投げる動画（--toss と一緒に。GDR-ANIM-059・GDR-FIT-029）:\n{tos}\n曲が描く絵（--song と一緒に。GDR-ANIM-053）:\n{so}\n息をする静止画（--breathe と一緒に。GDR-ANIM-054）:\n{br}\n制作の過程の動画（--movie と一緒に。GDR-IO-028）:\n{mv}\n開始時の下地（--ground に画像か動画を書いたとき。GDR-FIT-025）:\n{gr}",
        hype::defaults().usage()
    )
}

/// 引数（コマンドの名前を除く）で kasane を走らせる。戻り値は終了コード（0 成功・1 失敗・2 使い方の誤り）と文:
/// 誤りなら誤りの 1 行（使い方の全文は付けない。GDR-CLI-008）、`-h` なら終了コード 0 と使い方、成功なら空。
/// CLI とアプリの入口（`kasane_run`）が共に使う（GDR-DEV-003）。`kasane -h` の案内は CLI（`cli_main`）だけが足す
pub fn run_args(args: impl Iterator<Item = String>) -> (i32, String) {
    // オプションのファイル（GDR-CLI-006）: 書いた場所に語を差し込む（コマンドに書いたのと同じ扱い）
    let (args, files) = match expand_args(args) {
        Ok(v) => v,
        Err(e) => return (2, e),
    };
    let mut o = match parse_args(args.into_iter()) {
        Ok(o) => o,
        Err(e) if e.is_empty() => return (0, usage()),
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
