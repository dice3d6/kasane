//! コマンドラインの読み方と、描く・書き出すの流れ（GDR-DEV-003 で src/main.rs から移した）。

use crate::effect::Fx as _;
use crate::{anim, audio, bmp, camera, dgrid, digit, effect, finale, fit, glyph, order, grain, ground, hype, iocheck, layers, mask, morph, movie, opts, palette, parts, platform, prep, quiz, rng, scenario, silhouette, synth, textsrc};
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

const USAGE: &str = "使い方: kasane 入力 出力.svg [オプション]
      kasane --digit-read 絵.svg  数字の図形の SVG に埋めた文（--digit-message）を読み戻して出す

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
      --draft        -q draft の別名（速く粗く試す）
      --movie FILE   制作の過程を MP4 の動画（10 秒ほど）に書く（macOS・iOS だけ。1 枚で描くときだけ）
      --video FILE   入力の動画（.mp4・.mov・.m4v）の各コマを図形で描いた MP4。図形の粒度が時刻で変わる（粗い → 細かい など。
                    値は --video-*。使い方の終わり）。--movie は 1 枚の絵の制作の過程、--video は動画そのものを描く。
                    図形の数の既定は 12000・評価の大きさの既定は 480。SVG は最後のコマの図形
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
                    （--parts-quiz・--parts-texts quiz のときは既定。--no-parts-avalanche で雪崩なし）
      --parts-music FILE  部品箱の動画に曲を差し込む（始まり・音量・フェード・ループは --parts-music-*。終わりの節）
      --parts-se 種類=ファイル,…  部品箱の動画の合図（はまる・大物・箱・溜め・答え・完成形）の時刻に効果音を鳴らす（--parts-se-*。終わりの節）
      --parts-jingle 場所=ファイル,…  部品箱の動画の場面（頭・溜め・答え・完成形・終わり）でジングルを鳴らす（--parts-jingle-*。終わりの節）
      --parts-finale-text 文字  部品箱の動画の完成形（写真）に重ねる文字（何回でも。--parts-finale-cta で誘導の既定の 2 段。終わりの節）
      --parts-hype   部品箱の動画に刺激の演出（ポップ・揺れ・溜め・メーター・札・正解前の集中線・閃光と紙吹雪。値は --parts-hype-*。終わりの節）
      --no-parts-burst  部品箱の動画の終わりで図形をはじけさせず、その場で薄れて写真へ（時刻は同じ。--parts-burst ではじける。既定）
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
                    lightning 雷・sparkle 光の粒・stars 星空・moon 月・sun 太陽・butterflies 蝶 ／ 揺らす: mirage 蜃気楼・ripple 波紋 ／
                    崩す（一度きり）: tornado-away 竜巻で崩れる・tornado-build 竜巻が組み上げる・sand 砂になって描いた絵へ・sand-away 砂になって消える・
                    wildfire 野火で描いた絵へ・wildfire-away 野火で燃え尽きる（値は --effect-fire-*。使い方の終わり）・
                    blackhole-away 黒い穴に吸い込まれる・blackhole-build 黒い穴から組み上がる・blackhole-move 黒い穴が動いて組み上げ直す（値は --effect-hole-*。使い方の終わり））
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
      --effect-alpha  エフェクトだけを透明付きの動画で（--effect は .mov。ProRes 4444。写真は入れない。編集ソフトで写真と重ねる。散る・降る・光る族と砂・野火。砂・野火は崩れた所・燃え尽きた所が透明で、野火の重ね方は通常だけ）
      --effect-slide 向き[,速さ]|none  砂で絵が流れる向き（度。0 右へ・90 上へ・180 左へ・270 下へ）と速さ（絵の幅の割合毎秒。0〜0.5。既定 180,0.09。
                    none で流れない。sand・sand-away・sakura・petals・leaves（花びらの組はループがつながるよう速さを丸める）。砂の粒は、--effect-wind を付けなければ流れの向きへ飛ぶ）
      --effect-sway 組  sway でそよがせる色の組（何回でも）。組 = 色,色,…[:tol=許す差][:amp=強さ][:speed=速さ][:near=近くの範囲][:region=ファイル+ファイル…]
                    （既定 tol=48・amp=1・speed=1・near=0.022。region はその組だけの範囲で --region と同じ形（いくつでも。region= の繰り返しでもよい。どれかの中なら選ぶ）。
                    --effect-region は全部の組の範囲。--effect-color 色 だけでも 1 組になる）
      --effect-at X,Y  竜巻の足元・砂の崩れの始まり・野火の火の付く所・黒い穴の中心（元の絵の座標。tornado・tornado-away・tornado-build・sand・sand-away・wildfire・wildfire-away・
                    blackhole-away・blackhole-build・blackhole-move。既定は種類ごと。竜巻は下の端の真ん中・砂と黒い穴は真ん中・野火は横 0.5・縦 0.9。
                    blackhole-move は 2 回まで: 吸い込む穴・組み上げる穴（既定は横 30% と、それを左右に返した所）
      --shape 種類   図形の種類（ellipse・triangle・rect をカンマで並べる。mix は 3 種。digit は数字の形で単独。既定 ellipse）
      --colors N     絵から N 色（2〜64）を選び、図形の色をその中から選ぶ
      --palette 色   図形の色を指定の色から選ぶ（rrggbb をカンマで並べる。# は付けなくてよい）
      --style 名前   作風（poster・woodcut・lowpoly・mosaic・abstract・icon・brush・placeholder・
                     sketch・pencil・pointillism・watercolor・mono・sepia・blueprint・chalk・popart・comic・
                     stainedglass・colorpencil・neon・pixelart・binary）。明示したオプションが勝つ
                     （binary は 0/1 の画面: 数字の格子に 0 と 1 を並べ、色を絵に合わせる。地は黒）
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
層の設定は 1 行に 1 層「名前 キー=値 …」（キー: n region holes fill grow depth shape colors palette）。上の行が奥。";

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
    /// 精度の段階（LEVELS の添字）と、指定した名前（--draft との食い違いの確かめ）
    quality: usize,
    quality_set: Option<&'static str>,
    movie: Option<String>,
    /// 動画を図形で描き、粒度を時刻で変える動画の出口（GDR-ANIM-037）
    video_out: Option<String>,
    /// その値（`--video-*`）
    grain_set: opts::Set,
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
    set: Set,
    layers: Option<String>,
    preview: Option<String>,
    /// 層ごとのオプション（-n・--region・--holes・--fill・--grow・--shape）を指定したか
    per_layer: bool,
    /// `--args` で読んだファイル（`run_args` が入れる。書き出しで上書きしないか確かめる。GDR-CLI-007）
    args_files: Vec<String>,
}

/// 明示したオプション（スタイルの値より優先する）
#[derive(Debug, Default)]
struct Set {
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

/// 作風の組の、足した値の既定（使わない）
const PLAIN: Style = Style { name: "", kinds: "ellipse", n: 45000, alpha: 0.5, colors: None, batch: None, size: None, pow: None, min_r: None, elong: None, prep: &[], palette: None, base: None, cap: None, circle: false, stroke: None, grid: None, digit: &[] };
const WHITE: [u8; 3] = [255, 255, 255];
const INK: [u8; 3] = [32, 32, 32];
const BLUE: [u8; 3] = [31, 78, 140];
const BOARD: [u8; 3] = [47, 74, 58];
const CHALK: [u8; 3] = [238, 238, 230];

const STYLES: [Style; 24] = [
    Style { name: "poster", kinds: "ellipse", n: 4500, alpha: 1.0, colors: Some(6), batch: None, size: None, pow: None, min_r: Some(3.0), elong: None, ..PLAIN },
    Style { name: "woodcut", kinds: "triangle", n: 4500, alpha: 1.0, colors: Some(3), batch: None, size: None, pow: None, min_r: Some(1.0), elong: None, ..PLAIN },
    Style { name: "lowpoly", kinds: "triangle", n: 600, alpha: 1.0, colors: None, batch: None, size: None, pow: Some(3.0), min_r: None, elong: None, ..PLAIN },
    Style { name: "mosaic", kinds: "rect", n: 800, alpha: 1.0, colors: None, batch: None, size: None, pow: Some(3.0), min_r: None, elong: None, ..PLAIN },
    Style { name: "abstract", kinds: "ellipse", n: 225, alpha: 0.5, colors: None, batch: Some(1), size: None, pow: Some(2.0), min_r: None, elong: None, ..PLAIN },
    Style { name: "icon", kinds: "ellipse,triangle", n: 900, alpha: 1.0, colors: Some(4), batch: None, size: None, pow: None, min_r: Some(3.0), elong: None, ..PLAIN },
    Style { name: "brush", kinds: "ellipse", n: 1500, alpha: 0.8, colors: None, batch: None, size: None, pow: None, min_r: Some(2.5), elong: Some(6.0), ..PLAIN },
    // GDR-CLI-003（スプリント 16）。値はたたき台で、描いて見て決める
    Style { name: "sketch", n: 3000, alpha: 0.9, min_r: Some(1.0), elong: Some(6.0), prep: &[prep::Step::Lines { fg: INK, bg: WHITE }], palette: Some("ffffff,202020"), base: Some(WHITE), ..PLAIN },
    Style { name: "pencil", n: 6000, alpha: 0.35, min_r: Some(0.8), elong: Some(8.0), prep: &[prep::Step::Paper], palette: Some("ffffff,303030"), base: Some(WHITE), cap: Some(0.04), ..PLAIN },
    Style { name: "pointillism", n: 6000, alpha: 1.0, prep: &[prep::Step::Vivid(1.8)], cap: Some(0.015), circle: true, ..PLAIN },
    Style { name: "watercolor", n: 600, alpha: 0.3, min_r: Some(3.0), prep: &[prep::Step::Vivid(1.4), prep::Step::Blur], base: Some(WHITE), ..PLAIN },
    Style { name: "mono", prep: &[prep::Step::Gray], ..PLAIN },
    Style { name: "sepia", prep: &[prep::Step::Sepia], ..PLAIN },
    Style { name: "blueprint", n: 3000, alpha: 0.9, min_r: Some(1.0), elong: Some(6.0), prep: &[prep::Step::Lines { fg: WHITE, bg: BLUE }], palette: Some("1f4e8c,ffffff"), base: Some(BLUE), ..PLAIN },
    Style { name: "chalk", n: 3000, alpha: 0.6, min_r: Some(1.2), elong: Some(4.0), prep: &[prep::Step::Lines { fg: CHALK, bg: BOARD }], palette: Some("2f4a3a,eeeee6"), base: Some(BOARD), ..PLAIN },
    Style { name: "popart", n: 4500, alpha: 1.0, min_r: Some(3.0), prep: &[prep::Step::Vivid(2.5)], palette: Some("ff2d6f,ffd400,00b4ff,1b1b1b,ffffff"), ..PLAIN },
    Style { name: "comic", n: 4500, alpha: 1.0, colors: Some(7), min_r: Some(1.0), prep: &[prep::Step::Ink], ..PLAIN },
    // GDR-CLI-004（スプリント 18）
    Style { name: "stainedglass", kinds: "triangle", n: 800, alpha: 1.0, colors: Some(10), pow: Some(5.0), min_r: Some(5.5), prep: &[prep::Step::Vivid(2.2)], stroke: Some(([40, 36, 32], 0.0025)), ..PLAIN },
    Style { name: "colorpencil", n: 3500, alpha: 0.35, min_r: Some(0.8), elong: Some(8.0), prep: &[prep::Step::CPaper], base: Some(WHITE), cap: Some(0.04), ..PLAIN },
    Style { name: "neon", n: 3000, alpha: 0.8, min_r: Some(1.0), elong: Some(6.0), prep: &[prep::Step::Neon], base: Some([12, 12, 20]), ..PLAIN },
    // GDR-CLI-005（スプリント 21）
    Style { name: "pixelart", kinds: "rect", n: 3000, alpha: 1.0, colors: Some(16), size: Some(768.0), min_r: Some(0.5), prep: &[prep::Step::Pixelate(64)], grid: Some(64), ..PLAIN },
    // 0/1 の画面（GDR-FIT-018）: 数字の格子に 0 と 1 を並べ、色を絵に合わせる。地は黒。値は試作で決めた（スプリント 63 §4.2）
    // 線の AA（字の線で輪郭をなぞる。GDR-FIT-019）: 線画にして、線の字の中から合う字を選ぶ。頭は全角の空白（何も置かない）
    Style { name: "aa", kinds: "digit", n: 1, alpha: 1.0, size: Some(1200.0), prep: &[prep::Step::Lines { fg: INK, bg: WHITE }], palette: Some("ffffff,202020"), base: Some(WHITE), digit: &[("chars", "\u{3000}／＼｜＿ー（）ノ丶ヽ〉〈⌒"), ("grid", "60"), ("grid-gap", "0"), ("font", "HiraginoSans-W3"), ("grid-pick", "delta")], ..PLAIN },
    Style { name: "binary", kinds: "digit", n: 1, alpha: 1.0, size: Some(960.0), base: Some([0, 0, 0]), digit: &[("set", "01"), ("grid", "96"), ("grid-gap", "0.05"), ("font", "Menlo-Bold")], ..PLAIN },
    Style { name: "placeholder", kinds: "ellipse", n: 60, alpha: 0.5, colors: None, batch: Some(1), size: Some(64.0), pow: None, min_r: None, elong: None, ..PLAIN },
];

/// パレットのときの細さの下限の既定（スタイルがなければ。GDR-FIT-007）
const PALETTE_MIN_R: f64 = 3.0;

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

const LEVELS: [Level; 5] = [
    Level { name: "draft", size: Some(220.0), num: 1, den: 20, k: 4, batch: 4 },
    Level { name: "low", size: None, num: 1, den: 4, k: 1, batch: 16 },
    Level { name: "normal", size: None, num: 1, den: 1, k: 4, batch: 16 },
    Level { name: "high", size: None, num: 2, den: 1, k: 4, batch: 16 },
    Level { name: "max", size: None, num: 3, den: 1, k: 8, batch: 16 },
];
const NORMAL: usize = 2;

/// 段階を決める。--draft と違う段階を一緒に指定したら止める
fn set_quality(o: &mut Opt, v: &str) -> Result<(), String> {
    let i = LEVELS.iter().position(|l| l.name == v).ok_or_else(|| {
        format!("-q の段階は {} です: {v}", LEVELS.iter().map(|l| l.name).collect::<Vec<_>>().join("・"))
    })?;
    if let Some(prev) = o.quality_set
        && prev != LEVELS[i].name
    {
        return Err(format!("精度の段階が 2 つ指定されています: {prev} と {}", LEVELS[i].name));
    }
    o.quality = i;
    o.quality_set = Some(LEVELS[i].name);
    Ok(())
}

/// 数の上限（打ち間違い＝桁違いを止める高さ。今の正しい使い方の最大の 10 倍前後。GDR-CLI-009）。
/// -n は -q の倍率を掛ける前（層の設定の n も同じ）。-s は作風の値にも掛かる（作風の値はこれより小さい）
const LIMIT_SHAPES: usize = 1_000_000;
const LIMIT_SIZE: f64 = 8192.0;
const LIMIT_SEARCHES: usize = 1024;
const LIMIT_BATCH: usize = 1024;
const LIMIT_THREADS: usize = 1024;
/// -e の途中の SVG の枚数
const LIMIT_STEPS: usize = 1000;

/// 何回でも書けるオプション（書いた順に足されていく。GDR-CLI-009）
const REPEATABLE: &[&str] = &["--effect-under", "--effect-at", "--effect-sway", "--parts-finale-text", "--parts-script"];

/// 手書きのオプションの名前（短い別名・対の旗は 1 つの名前にそろえる）。表のオプション・位置の引数は None。
/// `--draft` と `-q` は別の名前（`--draft -q draft` は GDR-CLI-001 のまま通る）
fn hand_name(a: &str) -> Option<&'static str> {
    const ALIAS: &[(&str, &str)] = &[
        ("-n", "--shapes"), ("-e", "--every"), ("-s", "--size"), ("-a", "--alpha"), ("-k", "--searches"), ("-q", "--quality"), ("-j", "--threads"), ("-h", "--help"),
        ("--no-parts-avalanche", "--parts-avalanche"), ("--no-parts-burst", "--parts-burst"),
    ];
    const HAND: &[&str] = &[
        "--alpha", "--anim", "--answer", "--aspect", "--batch", "--camera", "--colors", "--draft", "--effect", "--effect-alpha", "--effect-amount", "--effect-at", "--effect-color",
        "--effect-count", "--effect-dim", "--effect-len", "--effect-region", "--effect-slide", "--effect-sway", "--effect-type", "--effect-under", "--effect-wind", "--every", "--fill",
        "--ground", "--grow", "--help", "--holes", "--layers", "--morph", "--movie", "--no-paper", "--no-parts-cues", "--palette", "--parts", "--parts-avalanche", "--parts-burst", "--parts-cues",
        "--parts-finale-cta", "--parts-finale-text", "--parts-hype", "--parts-jingle", "--parts-jingle-extend", "--parts-music", "--parts-music-loop", "--parts-pause", "--parts-quiz",
        "--parts-reverse", "--parts-script", "--parts-se", "--parts-texts", "--parts-ui", "--pow", "--preview", "--preview-mode", "--quality", "--quiz", "--quiz-color-len",
        "--quiz-from", "--quiz-texts", "--region", "--searches", "--seed", "--shape", "--shapes", "--size", "--style", "--threads", "--title", "--to", "--video",
    ];
    let a = ALIAS.iter().find(|(s, _)| *s == a).map_or(a, |(_, l)| l);
    HAND.iter().find(|&&h| h == a).copied()
}

fn num<T: std::str::FromStr>(k: &str, v: Option<String>) -> Result<T, String> {
    let v = v.ok_or(format!("{k} に値がありません"))?;
    v.parse().map_err(|_| format!("{k} の値が読めません: {v}"))
}

fn parse_args(args: impl Iterator<Item = String>) -> Result<Opt, String> {
    let mut pos = Vec::new();
    let mut o = Opt {
        input: String::new(),
        output: String::new(),
        shapes: 45000,
        every: None,
        size: None,
        alpha: 0.5,
        seed: 0,
        searches: None,
        batch: None,
        pow: 12.0,
        threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4),
        quality: NORMAL,
        quality_set: None,
        movie: None,
        video_out: None,
        grain_set: grain::defaults(),
        aspect: None,
        camera: None,
        anim: None,
        no_paper: false,
        quiz_lines: false,
        quiz_color_len: None,
        parts: None,
        parts_texts: None,
        quiz_words: None,
        parts_pause: parts::PAUSE,
        parts_avalanche: false,
        parts_av: None,
        parts_burst: None,
        parts_reverse: false,
        parts_ui: None,
        parts_script: Vec::new(),
        ground: "auto".into(),
        ground_set: ground::defaults(),
        parts_stream: false,
        stream_set: parts::stream::defaults(),
        parts_shot: false,
        shot_set: parts::shot::defaults(),
        parts_quiz: false,
        hype: false,
        hype_set: hype::defaults(),
        music: None,
        music_loop: false,
        music_set: opts::Set::new(audio::MUSIC_PREFIX, audio::MUSIC_SPECS),
        audio_set: opts::Set::new(audio::AUDIO_PREFIX, audio::AUDIO_SPECS),
        cues: None,
        no_cues: false,
        cue_set: opts::Set::new(parts::CUE_PREFIX, parts::CUE_SPECS),
        se: None,
        se_set: opts::Set::new(audio::SE_PREFIX, audio::SE_SPECS),
        synth_set: opts::Set::new(synth::PREFIX, synth::SPECS),
        fanfare_set: opts::Set::new(synth::FANFARE_PREFIX, synth::FANFARE_SPECS),
        drumroll_set: opts::Set::new(synth::DRUMROLL_PREFIX, synth::DRUMROLL_SPECS),
        whoosh_set: opts::Set::new(synth::WHOOSH_PREFIX, synth::WHOOSH_SPECS),
        finale_texts: Vec::new(),
        finale_cta: false,
        finale_set: opts::Set::new(finale::PREFIX, finale::SPECS),
        jingle: None,
        jingle_extend: false,
        jingle_set: opts::Set::new(audio::JINGLE_PREFIX, audio::JINGLE_SPECS),
        effect: None,
        effect_type: None,
        effect_region: None,
        effect_color: None,
        effect_wind: None,
        effect_amount: None,
        effect_len: None,
        effect_dim: None,
        effect_at: None,
        effect_ats: Vec::new(),
        effect_alpha: false,
        effect_slide: None,
        fire_set: effect::fire::defaults(),
        hole_set: effect::hole::defaults(),
        video_set: effect::video::defaults(),
        digit_set: digit::defaults(),
        effect_under: Vec::new(),
        effect_count: None,
        effect_sway: Vec::new(),
        paper: None,
        morph: None,
        to: None,
        scroll: false,
        quiz: None,
        title: None,
        answer: None,
        region: None,
        holes: None,
        fill: Fill::Horizontal,
        grow: 3.0,
        kinds: Kinds::default(),
        colors: None,
        palette: None,
        style: None,
        min_r: None,
        elong: 1.0,
        set: Set::default(),
        layers: None,
        preview: None,
        per_layer: false,
        args_files: Vec::new(),
    };
    let mut it = args;
    // 2 回書いたら誤り（手書きのオプション。表のオプションは表が見る。GDR-CLI-009）
    let mut seen: Vec<(&'static str, String)> = Vec::new();
    while let Some(a) = it.next() {
        if let Some(name) = hand_name(&a) {
            if let Some((_, first)) = seen.iter().find(|(n, _)| *n == name) {
                let same = if *first == a { String::new() } else { format!("（{first} と {a} は同じことを決めるオプション）") };
                return Err(format!("{a} が 2 回あります{same}"));
            }
            if !REPEATABLE.contains(&name) {
                seen.push((name, a.clone()));
            }
        }
        match a.as_str() {
            "-h" | "--help" => return Err(String::new()),
            "-n" | "--shapes" => {
                o.shapes = num(&a, it.next())?;
                o.set.shapes = true;
                o.per_layer = true;
            }
            "-e" | "--every" => o.every = Some(num(&a, it.next())?),
            "-s" | "--size" => o.size = Some(num(&a, it.next())?),
            "-a" | "--alpha" => {
                o.alpha = num(&a, it.next())?;
                o.set.alpha = true;
            }
            "--seed" => {
                o.seed = num(&a, it.next())?;
                o.set.seed = true;
            }
            "-k" | "--searches" => {
                o.searches = Some(num(&a, it.next())?);
                o.set.searches = true;
            }
            "--batch" => {
                o.batch = Some(num(&a, it.next())?);
                o.set.batch = true;
            }
            "--pow" => {
                o.pow = num(&a, it.next())?;
                o.set.pow = true;
            }
            "--colors" => {
                let n: usize = num(&a, it.next())?;
                if !(2..=64).contains(&n) {
                    return Err("--colors は 2〜64 です".into());
                }
                o.colors = Some(n);
                o.per_layer = true;
            }
            "--palette" => {
                o.palette = Some(palette::parse(&it.next().ok_or("--palette に値がありません")?)?);
                o.per_layer = true;
            }
            "--style" => {
                let v = it.next().ok_or("--style に値がありません")?;
                o.style = Some(STYLES.iter().find(|st| st.name == v).ok_or_else(|| {
                    format!("--style は {} です: {v}", STYLES.iter().map(|st| st.name).collect::<Vec<_>>().join("・"))
                })?);
            }
            "-j" | "--threads" => {
                o.threads = num(&a, it.next())?;
                if !(1..=LIMIT_THREADS).contains(&o.threads) {
                    return Err(format!("--threads は 1〜{LIMIT_THREADS} です"));
                }
            }
            "--draft" => set_quality(&mut o, "draft")?,
            "-q" | "--quality" => {
                let v = it.next().ok_or("-q に値がありません（draft・low・normal・high・max）")?;
                set_quality(&mut o, &v)?;
            }
            "--movie" => o.movie = Some(it.next().ok_or("--movie に値がありません")?),
            "--video" => o.video_out = Some(it.next().ok_or("--video に値がありません")?),
            "--digit-read" => return Err("--digit-read はそれだけで使います（kasane --digit-read 絵.svg）".into()),
            "--quiz" => o.quiz = Some(it.next().ok_or("--quiz に値がありません")?),
            "--parts" => o.parts = Some(it.next().ok_or("--parts に値がありません")?),
            "--parts-reverse" => o.parts_reverse = true,
            "--parts-ui" => {
                let v = it.next().ok_or("--parts-ui に値がありません")?;
                if v != "box" && v != "stream" && v != "shot" {
                    return Err(format!("--parts-ui は box（箱 UI。既定）・stream（ストリーム UI）・shot（撃ち込む UI）です: {v}"));
                }
                if o.parts_ui.is_some() {
                    return Err("--parts-ui が 2 回あります".into());
                }
                o.parts_stream = v == "stream";
                o.parts_shot = v == "shot";
                o.parts_ui = Some(v);
            }
            "--parts-quiz" => o.parts_quiz = true,
            "--ground" => o.ground = it.next().ok_or("--ground に値がありません")?,
            "--parts-script" => o.parts_script.push(it.next().ok_or("--parts-script に値がありません")?),
            "--parts-hype" => o.hype = true,
            "--parts-music" => o.music = Some(it.next().ok_or("--parts-music に値がありません")?),
            "--parts-music-loop" => o.music_loop = true,
            "--parts-cues" => o.cues = Some(it.next().ok_or("--parts-cues に値がありません")?),
            "--no-parts-cues" => o.no_cues = true,
            "--parts-se" => o.se = Some(audio::parse_se(&it.next().ok_or("--parts-se に値がありません")?)?),
            "--parts-jingle" => o.jingle = Some(audio::parse_jingle(&it.next().ok_or("--parts-jingle に値がありません")?)?),
            "--parts-jingle-extend" => o.jingle_extend = true,
            "--parts-finale-text" => o.finale_texts.push(it.next().ok_or("--parts-finale-text に値がありません")?),
            "--parts-finale-cta" => o.finale_cta = true,
            "--effect-alpha" => o.effect_alpha = true,
            "--effect" => o.effect = Some(it.next().ok_or("--effect に値がありません")?),
            "--effect-type" => o.effect_type = Some(it.next().ok_or("--effect-type に値がありません")?),
            "--effect-region" => o.effect_region = Some(it.next().ok_or("--effect-region に値がありません")?),
            "--effect-color" => o.effect_color = Some(effect::parse_colors(&it.next().ok_or("--effect-color に値がありません")?)?),
            "--effect-wind" => o.effect_wind = Some(num(&a, it.next())?),
            "--effect-amount" => o.effect_amount = Some(num(&a, it.next())?),
            "--effect-len" => o.effect_len = Some(num(&a, it.next())?),
            "--effect-dim" => o.effect_dim = Some(num(&a, it.next())?),
            "--effect-sway" => o.effect_sway.push(effect::sway_group(&it.next().ok_or("--effect-sway に値がありません")?)?),
            "--effect-count" => {
                let v = it.next().ok_or("--effect-count に値がありません")?;
                o.effect_count = Some(v.trim().parse::<usize>().ok().filter(|n| (1..=10000).contains(n)).ok_or(format!("--effect-count は 1〜10000 の整数（画面の中に同時に出ている枚数の平均）です: {v}"))?);
            }
            "--effect-slide" => {
                let v = it.next().ok_or("--effect-slide に値がありません")?;
                let bad = || format!("--effect-slide は 向き（度）[,速さ（絵の幅の割合毎秒。0〜0.5）] か none です: {v}");
                o.effect_slide = Some(if v.trim() == "none" {
                    (0.0, 0.0)
                } else {
                    let p: Vec<f64> = v.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|_| bad())?;
                    if p.is_empty() || p.len() > 2 || !p[0].is_finite() || p.get(1).is_some_and(|s| !(0.0..=0.5).contains(s)) {
                        return Err(bad());
                    }
                    (p[0], p.get(1).copied().unwrap_or(SLIDE_SPEED))
                });
            }
            "--effect-at" => {
                let v = it.next().ok_or("--effect-at に値がありません")?;
                let p: Vec<f64> = v.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|_| format!("--effect-at は X,Y（元の絵の座標）です: {v}"))?;
                if p.len() != 2 || !p.iter().all(|x| x.is_finite()) {
                    return Err(format!("--effect-at は X,Y（元の絵の座標）です: {v}"));
                }
                o.effect_at = Some((p[0], p[1]));
                o.effect_ats.push((p[0], p[1]));
            }
            "--parts-avalanche" | "--no-parts-avalanche" => {
                let v = a == "--parts-avalanche";
                if o.parts_av == Some(!v) {
                    return Err("--parts-avalanche と --no-parts-avalanche は一緒に使えません".into());
                }
                o.parts_av = Some(v);
            }
            "--parts-burst" | "--no-parts-burst" => {
                let v = a == "--parts-burst";
                if o.parts_burst == Some(!v) {
                    return Err("--parts-burst と --no-parts-burst は一緒に使えません".into());
                }
                o.parts_burst = Some(v);
            }
            "--parts-texts" => o.parts_texts = Some(it.next().ok_or("--parts-texts に値がありません")?),
            "--quiz-texts" => o.quiz_words = Some(quiz_words(&it.next().ok_or("--quiz-texts に値がありません")?)?),
            "--parts-pause" => {
                let v: f64 = num(&a, it.next())?;
                if !(v.is_finite() && (0.0..=5.0).contains(&v)) {
                    return Err("--parts-pause は 0〜5（秒）です".into());
                }
                o.parts_pause = v;
            }
            "--quiz-color-len" => {
                let v: f64 = num(&a, it.next())?;
                if !(v.is_finite() && (0.5..=3.0).contains(&v)) {
                    return Err("--quiz-color-len は 0.5〜3 です".into());
                }
                o.quiz_color_len = Some(v);
            }
            "--quiz-from" => {
                o.quiz_lines = match it.next().as_deref() {
                    Some("lines") => true,
                    Some("shapes") => false,
                    Some(v) => return Err(format!("--quiz-from は lines か shapes です: {v}")),
                    None => return Err("--quiz-from に値がありません".into()),
                }
            }
            "--preview-mode" => {
                o.scroll = match it.next().as_deref() {
                    Some("mouse") => false,
                    Some("scroll") => true,
                    Some(v) => return Err(format!("--preview-mode は mouse か scroll です: {v}")),
                    None => return Err("--preview-mode に値がありません".into()),
                }
            }
            "--camera" => o.camera = Some(it.next().ok_or("--camera に値がありません")?),
            "--anim" => o.anim = Some(it.next().ok_or("--anim に値がありません")?),
            "--no-paper" => o.no_paper = true,
            "--morph" => o.morph = Some(it.next().ok_or("--morph に値がありません")?),
            "--to" => o.to = Some(it.next().ok_or("--to に値がありません")?),
            "--effect-under" => o.effect_under.push(it.next().ok_or("--effect-under に値がありません")?),
            "--aspect" => {
                let v = it.next().ok_or("--aspect に値がありません（例 9:16）")?;
                let bad = || format!("--aspect は 幅:高さ（例 9:16・1:1・4:5。比は 1:3〜3:1）です: {v}");
                let (a, b) = v.split_once(':').ok_or_else(bad)?;
                let (a, b): (usize, usize) = (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
                if a == 0 || b == 0 || a > 3 * b || b > 3 * a {
                    return Err(bad());
                }
                o.aspect = Some((a, b));
            }
            "--title" => o.title = Some(it.next().ok_or("--title に値がありません")?),
            "--answer" => o.answer = Some(it.next().ok_or("--answer に値がありません")?),
            "--region" => {
                o.region = Some(it.next().ok_or("--region に値がありません")?);
                o.per_layer = true;
            }
            "--holes" => {
                o.holes = Some(it.next().ok_or("--holes に値がありません")?);
                o.per_layer = true;
            }
            "--fill" => {
                let v = it.next().ok_or("--fill に値がありません")?;
                o.fill = Fill::parse(&v).ok_or_else(|| format!("--fill は h・v・s です: {v}"))?;
                o.per_layer = true;
            }
            "--grow" => {
                o.grow = num(&a, it.next())?;
                o.per_layer = true;
            }
            "--shape" => {
                o.set.kinds = true;
                o.kinds = Kinds::parse(&it.next().ok_or("--shape に値がありません（図形の数は -n / --shapes）")?)
                    .map_err(|e| format!("--shape: {e}（図形の数は -n / --shapes）"))?;
                o.per_layer = true;
            }
            "--layers" => o.layers = Some(it.next().ok_or("--layers に値がありません")?),
            "--preview" => o.preview = Some(it.next().ok_or("--preview に値がありません")?),
            s if o.hype_set.take(s, &mut it)? => {}
            s if o.music_set.take(s, &mut it)? => {}
            s if o.audio_set.take(s, &mut it)? => {}
            s if o.cue_set.take(s, &mut it)? => {}
            s if o.synth_set.take(s, &mut it)? => {}
            s if o.fanfare_set.take(s, &mut it)? => {}
            s if o.drumroll_set.take(s, &mut it)? => {}
            s if o.whoosh_set.take(s, &mut it)? => {}
            s if o.finale_set.take(s, &mut it)? => {}
            s if o.se_set.take(s, &mut it)? => {}
            s if o.jingle_set.take(s, &mut it)? => {}
            s if o.fire_set.take(s, &mut it)? => {}
            s if o.hole_set.take(s, &mut it)? => {}
            s if o.video_set.take(s, &mut it)? => {}
            s if o.grain_set.take(s, &mut it)? => {}
            s if o.digit_set.take(s, &mut it)? => {}
            s if o.stream_set.take(s, &mut it)? => {}
            s if o.shot_set.take(s, &mut it)? => {}
            s if o.ground_set.take(s, &mut it)? => {}
            s if s.starts_with('-') && s.len() > 1 => {
                let hint = if s.starts_with("--shape") { "（図形の種類は --shape、数は -n / --shapes）" } else { "" };
                return Err(format!("知らないオプション: {s}{hint}"));
            }
            _ => pos.push(a),
        }
    }
    if pos.len() != 2 {
        return Err("入力と出力を指定してください".into());
    }
    if o.colors.is_some() && o.palette.is_some() {
        return Err("--colors と --palette は一緒に使えません".into());
    }
    if let Some(st) = o.style {
        if o.layers.is_some() {
            return Err("--style は 1 枚で描くときだけ使えます（--layers と一緒には使えません）".into());
        }
        // スタイルは、明示していないオプションの既定を決める（明示 > スタイル > 段階。GDR-CLI-002）
        if !o.set.shapes {
            o.shapes = st.n;
        }
        if !o.set.alpha {
            o.alpha = st.alpha;
        }
        if !o.set.kinds {
            o.kinds = Kinds::parse(st.kinds)?;
        }
        if !o.set.pow && let Some(p) = st.pow {
            o.pow = p;
        }
        if o.colors.is_none() && o.palette.is_none() {
            o.colors = st.colors;
        }
        o.batch = o.batch.or(st.batch);
        o.size = o.size.or(st.size);
        o.min_r = st.min_r;
        o.elong = st.elong.unwrap_or(1.0);
        if o.no_paper {
            // 地を透明にできるのは、地の色と線の色の 2 色が決まった作風だけ（GDR-IO-010）
            let two = st.palette.map(|p| palette::parse(p)).transpose()?.filter(|p| p.len() == 2);
            match (two, st.base) {
                (Some(p), Some(b)) if o.colors.is_none() && o.palette.is_none() => {
                    let bg = b.map(|v| v as f64);
                    let fg = if p[0] == bg { p[1] } else { p[0] };
                    o.paper = Some((bg, fg));
                }
                _ => return Err("--no-paper は sketch・pencil・blueprint・chalk の作風で、--colors・--palette を付けないときだけ使えます".into()),
            }
        }
        if o.colors.is_none() && o.palette.is_none() && let Some(p) = st.palette {
            o.palette = Some(palette::parse(p)?);
        }
        for (k, v) in st.digit {
            o.digit_set.preset(k, v)?;
        }
    }
    if !(o.alpha > 0.0 && o.alpha <= 1.0) {
        return Err("--alpha は 0 より大きく 1 以下です".into());
    }
    // 上限は打ち間違い（桁違い）を止める高さ（GDR-CLI-009）
    if !(1..=LIMIT_SHAPES).contains(&o.shapes) {
        return Err(format!("--shapes は 1〜{LIMIT_SHAPES} です"));
    }
    if o.searches.is_some_and(|k| !(1..=LIMIT_SEARCHES).contains(&k)) {
        return Err(format!("--searches は 1〜{LIMIT_SEARCHES} です"));
    }
    if o.size.is_some_and(|s| !(s.is_finite() && (1.0..=LIMIT_SIZE).contains(&s))) {
        return Err(format!("--size は 1〜{LIMIT_SIZE} の数です"));
    }
    if o.batch.is_some_and(|b| !(1..=LIMIT_BATCH).contains(&b)) {
        return Err(format!("--batch は 1〜{LIMIT_BATCH} です"));
    }
    if !(o.pow.is_finite() && o.pow > 0.0) {
        return Err("--pow は 0 より大きい数です".into());
    }
    if !(o.grow.is_finite() && o.grow >= 0.0) {
        return Err("--grow は 0 以上の数です".into());
    }
    if o.layers.is_some() && o.per_layer {
        return Err("--layers のときは、-n・--region・--holes・--fill・--grow・--shape を層の設定に書いてください".into());
    }
    if o.layers.is_some() && o.every.is_some() {
        return Err("--layers と -e は一緒に使えません".into());
    }
    if o.preview.is_some() && o.layers.is_none() {
        return Err("--preview は --layers と一緒に使います".into());
    }
    if o.no_paper && o.style.is_none() {
        return Err("--no-paper は sketch・pencil・blueprint・chalk の作風と一緒に使います".into());
    }
    if o.scroll && o.preview.is_none() {
        return Err("--preview-mode は --preview と一緒に使います".into());
    }
    if let Some(c) = &o.camera {
        if !c.to_ascii_lowercase().ends_with(".mp4") {
            return Err(format!("--camera は .mp4 のファイルです: {c}"));
        }
        if o.layers.is_none() {
            return Err("--camera は --layers と一緒に使います".into());
        }
    }
    if let Some(c) = &o.anim {
        if !c.to_ascii_lowercase().ends_with(".mp4") {
            return Err(format!("--anim は .mp4 のファイルです: {c}"));
        }
        if o.layers.is_none() {
            return Err("--anim は --layers と一緒に使います".into());
        }
    }
    if o.morph.is_some() != o.to.is_some() {
        return Err("--morph と --to（変わった先の絵）は一緒に使います".into());
    }
    if let Some(c) = &o.morph {
        if !c.to_ascii_lowercase().ends_with(".mp4") {
            return Err(format!("--morph は .mp4 のファイルです: {c}"));
        }
        if o.layers.is_some() || o.movie.is_some() || o.quiz.is_some() || o.every.is_some() {
            return Err("--morph は --layers・--movie・--quiz・-e と一緒に使えません".into());
        }
        if o.kinds.only().is_none() {
            return Err("--morph は図形の種類が 1 つのときだけ使えます（--shape で 1 つにする）".into());
        }
    }
    if o.aspect.is_some() && o.movie.is_none() && o.quiz.is_none() && o.camera.is_none() && o.anim.is_none() && o.morph.is_none() && o.parts.is_none() && o.effect.is_none() {
        return Err("--aspect は動画（--movie・--quiz・--camera・--anim・--morph・--parts・--effect）と一緒に使います".into());
    }
    // 部品箱の動画は縦長（9:16）と横長（16:9）だけ（GDR-ANIM-010）。ほかの動画と一緒のときは、16:9 なら横長、ほかの比は部品箱では効かない
    if o.parts.is_some()
        && o.movie.is_none()
        && o.quiz.is_none()
        && o.camera.is_none()
        && o.anim.is_none()
        && o.morph.is_none()
        && o.effect.is_none()
        && let Some(a) = o.aspect
        && a != (9, 16)
        && a != (16, 9)
    {
        return Err(format!("--parts の --aspect は 9:16（縦長 720×1280。既定）か 16:9（横長 1280×720）です: {}:{}", a.0, a.1));
    }
    // 数字の図形（GDR-FIT-016）
    check_digit(&mut o)?;
    // 開始時の下地（GDR-FIT-025）
    check_ground(&o)?;
    hype::mark_ranges(o.hype_set.str("meter-digits-mark"))?;
    // ストリーム UI（--parts-ui stream。GDR-FIT-016 の追記）
    if let Some(k) = o.stream_set.given()
        && !o.parts_stream
    {
        return Err(format!("{k} は --parts-ui stream と一緒に使います"));
    }
    if let Some(k) = o.shot_set.given()
        && !o.parts_shot
    {
        return Err(format!("{k} は --parts-ui shot と一緒に使います"));
    }
    if o.parts_shot {
        if o.parts_reverse || o.parts_quiz || o.parts_texts.is_some() || o.hype || o.parts_av.is_some() || o.parts_burst.is_some() || o.title.is_some() {
            return Err("--parts-ui shot は --parts-reverse・--parts-quiz・--parts-texts・--parts-hype・--parts-avalanche・--parts-burst・--title と一緒に使えません（撃ち込む UI は箱を使わない）".into());
        }
        if o.se.is_some() || o.jingle.is_some() || o.cues.is_some() || o.cue_set.given().is_some() {
            return Err("--parts-ui shot は効果音・ジングル・合図の表と一緒に使えません（曲 --parts-music は使えます）".into());
        }
    }
    if o.parts_ui.is_some() && o.parts.is_none() {
        return Err("--parts-ui は --parts と一緒に使います".into());
    }
    // 演出の台本（GDR-ANIM-040）: 列の見える UI（箱・ストリーム）だけ。読めるかはここで確かめる
    if !o.parts_script.is_empty() {
        if o.parts.is_none() {
            return Err("--parts-script は --parts と一緒に使います".into());
        }
        if o.parts_shot {
            return Err("--parts-script は撃ち込む UI（--parts-ui shot）では使えません（列を見せない）".into());
        }
        for sp in &o.parts_script {
            scenario::load(sp)?;
        }
    }
    if o.parts_stream {
        if o.kinds.only() != Some(Kind::Digit) && ["look", "color", "mark", "mark-color"].iter().any(|k| o.stream_set.is_given(k)) {
            return Err("--parts-stream-look・-color・-mark・-mark-color は数字の図形（--shape digit）のときだけ使えます（ほかの図形は部品の色のまま流れる）".into());
        }
        if o.parts_reverse || o.parts_quiz || o.parts_texts.is_some() || o.hype || o.parts_av.is_some() || o.parts_burst.is_some() || o.title.is_some() {
            return Err("--parts-ui stream は --parts-reverse・--parts-quiz・--parts-texts・--parts-hype・--parts-avalanche・--parts-burst・--title と一緒に使えません（ストリーム UI は箱を使わない）".into());
        }
        if o.se.is_some() || o.jingle.is_some() || o.cues.is_some() || o.cue_set.given().is_some() {
            return Err("--parts-ui stream は効果音・ジングル・合図の表と一緒に使えません（曲 --parts-music は使えます）".into());
        }
        hype::mark_ranges(o.stream_set.str("mark"))?;
    }
    if o.hype_set.str("meter-digits") == "on" && o.kinds.only() != Some(Kind::Digit) {
        return Err("--parts-hype-meter-digits on は --shape digit と一緒に使います".into());
    }
    // エフェクト（GDR-ANIM-017）
    if !o.effect_under.is_empty() && o.effect.is_none() {
        return Err("--effect-under は --effect と一緒に使います（--effect-type wildfire・wildfire-away）".into());
    }
    if let Some(k) = o.hole_set.given()
        && o.effect.is_none()
    {
        return Err(format!("{k} は --effect と一緒に使います（--effect-type blackhole-away・blackhole-build・blackhole-move）"));
    }
    if let Some(k) = o.fire_set.given()
        && o.effect.is_none()
    {
        return Err(format!("{k} は --effect と一緒に使います（--effect-type wildfire・wildfire-away）"));
    }
    if (o.effect_type.is_some() || o.effect_region.is_some() || o.effect_color.is_some() || o.effect_wind.is_some() || o.effect_amount.is_some() || o.effect_len.is_some() || o.effect_dim.is_some() || o.effect_at.is_some() || o.effect_alpha || o.effect_slide.is_some() || o.effect_count.is_some() || !o.effect_sway.is_empty()) && o.effect.is_none() {
        return Err("--effect-type・--effect-region・--effect-color・--effect-wind・--effect-amount・--effect-len・--effect-dim・--effect-at・--effect-alpha・--effect-slide・--effect-count・--effect-sway は --effect と一緒に使います".into());
    }
    if let Some(c) = &o.effect {
        let ext = if o.effect_alpha { ".mov" } else { ".mp4" };
        if !c.to_ascii_lowercase().ends_with(ext) {
            return Err(if o.effect_alpha { format!("--effect-alpha のときの --effect は .mov のファイルです: {c}") } else { format!("--effect は .mp4 のファイルです（透明で書くなら --effect-alpha と .mov）: {c}") });
        }
        if o.layers.is_some() || o.morph.is_some() {
            return Err("--effect は --layers・--morph と一緒に使えません".into());
        }
        let name = o.effect_type.as_deref().unwrap_or("sakura");
        let Some(inf) = effect::info(name) else {
            return Err(format!("--effect-type は {} です: {name}", effect::names()));
        };
        // 種類が使わない範囲・色は誤り（GDR-ANIM-018）
        if o.effect_region.is_some() && !inf.region {
            return Err(format!("{name} は --effect-region を使いません"));
        }
        if o.effect_color.is_some() && !inf.color {
            return Err(format!("{name} は --effect-color を使いません"));
        }
        if o.effect_alpha && (inf.family == effect::Family::Warp || inf.family == effect::Family::Sweep && !name.starts_with("sand") && !name.starts_with("wildfire")) {
            return Err(format!("{name} は写真ごと動かすので --effect-alpha は使えません（使えるのは散る・降る・光る族と砂・野火）"));
        }
        // 野火（GDR-ANIM-031）
        if !o.effect_under.is_empty() && !name.starts_with("wildfire") {
            return Err(format!("{name} は --effect-under を使いません（下に現れる絵。wildfire・wildfire-away）"));
        }
        if let Some(k) = o.fire_set.given()
            && !name.starts_with("wildfire")
        {
            return Err(format!("{k} は --effect-type wildfire・wildfire-away と一緒に使います"));
        }
        if name.starts_with("wildfire") {
            let sp = o.fire_set.num("spots");
            if sp.fract() != 0.0 {
                return Err(format!("--effect-fire-spots は 0〜10 の整数です: {sp}"));
            }
            if name == "wildfire" && o.fire_set.is_given("ground") {
                return Err("--effect-fire-ground は wildfire-away の焼け野原の色です（wildfire では描いた絵が現れる）".into());
            }
            // 差し込む音（GDR-IO-024）: 書き方は描く前に・透明とは使えない
            effect::fire_sound::parse_se(o.fire_set.str("se"))?;
            if !o.fire_set.str("se").trim().is_empty() && o.effect_alpha {
                return Err("--effect-fire-se は --effect-alpha と一緒に使えません（透明の .mov には音を入れない）".into());
            }
            if !o.effect_under.is_empty() && o.effect_alpha {
                return Err("--effect-under は --effect-alpha と一緒に使えません（透明では下のものを入れない。編集ソフトで下に置く）".into());
            }
            if o.effect_under.len() > 8 {
                return Err(format!("--effect-under は 8 枚までです（今は {} 枚）", o.effect_under.len()));
            }
            let fp = effect::FireParams::from(&o.fire_set);
            if !o.effect_under.is_empty() && !fp.burn_last && o.fire_set.is_given("ground") {
                return Err("--effect-under と --effect-fire-ground は、--effect-fire-last burn のときだけ一緒に使えます（最後の絵が燃えて焼け野原が現れる）".into());
            }
            // 長さと燃え広がる時間（GDR-ANIM-031 の追記・GDR-ANIM-032 の段）
            fp.plan(fire_stages(&o, &fp), o.effect_len)?;
        }
        // 黒い穴（GDR-ANIM-041）
        if let Some(k) = o.hole_set.given()
            && !name.starts_with("blackhole")
        {
            return Err(format!("{k} は --effect-type blackhole-away・blackhole-build・blackhole-move と一緒に使います"));
        }
        if name != "blackhole-move"
            && let Some(k) = ["move", "move-spin", "flow", "lag", "path", "snake-amp", "snake-waves", "streak", "streak-width", "streak-life", "streak-color"].iter().find(|k| o.hole_set.is_given(k))
        {
            return Err(format!("--effect-hole-{k} は --effect-type blackhole-move と一緒に使います"));
        }
        if name.starts_with("blackhole") {
            if let Some(k) = effect::HoleParams::trail_without(&o.hole_set) {
                return Err(format!("{k} は --effect-hole-trail spiral・golden と一緒に使います"));
            }
            let len = effect::Opts { len: o.effect_len.unwrap_or(effect::hole::default_len(name)), ..effect::Opts::default() }.frames().1;
            let hp = effect::HoleParams::from(&o.hole_set);
            if name == "blackhole-move" { hp.check_move(len)? } else { hp.check(len)? }
        }
        // 組み上がる 2 枚目（GDR-ANIM-045）
        let to = o.hole_set.str("to").trim().to_string();
        if !to.is_empty() && name != "blackhole-move" {
            return Err("--effect-hole-to は --effect-type blackhole-move と一緒に使います".into());
        }
        if to.is_empty()
            && let Some(k) = ["to-shape", "to-n", "suck"].iter().find(|k| o.hole_set.is_given(k))
        {
            return Err(format!("--effect-hole-{k} は --effect-hole-to（組み上がる 2 枚目）と一緒に使います"));
        }
        if !to.is_empty() {
            for (on, k) in [(o.movie.is_some(), "--movie"), (o.quiz.is_some(), "--quiz"), (o.parts.is_some(), "--parts"), (o.every.is_some(), "-e")] {
                if on {
                    return Err(format!("--effect-hole-to は {k} と一緒に使えません（2 枚目を描くとその出力を上書きする）"));
                }
            }
            if o.kinds.only() == Some(Kind::Digit) {
                return Err("--effect-hole-to は --shape digit と一緒に使えません".into());
            }
            let ts = o.hole_set.str("to-shape").trim();
            if !ts.is_empty() {
                let k = Kinds::parse(ts).map_err(|e| format!("--effect-hole-to-shape: {e}"))?;
                if k.only() == Some(Kind::Digit) {
                    return Err("--effect-hole-to-shape に digit は使えません".into());
                }
            }
            let n = o.hole_set.num("to-n");
            if !n.is_nan() && n.fract() != 0.0 {
                return Err(format!("--effect-hole-to-n は整数です: {n}"));
            }
            let len = effect::Opts { len: o.effect_len.unwrap_or(effect::hole::default_len(name)), ..effect::Opts::default() }.frames().1;
            effect::HoleParams::from(&o.hole_set).check_suck(len)?;
        }
        if name == "blackhole-move" && o.hole_set.str("flow") == "sequential" && o.hole_set.is_given("lag") {
            return Err("--effect-hole-lag は --effect-hole-flow overlap（既定）のときに使います".into());
        }
        if name == "blackhole-move" && o.effect_ats.len() > 2 {
            return Err("blackhole-move の --effect-at は 2 回まで（吸い込む穴・組み上げる穴）です".into());
        }
        if o.effect_ats.len() > 1 && !name.starts_with("wildfire") && name != "blackhole-move" {
            return Err(format!("--effect-at を何回も書けるのは野火（段ごとの火の付く所）だけです: {name}"));
        }
        if o.effect_at.is_some() && !effect::uses_at(name) {
            return Err(format!("{name} は --effect-at を使いません（竜巻の足元・砂の崩れの始まり・野火の火の付く所・黒い穴の中心。tornado・tornado-away・tornado-build・sand・sand-away・wildfire・wildfire-away・blackhole-away・blackhole-build・blackhole-move）"));
        }
        if !o.effect_sway.is_empty() && name != "sway" {
            return Err(format!("{name} は --effect-sway を使いません（そよぐ色の組。sway）"));
        }
        if !o.effect_sway.is_empty() && o.effect_color.is_some() {
            return Err("--effect-sway と --effect-color は一緒に使えません（--effect-color は既定の値の 1 組の手軽な書き方）".into());
        }
        if name == "sway" && o.effect_sway.is_empty() && o.effect_color.is_none() {
            return Err("sway は --effect-sway 組（色,色[:tol=][:amp=][:speed=][:near=]）か --effect-color 色 で、そよがせる色を指定します".into());
        }
        if o.effect_count.is_some() && !matches!(name, "sakura" | "petals" | "leaves") {
            return Err(format!("{name} は --effect-count を使いません（枚数で指定できるのは sakura・petals・leaves。ほかは --effect-amount）"));
        }
        if o.effect_count.is_some() && o.effect_amount.is_some() {
            return Err("--effect-count と --effect-amount は一緒に使えません（枚数か倍率のどちらか）".into());
        }
        if o.effect_slide.is_some() && !name.starts_with("sand") && !matches!(name, "sakura" | "petals" | "leaves") {
            return Err(format!("{name} は --effect-slide を使いません（絵が流れる。sand・sand-away・sakura・petals・leaves）"));
        }
        if o.effect_dim.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
            return Err("--effect-dim は 0〜1 です".into());
        }
        if o.effect_amount.is_some_and(|v| !(0.1..=5.0).contains(&v)) {
            return Err("--effect-amount は 0.1〜5 です".into());
        }
        if o.effect_len.is_some_and(|v| !(10.0..=60.0).contains(&v)) {
            return Err("--effect-len は 10〜60（秒）です".into());
        }
        if o.effect_wind.is_some_and(|v| !v.is_finite()) {
            return Err("--effect-wind は角度（度）です".into());
        }
    }
    if o.quiz_color_len.is_some() && !o.quiz_lines {
        return Err("--quiz-color-len は --quiz-from lines と一緒に使います".into());
    }
    if o.quiz_lines && o.quiz.is_none() {
        return Err("--quiz-from は --quiz と一緒に使います".into());
    }
    if let Some(c) = &o.parts {
        if !c.to_ascii_lowercase().ends_with(".mp4") {
            return Err(format!("--parts は .mp4 のファイルです: {c}"));
        }
        if o.layers.is_some() || o.morph.is_some() {
            return Err("--parts は --layers・--morph と一緒に使えません".into());
        }
        let lv = &LEVELS[o.quality];
        let n = (o.shapes * lv.num / lv.den).max(1);
        // 数字の格子は -n を使わず、割り付けの後にマスの数で確かめる（GDR-ANIM-039）
        let grid = o.kinds.only() == Some(Kind::Digit) && o.digit_set.num("grid") > 0.0;
        if !grid && n > parts::MAX_SHAPES {
            return Err(format!("--parts は図形 {} 枚までです（今は {n} 枚。--style mosaic -n 2000 などで描いてください。3000 枚を超えると超極小の部品の箱が加わります）", parts::MAX_SHAPES));
        }
    }
    if (o.parts_texts.is_some() || o.parts_pause != parts::PAUSE || o.parts_av.is_some() || o.parts_reverse || o.parts_quiz || o.parts_burst.is_some()) && o.parts.is_none() {
        return Err("--parts-texts・--parts-pause・--parts-avalanche・--no-parts-avalanche・--parts-reverse・--parts-quiz・--parts-burst・--no-parts-burst は --parts と一緒に使います".into());
    }
    if o.hype && o.parts.is_none() {
        return Err("--parts-hype は --parts と一緒に使います".into());
    }
    if let Some(k) = o.hype_set.given()
        && !o.hype
    {
        return Err(format!("{k} は --parts-hype と一緒に使います"));
    }
    // 合図の表（GDR-ANIM-029）
    if let Some(k) = o.cue_set.given().or(o.cues.as_ref().map(|_| "--parts-cues".into())).or(o.no_cues.then(|| "--no-parts-cues".into()))
        && o.parts.is_none()
    {
        return Err(format!("{k} は --parts と一緒に使います"));
    }
    if o.cues.is_some() && o.no_cues {
        return Err("--parts-cues と --no-parts-cues は一緒に使えません".into());
    }
    if o.parts_reverse && (o.cues.is_some() || o.cue_set.given().is_some()) {
        return Err("逆向きの型（--parts-reverse）は合図の表を書きません（--parts-cues・--parts-cues-* は使えません）".into());
    }
    // 差し込む曲（GDR-IO-017）
    if o.music.is_some() && o.parts.is_none() {
        return Err("--parts-music は --parts と一緒に使います".into());
    }
    if let Some(k) = o.music_set.given().or(o.music_loop.then(|| "--parts-music-loop".to_string()))
        && o.music.is_none()
    {
        return Err(format!("{k} は --parts-music と一緒に使います"));
    }
    if !o.music_loop {
        for k in ["loop-end", "loop-xfade", "loop-xfade-curve"] {
            if o.music_set.is_given(k) {
                return Err(format!("--parts-music-{k} は --parts-music-loop と一緒に使います"));
            }
        }
    }
    // 効果音（GDR-IO-018）
    if o.se.is_some() && o.parts.is_none() {
        return Err("--parts-se は --parts と一緒に使います".into());
    }
    if let Some(k) = o.se_set.given()
        && o.se.is_none()
    {
        return Err(format!("{k} は --parts-se と一緒に使います"));
    }
    if o.se.is_some() && o.parts_reverse {
        return Err("--parts-se は逆向きの型（--parts-reverse）では使えません（合図の表がありません）".into());
    }
    if o.music.is_none() {
        for k in ["duck", "duck-attack", "duck-release"] {
            if o.se_set.is_given(k) {
                return Err(format!("--parts-se-{k} は --parts-music と一緒に使います（曲がなければ下げる物がありません）"));
            }
        }
    }
    audio::SeCfg::from(&o.se_set)?;
    // はまる音を図形から作る（GDR-IO-020）
    let uses_synth = o.se.as_ref().is_some_and(|se| audio::is_synth(&se[0]) || audio::is_synth(&se[1]));
    if let Some(k) = o.synth_set.given()
        && !uses_synth
    {
        return Err(format!("{k} は --parts-se の land か big に synth を書いたときに使います"));
    }
    synth::SynthCfg::from(&o.synth_set)?;
    // 答えのジャジャーン（GDR-IO-021）
    let uses_fanfare = o.se.as_ref().is_some_and(|se| audio::is_synth(&se[4]) || audio::is_synth(&se[5]));
    if let Some(k) = o.fanfare_set.given()
        && !uses_fanfare
    {
        return Err(format!("{k} は --parts-se の reveal か finale に synth を書いたときに使います"));
    }
    synth::FanfareCfg::from(&o.fanfare_set)?;
    // 完成形に重ねる文字（GDR-ANIM-030）
    let has_ft = o.finale_cta || !o.finale_texts.is_empty();
    if has_ft && o.parts.is_none() {
        return Err("--parts-finale-text・--parts-finale-cta は --parts と一緒に使います".into());
    }
    if has_ft && o.parts_reverse {
        return Err("--parts-finale-text・--parts-finale-cta は逆向きの型（--parts-reverse）では使えません（完成形の写真で終わりません）".into());
    }
    if let Some(k) = o.finale_set.given()
        && !has_ft
    {
        return Err(format!("{k} は --parts-finale-text か --parts-finale-cta と一緒に使います"));
    }
    if has_ft {
        finale::FinaleText::from(&finale_rows(&o), &o.finale_set)?;
    }
    // 箱の音（GDR-IO-021）
    if let Some(k) = o.whoosh_set.given()
        && !o.se.as_ref().is_some_and(|se| audio::is_synth(&se[2]))
    {
        return Err(format!("{k} は --parts-se の box に synth を書いたときに使います"));
    }
    // ドラムロール（GDR-IO-021）
    if let Some(k) = o.drumroll_set.given()
        && !o.se.as_ref().is_some_and(|se| audio::is_synth(&se[3]))
    {
        return Err(format!("{k} は --parts-se の charge に synth を書いたときに使います"));
    }
    // ジングル（GDR-IO-019）
    if o.jingle.is_some() && o.parts.is_none() {
        return Err("--parts-jingle は --parts と一緒に使います".into());
    }
    if let Some(k) = o.jingle_set.given().or(o.jingle_extend.then(|| "--parts-jingle-extend".into()))
        && o.jingle.is_none()
    {
        return Err(format!("{k} は --parts-jingle と一緒に使います"));
    }
    if o.jingle_set.is_given("extend-max") && !o.jingle_extend {
        return Err("--parts-jingle-extend-max は --parts-jingle-extend と一緒に使います".into());
    }
    if let Some(j) = &o.jingle
        && o.parts_reverse
    {
        if let Some(i) = (1..4).find(|&i| !j[i].is_empty()) {
            return Err(format!("逆向きの型（--parts-reverse）では、ジングルの {} は使えません（その場面がありません。open・end は使えます）", audio::PLACES[i]));
        }
        if o.jingle_extend {
            return Err("逆向きの型（--parts-reverse）では --parts-jingle-extend は使えません".into());
        }
    }
    if o.music.is_none() {
        for k in ["duck", "duck-attack", "duck-release", "stop-music"] {
            if o.jingle_set.is_given(k) {
                return Err(format!("--parts-jingle-{k} は --parts-music と一緒に使います（曲がなければ下げる物がありません）"));
            }
        }
    }
    audio::JingleCfg::from(&o.jingle_set)?;
    if let Some(k) = o.audio_set.given()
        && o.music.is_none()
        && o.se.is_none()
        && o.jingle.is_none()
    {
        return Err(format!("{k} は --parts-music・--parts-se・--parts-jingle のどれかと一緒に使います"));
    }
    if o.audio_set.str("limiter") != "lookahead" {
        for k in ["lookahead", "release"] {
            if o.audio_set.is_given(k) {
                return Err(format!("--parts-audio-{k} は --parts-audio-limiter lookahead のときだけ使えます"));
            }
        }
    }
    let le = o.music_set.num("loop-end");
    if !le.is_nan() && le <= o.music_set.num("start") {
        return Err("--parts-music-loop-end は --parts-music-start より後にします".into());
    }
    if o.hype && o.parts_reverse {
        return Err("--parts-hype は --parts-reverse とは一緒に使えません（逆向きの型は完成へ向かう流れがなく、メーター・溜めが成り立たない）".into());
    }
    if o.parts_reverse && o.parts_texts.is_some() {
        return Err("--parts-reverse は文言なしです（--parts-texts とは一緒に使えません）".into());
    }
    if o.parts_reverse && o.parts_quiz {
        return Err("--parts-reverse は写真から始まり、全画面の完成形がないので --parts-quiz とは一緒に使えません".into());
    }
    // クイズの演出: --parts-quiz か、文言 quiz（GDR-ANIM-016）
    o.parts_quiz |= o.parts_texts.as_deref() == Some("quiz");
    // 雪崩にするか: 指定があればそれ、なければクイズの演出と逆向きのとき（GDR-ANIM-009・016）
    o.parts_avalanche = o.parts_av.unwrap_or(o.parts_quiz || o.parts_reverse);
    if let Some(t) = &o.parts_texts
        && t != "quiz"
        && t.split(',').count() != parts::SEATS
    {
        return Err(format!("--parts-texts は {} 個の文言をカンマで並べます（箱 1〜5・しめの間・完成形。空なら出さない）か quiz です（今は {} 個）", parts::SEATS, t.split(',').count()));
    }
    if o.title.is_some() && o.quiz.is_none() && o.parts.is_none() {
        return Err("--title は --quiz か --parts と一緒に使います".into());
    }
    if let Some(t) = &o.title
        && (t.split('|').all(|x| x.trim().is_empty()) || t.matches('|').count() > 1)
    {
        return Err("--title は空にできません。2 行にするときは「上の行|下の行」（| は 1 つ）です".into());
    }
    if o.title.is_some() && o.parts_reverse && o.quiz.is_none() {
        return Err("--parts-reverse は文言なしです（--title とは一緒に使えません）".into());
    }
    if o.quiz_words.is_some() && o.quiz.is_none() {
        return Err("--quiz-texts は --quiz と一緒に使います".into());
    }
    if o.answer.is_some() && o.quiz.is_none() && !o.parts_quiz {
        return Err("--answer は --quiz か --parts-quiz（--parts-texts quiz）と一緒に使います".into());
    }
    if let Some(q) = &o.quiz {
        if !q.to_ascii_lowercase().ends_with(".mp4") {
            return Err(format!("--quiz は .mp4 のファイルです: {q}"));
        }
        if o.layers.is_some() {
            return Err("--quiz は 1 枚で描くときだけ使えます（--layers と一緒には使えません）".into());
        }
    }
    if let Some(m) = &o.movie {
        if !m.to_ascii_lowercase().ends_with(".mp4") {
            return Err(format!("--movie は .mp4 のファイルです: {m}"));
        }
        if o.layers.is_some() {
            return Err("--movie は 1 枚で描くときだけ使えます（--layers と一緒には使えません）".into());
        }
    }
    o.output = pos.pop().unwrap();
    o.input = pos.pop().unwrap();
    // 動画の層（GDR-ANIM-036）: 入力の動画は野火だけ・--effect-video-* は動画の層が要る
    let wild = o.effect.is_some() && o.effect_type.as_deref().is_some_and(|t| t.starts_with("wildfire"));
    if effect::video::is_video(&o.input) && !wild && o.video_out.is_none() {
        return Err(format!("動画の入力は --video か野火のエフェクトで使います（--video 出力.mp4 ／ --effect 出力.mp4 --effect-type wildfire・wildfire-away）: {}", o.input));
    }
    // 動画を図形で描く（GDR-ANIM-037）
    if let Some(k) = o.grain_set.given()
        && o.video_out.is_none()
    {
        return Err(format!("{k} は --video と一緒に使います"));
    }
    if o.video_out.is_some() {
        if !effect::video::is_video(&o.input) {
            return Err(format!("--video の入力は動画です（.mp4・.mov・.m4v）: {}", o.input));
        }
        if let Some(k) = o.video_set.given() {
            return Err(format!("{k} は野火の動画の層と一緒に使います（--video とは一緒に使えません）"));
        }
        let others = [("--movie", o.movie.is_some()), ("--quiz", o.quiz.is_some()), ("--parts", o.parts.is_some()), ("--camera", o.camera.is_some()), ("--anim", o.anim.is_some()), ("--morph", o.morph.is_some()), ("--effect", o.effect.is_some())];
        if let Some((k, _)) = others.iter().find(|x| x.1) {
            return Err(format!("--video と {k} は一緒に使えません"));
        }
        grain::parse_points(o.grain_set.str("grain"))?;
        // 一緒に使える設定は絞る（GDR-ANIM-037・038。絵から選ぶパレット・格子・縁の線・--no-paper・並びの縛り・層・範囲などは使えない）
        let st = o.style;
        let no = [
            ("--colors（絵から選ぶパレット）・パレットを絵から選ぶ作風（--palette で色を決めれば使えます）", o.colors.is_some()),
            ("格子・縁の線のある作風", st.is_some_and(|st| st.grid.is_some() || st.stroke.is_some())),
            ("--no-paper（動画は透明を持てない）", o.no_paper),
            ("--digit-order", o.digit_set.str("order") != "free" && o.kinds.only() == Some(Kind::Digit)),
            ("文の順（--digit-order-text・--digit-order-file）", o.digit_set.is_given("order-text") || o.digit_set.is_given("order-file")),
            ("--layers", o.layers.is_some()),
            ("--region・--holes", o.region.is_some() || o.holes.is_some()),
            ("-e（途中の SVG）", o.every.is_some()),
            ("--preview", o.preview.is_some()),
            ("--aspect", o.aspect.is_some()),
        ];
        if let Some((k, _)) = no.iter().find(|x| x.1) {
            return Err(format!("{k} は --video と一緒には使えません（GDR-ANIM-037・038）"));
        }
        // 図形の数: -n も作風の数もなければ動画の既定（作風が数を持たない = 1 枚の絵の既定のまま。GDR-ANIM-038）
        if !o.set.shapes && o.style.is_none_or(|st| st.n == PLAIN.n) {
            o.shapes = grain::DEFAULT_SHAPES;
        }
    }
    let videos = effect::video::is_video(&o.input) as usize + o.effect_under.iter().filter(|u| effect::video::is_video(u)).count();
    if let Some(k) = o.video_set.given()
        && videos == 0
    {
        return Err(format!("{k} は動画の層（動画の入力か --effect-under の動画）と一緒に使います"));
    }
    {
        let a = o.video_set.str("audio");
        if !(a == "none" || a == "follow" || a.parse::<usize>().is_ok_and(|k| k <= 8)) {
            return Err(format!("--effect-video-audio は none・follow・層の番号 0〜8 です: {a}"));
        }
        if a != "none" && o.effect_alpha {
            return Err("--effect-video-audio は --effect-alpha と一緒に使えません（透明の .mov には音を入れない）".into());
        }
        if let Ok(k) = a.parse::<usize>()
            && k > o.effect_under.len()
        {
            return Err(format!("--effect-video-audio の層 {k} がありません（層 0 が入力・層 1〜{} が --effect-under）", o.effect_under.len()));
        }
    }
    // 途中の SVG の枚数（-n を -q の倍率で増やした後の数 ÷ -e。GDR-CLI-009）
    if let Some(e) = o.every {
        let lv = &LEVELS[o.quality];
        let steps = (o.shapes * lv.num / lv.den).max(1) / e.max(1);
        if e == 0 || steps > LIMIT_STEPS {
            return Err(format!("-e は途中の SVG が {LIMIT_STEPS} 枚までになる数です（今は {steps} 枚）"));
        }
    }
    // 書き出しの拡張子と、名前の字面の重なり（ファイルシステムに触る確かめは run の頭。GDR-CLI-007）
    if !iocheck::ext_is(&o.output, &[".svg"]) {
        return Err(format!("出力は .svg のファイルです: {}", o.output));
    }
    if let Some(v) = &o.video_out
        && !iocheck::ext_is(v, &[".mp4"])
    {
        return Err(format!("--video は .mp4 のファイルです: {v}"));
    }
    if let Some(v) = &o.preview
        && !iocheck::ext_is(v, &[".html", ".htm"])
    {
        return Err(format!("--preview は .html のファイルです: {v}"));
    }
    iocheck::names(&inputs(&o, &[]), &outputs(&o, &[]))?;
    Ok(o)
}

/// 読むファイルの一覧（GDR-CLI-007）。組み込みの名前（台本の pi-feynman・音の synth など）は入れない。layers は読んだ層の設定
fn inputs(o: &Opt, layers: &[Layer]) -> Vec<iocheck::File> {
    use iocheck::File;
    let mut v = vec![File::new("入力", &o.input)];
    let one = |v: &mut Vec<File>, k: &str, p: &Option<String>| {
        if let Some(p) = p {
            v.push(File::new(k, p));
        }
    };
    one(&mut v, "--to", &o.to);
    let hole_to = o.hole_set.str("to").trim();
    if !hole_to.is_empty() {
        v.push(File::new("--effect-hole-to", hole_to));
    }
    one(&mut v, "--region", &o.region);
    one(&mut v, "--holes", &o.holes);
    one(&mut v, "--effect-region", &o.effect_region);
    one(&mut v, "--layers", &o.layers);
    one(&mut v, "--parts-music", &o.music);
    for u in &o.effect_under {
        v.push(File::new("--effect-under", u));
    }
    for l in layers {
        one(&mut v, &format!("--layers の層 {} の region", l.name), &l.region);
        one(&mut v, &format!("--layers の層 {} の holes", l.name), &l.holes);
    }
    let sound = |f: &str| f != audio::SYNTH && f != audio::NONE;
    for f in o.se.iter().flatten().flatten().filter(|f| sound(&f.path)) {
        v.push(File::new("--parts-se", &f.path));
    }
    for f in o.jingle.iter().flatten().flatten().filter(|f| sound(&f.path)) {
        v.push(File::new("--parts-jingle", &f.path));
    }
    for f in effect::fire_sound::parse_se(o.fire_set.str("se")).unwrap_or_default() {
        v.push(File::new("--effect-fire-se", f.path));
    }
    for k in ["order-file", "message-file"] {
        if o.digit_set.is_given(k) {
            v.push(File::new(format!("--digit-{k}"), o.digit_set.str(k)));
        }
    }
    for s in o.parts_script.iter().filter(|s| !scenario::is_builtin(s)) {
        v.push(File::new("--parts-script", s));
    }
    for a in &o.args_files {
        v.push(File::new("--args", a));
    }
    if let ground::Src::Image(p) | ground::Src::Video(p) = ground::parse(&o.ground) {
        v.push(File::new("--ground", p));
    }
    v
}

/// 書き出すファイルの一覧（GDR-CLI-007）。kasane が名前を作って書くもの（部品箱の区切りの表・合図の表・層ごとの SVG）も入れる。
/// -e の途中の SVG（出力_N.svg）は出力と同じフォルダ・同じ拡張子なので入れない（出力の確かめで足りる）
fn outputs(o: &Opt, layers: &[Layer]) -> Vec<iocheck::File> {
    use iocheck::File;
    let mut v = vec![File::new("出力", &o.output)];
    for (k, p) in [("--movie", &o.movie), ("--quiz", &o.quiz), ("--camera", &o.camera), ("--anim", &o.anim), ("--morph", &o.morph), ("--parts", &o.parts), ("--effect", &o.effect), ("--video", &o.video_out), ("--preview", &o.preview)] {
        if let Some(p) = p {
            v.push(File::new(k, p));
        }
    }
    if o.digit_set.is_given("text") {
        v.push(File::new("--digit-text", o.digit_set.str("text")));
    }
    if let Some(mp4) = &o.parts {
        v.push(File::new("--parts の区切りの表", iocheck::sidecar(mp4, ".txt")));
        // 合図の表は箱 UI だけ（逆向きの型・書かないときは無い。GDR-ANIM-029）
        if !o.parts_stream && !o.parts_shot && !o.parts_reverse && !o.no_cues {
            v.push(File::new("--parts の合図の表", o.cues.clone().unwrap_or_else(|| iocheck::sidecar(mp4, ".cues.txt"))));
        }
    }
    if let Some(mp4) = &o.effect
        && o.effect_type.as_deref().is_some_and(|t| t.starts_with("wildfire"))
        && o.fire_set.str("cues") == "on"
    {
        v.push(File::new("--effect-fire-cues の合図の表", iocheck::sidecar(mp4, ".cues.txt")));
    }
    for l in layers {
        v.push(File::new(format!("--layers の層 {}", l.name), layer_name(&o.output, &l.name)));
    }
    v
}

/// クイズの演出で、自分の文言の 7 つ目（完成形の席）が空でなく、出さないことになるか（GDR-ANIM-016）
fn hides_last_text(o: &Opt) -> bool {
    o.parts_quiz && o.parts_texts.as_deref().is_some_and(|t| t != "quiz" && t.rsplit(',').next().is_some_and(|x| !x.trim().is_empty()))
}

/// `--quiz-texts` の値を 3 つの席に分ける（半角のカンマ区切り・前後の空白を削る。GDR-IO-015）
fn quiz_words(v: &str) -> Result<[String; 3], String> {
    let w: Vec<String> = v.split(',').map(|x| x.trim().to_string()).collect();
    <[String; 3]>::try_from(w).map_err(|w| format!("--quiz-texts は 3 つの文言をカンマで並べます（ヒント 1・ヒント 2・正解は…。空なら文字なしで止める。今は {} 個）", w.len()))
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
    let hole = effect::hole::defaults().usage();
    let video = effect::video::defaults().usage();
    let grain = grain::defaults().usage();
    let digit = digit::defaults().usage();
    let stream = parts::stream::defaults().usage();
    let shot = parts::shot::defaults().usage();
    format!(
        "{USAGE}\n\n部品箱の刺激の演出（--parts-hype と一緒に。倍率は 0 でなし・1 で既定。秒はコマに丸める。番号は 1 特大 … 6 超極小）:\n{}\n部品箱の動画に差し込む曲（MP4 に AAC で入れる。GDR-IO-017）:\n      --parts-music ファイル  曲（MP3・M4A・WAV・AIFF など OS が読める音。曲の条件は使う人の責任）\n      --parts-music-loop  使う区間が動画より短いとき繰り返す\n{music}{au}\n部品箱の動画の合図の表（{{名前}}.cues.txt。時刻・種類 land big box charge reveal finale・強さ。GDR-ANIM-029）:\n      --parts-cues ファイル  書き先（既定は動画の名前.cues.txt）\n      --no-parts-cues  書かない\n{cu}\n部品箱の動画の効果音（合図の表の行の時刻に鳴らす。GDR-IO-018）:\n      --parts-se 種類=ファイル[@倍率]+ファイル…,…  種類は land big box charge reveal finale。+ で並べると選び方で替わる。big を書かなければ land の音。
                    ファイルの代わりに synth で kasane が作る音・none で音無し。=のない synth は 5 種類（finale 以外）をまとめて synth に（書いた種類が勝つ）\n{se}\nはまる音を図形から作る（--parts-se の land・big に synth と書く。叩いた膜の固有振動の比を形から・基音を大きさから・音色と響きを色から・左右を位置から。GDR-IO-020）:\n{sy}\n答えのジャジャーン（--parts-se の reveal・finale に synth と書く。金管の和音・シンバル・キック・締めのティンパニ。GDR-IO-021）:\n{ff}\nドラムロール（--parts-se の charge に synth と書く。答えの瞬間に鳴り終わる。GDR-IO-021）:\n{dr}\n箱の音（--parts-se の box に synth と書く。風が通る音。GDR-IO-021）:\n{wh}\n部品箱の動画の完成形（写真）に重ねる文字（何段でも。段は順に出る。段ごとの値はカンマで。GDR-ANIM-030）:\n      --parts-finale-text 文字  1 段（何回でも書ける。| でも段を分ける）\n      --parts-finale-cta  既定の文言 2 段（「詳細は説明欄に ↓」・「チャンネル登録・高評価もよろしくね」）\n{fi}部品箱の動画のジングル（場面で 1 回鳴らす短い曲。鳴っている間は曲を止める。GDR-IO-019）:\n      --parts-jingle 場所=ファイル[@倍率]+ファイル…,…  場所は open charge reveal finale end（end は鳴り終わりを動画の終わりに合わせる）。+ で並べると動画ごとに替わる（--parts-jingle-index）\n      --parts-jingle-extend  最後のジングルが鳴り終わるまで完成形を延ばす\n{ji}\n野火（--effect-type wildfire・wildfire-away と一緒に。秒の値で長さが足りなければ誤り。GDR-ANIM-031）:\n{fire}\n黒い穴（--effect-type blackhole-away・blackhole-build と一緒に。穴の中心は --effect-at・既定は絵の真ん中。秒の値で長さが足りなければ誤り。GDR-ANIM-041）:\n{hole}\n野火の動画の層（入力・--effect-under に動画 .mp4・.mov・.m4v を書いたとき。層 0 が入力・層 k が k 番目の --effect-under。層ごとの値はカンマで。GDR-ANIM-036）:\n{video}\n動画を図形で描き、図形の粒度を時刻で変える（--video と一緒に。各コマはその時刻の粒度で描き上げた絵。図形はコマをまたいで引き継ぐ。GDR-ANIM-037・GDR-FIT-017）:\n{grain}\n数字の図形（--shape digit と一緒に。GDR-FIT-016）:\n{digit}\n部品箱の動画の部品の出し方（--parts と一緒に）:\n      --parts-ui box|stream|shot  box は箱 UI（既定。箱から部品を運ぶ）・stream はストリーム UI（箱を使わず、右から流れる列の部品が左の端から絵へはまる。数字の図形なら数字の列が数字の図形に変わる）・shot は撃ち込む UI（照準が次の場所へ動き、画面の下から部品を弾のように撃ち込む。命中の印が出る。だんだん連射に）\nストリーム UI の値（--parts-ui stream と一緒に）:\n{stream}\n撃ち込む UI の値（--parts-ui shot と一緒に）:\n{shot}",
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

/// 絵を、縦横比 w:h に真ん中で切り抜き、w×h に縮める（面積平均。--morph の B。GDR-ANIM-002）
fn fit_to(src: &bmp::Image, w: usize, h: usize) -> Vec<f64> {
    let (sw, sh) = (src.w as f64, src.h as f64);
    let (cw, ch) = if sw / sh > w as f64 / h as f64 { (sh * w as f64 / h as f64, sh) } else { (sw, sw * h as f64 / w as f64) };
    let (x0, y0) = ((sw - cw) / 2.0, (sh - ch) / 2.0);
    let span = |i: usize, n: usize, o: f64, c: f64, lim: usize| {
        let a = ((o + i as f64 * c / n as f64) as usize).min(lim - 1);
        (a, ((o + (i + 1) as f64 * c / n as f64) as usize).clamp(a + 1, lim))
    };
    let mut px = vec![0.0; w * h * 3];
    for y in 0..h {
        let (ya, yb) = span(y, h, y0, ch, src.h);
        for x in 0..w {
            let (xa, xb) = span(x, w, x0, cw, src.w);
            let (mut s, mut n) = ([0.0; 3], 0.0);
            for yy in ya..yb {
                for xx in xa..xb {
                    let p = src.px[yy * src.w + xx];
                    for c in 0..3 {
                        s[c] += p[c];
                    }
                    n += 1.0;
                }
            }
            for c in 0..3 {
                px[(y * w + x) * 3 + c] = s[c] / n;
            }
        }
    }
    px
}

/// 絵を評価の大きさに縮める（面積平均）
fn shrink(src: &bmp::Image, size: f64) -> Work {
    let k = size / (src.w.max(src.h) as f64);
    let (w, h) = (((src.w as f64 * k) as usize).max(1), ((src.h as f64 * k) as usize).max(1));
    let span = |i: usize, lim: usize| {
        let a = ((i as f64 / k) as usize).min(lim - 1);
        (a, (((i + 1) as f64 / k) as usize).clamp(a + 1, lim))
    };
    let mut px = vec![0.0; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            // 透明のある絵は、不透明な元の画素だけを平均する（なければ全部。GDR-IO-008）
            let ((ya, yb), (xa, xb)) = (span(y, src.h), span(x, src.w));
            let sum = |only: bool| {
                let (mut s, mut n) = ([0.0; 3], 0.0);
                for yy in ya..yb {
                    for xx in xa..xb {
                        if only && !src.opaque.as_ref().is_some_and(|o| o[yy * src.w + xx]) {
                            continue;
                        }
                        let p = src.px[yy * src.w + xx];
                        for c in 0..3 {
                            s[c] += p[c];
                        }
                        n += 1.0;
                    }
                }
                (s, n)
            };
            let (mut s, mut n) = if src.opaque.is_some() { sum(true) } else { ([0.0; 3], 0.0) };
            // 拡大するとき、範囲に不透明がなくても中心の元の画素が不透明なら、その色（輪郭を黒くしない）
            let c = ((((y as f64 + 0.5) / k) as usize).min(src.h - 1)) * src.w + (((x as f64 + 0.5) / k) as usize).min(src.w - 1);
            if n == 0.0 && src.opaque.as_ref().is_some_and(|o| o[c]) {
                (s, n) = (src.px[c], 1.0);
            }
            if n == 0.0 {
                (s, n) = sum(false);
            }
            for c in 0..3 {
                px[(y * w + x) * 3 + c] = s[c] / n;
            }
        }
    }
    let opaque = src.opaque.as_ref().map(|o| {
        (0..w * h)
            .map(|i| {
                let (cx, cy) = ((((i % w) as f64 + 0.5) / k) as usize, (((i / w) as f64 + 0.5) / k) as usize);
                o[cy.min(src.h - 1) * src.w + cx.min(src.w - 1)]
            })
            .collect()
    });
    Work { ow: src.w, oh: src.h, w, h, k, px, opaque, orig: None, hi: None }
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

/// 音（曲・効果音）を、描き始める前に確かめる（読めるか・使う所が曲の中か・書き手が音の設定で書けるか。GDR-IO-017・018）
fn check_audio(o: &Opt) -> Result<(), String> {
    // 野火に差し込む音（GDR-IO-024）: ファイルがあるか・読めるか
    for f in effect::fire_sound::parse_se(o.fire_set.str("se"))? {
        crate::platform::audio_duration(&f.path).map_err(|e| format!("--effect-fire-se: {e}"))?;
    }
    if o.music.is_none() && o.se.is_none() && o.jingle.is_none() {
        return Ok(());
    }
    // 効果音・ジングルのファイルは並べた全部を確かめる（シリーズの途中で初めて誤りにならないように。GDR-IO-018・019）
    for f in o.se.iter().flatten().flatten().filter(|f| f.path != audio::SYNTH && f.path != audio::NONE) {
        crate::platform::audio_duration(&f.path).map_err(|e| format!("--parts-se: {e}"))?;
    }
    for f in o.jingle.iter().flatten().flatten() {
        crate::platform::audio_duration(&f.path).map_err(|e| format!("--parts-jingle: {e}"))?;
    }
    if let Some(path) = &o.music {
        let dur = crate::platform::audio_duration(path)?;
        let m = audio::music(&o.music_set, o.music_loop);
        if m.start >= dur {
            return Err(format!("--parts-music-start {} は曲の長さ {dur:.2} 秒より前にします", m.start));
        }
        if let Some(le) = m.loop_end
            && le > dur + 1e-6
        {
            return Err(format!("--parts-music-loop-end {le} は曲の長さ {dur:.2} 秒以下にします"));
        }
        if m.looped && m.loop_end.unwrap_or(dur) - m.start < 2.0 * m.xfade {
            return Err(format!("ループする区間（{:.2} 秒）が、継ぎ目のクロスフェードの 2 倍（{:.2} 秒）より短いです", m.loop_end.unwrap_or(dur) - m.start, 2.0 * m.xfade));
        }
    }
    let (fmt, br, _) = audio::common(&o.audio_set);
    // 書き手が音の設定で書けるか、小さな動画に無音を実際に書いて確かめる（canApply だけでは、AAC で書けない
    // ビットレートの組を描いた後まで見逃す）
    let probe = std::env::temp_dir().join(format!("kasane-audio-probe-{}.mp4", std::process::id()));
    let r = (|| {
        let mut m = crate::platform::Mp4::open(&probe.to_string_lossy(), 64, 64, 30, 100_000, false, Some((fmt.rate, fmt.ch, br)))?;
        m.push_audio(&vec![0.0f32; fmt.rate as usize * fmt.ch / 10])?;
        m.end_audio()?;
        m.push(&vec![0u8; 64 * 64 * 3])?;
        m.finish()
    })();
    let _ = std::fs::remove_file(&probe);
    r.map_err(|e| format!("音の設定（AAC・{} Hz・{} ch・{} kbps）で書けません: {e}", fmt.rate, fmt.ch, br / 1000))
}

/// 完成形に重ねる文字の段（既定の文言の後に、書いた順。GDR-ANIM-030）
fn finale_rows(o: &Opt) -> Vec<String> {
    let mut v: Vec<String> = if o.finale_cta { finale::CTA.iter().map(|s| s.to_string()).collect() } else { Vec::new() };
    v.extend(o.finale_texts.iter().cloned());
    v
}

/// 部品箱の動画に入れる音を作る関数（コマの数を受け取る）。曲（GDR-IO-017）と効果音（GDR-IO-018）を足して、最後に 1 度だけ抑える
/// ジングルで鳴らすファイル（場所ごとに、この動画で選ぶ 1 本。GDR-IO-019）
fn jingle_choice(o: &Opt) -> Result<[Option<audio::SeFile>; 5], String> {
    let c = audio::JingleCfg::from(&o.jingle_set)?;
    Ok(std::array::from_fn(|p| o.jingle.as_ref().and_then(|j| (!j[p].is_empty()).then(|| j[p][c.choose(j[p].len(), p)].clone()))))
}

/// ジングルの鳴り始め（秒）。end は除く（合図の時刻。open は 0）
fn jingle_start(p: usize, q: &[parts::Cue]) -> Option<f64> {
    let kind = match p {
        0 => return Some(0.0),
        1 => parts::CueKind::Charge,
        2 => parts::CueKind::Reveal,
        3 => parts::CueKind::Finale,
        _ => return None,
    };
    q.iter().find(|c| c.kind == kind).map(|c| c.t)
}

/// 完成形に足す秒（--parts-jingle-extend。鳴り終わりがいちばん遅いジングルが動画の終わりを越える分。コマに切り上げ・上限まで）
fn jingle_extra(o: &Opt, q: &[parts::Cue], len0: f64) -> Result<f64, String> {
    if o.jingle.is_none() {
        return Ok(0.0);
    }
    let ch = jingle_choice(o)?;
    let mut latest = 0.0f64;
    for p in 0..4 {
        if let (Some(f), Some(t)) = (&ch[p], jingle_start(p, q)) {
            latest = latest.max(t + crate::platform::audio_duration(&f.path)?);
        }
    }
    let over = latest - len0;
    if over <= 1e-9 {
        return Ok(0.0);
    }
    if !o.jingle_extend {
        say!("ジングルが動画の終わりより {over:.1} 秒長いので、終わりで絞って切ります（--parts-jingle-extend で完成形を延ばせます）");
        return Ok(0.0);
    }
    let max = audio::JingleCfg::from(&o.jingle_set)?.extend_max;
    if over > max {
        say!("ジングルが動画の終わりより {over:.1} 秒長いので、完成形を上限の {max} 秒だけ延ばし、残りは絞って切ります（--parts-jingle-extend-max）");
    }
    Ok((over.min(max) * 30.0).ceil() / 30.0)
}

/// 図形 1 つの音の材料（GDR-IO-020）: 形と細長さ・面積の割合（はみ出す分も含む）・色・中心の横の位置
fn synth_tap(s: &Shape, w: usize, h: usize) -> synth::Tap {
    let asp = |e: &fit::Ellipse| e.rx.max(e.ry) / e.rx.min(e.ry).max(1e-9);
    let form = match &s.e {
        Geom::Ellipse(e) => synth::Form::Ellipse(asp(e)),
        Geom::Rect(e) => synth::Form::Rect(asp(e)),
        Geom::Tri(_) => synth::Form::Tri,
        Geom::Digit { e, .. } => synth::Form::Rect(asp(e)),
    };
    synth::Tap { form, area_pct: parts::area(&parts::polygon(&s.e)) / (w * h) as f64 * 100.0, color: s.color, x: s.e.center().0 / w as f64 }
}

fn audio_fn<'a>(o: &'a Opt, q: &'a [parts::Cue], shapes: &'a [Shape], w: usize, h: usize) -> Option<movie::AudioFn<'a>> {
    if o.music.is_none() && o.se.is_none() && o.jingle.is_none() {
        return None;
    }
    let m = audio::music(&o.music_set, o.music_loop);
    let (fmt, br, lim) = audio::common(&o.audio_set);
    Some(Box::new(move |total: usize| {
        let n = total * fmt.rate as usize / 30;
        let len = n as f64 / fmt.rate as f64;
        let mut music = None;
        if let Some(path) = &o.music {
            let dur = crate::platform::audio_duration(path)?;
            let play = len - m.delay;
            if play <= 0.0 {
                eprintln!("--parts-music-delay {} は動画の長さ {len:.1} 秒より後なので、曲は鳴りません", m.delay);
            }
            let (st, ln) = audio::read_range(&m, dur, play.max(0.0));
            let src = if ln > 0.0 { crate::platform::audio_read(path, st, ln, fmt.rate, fmt.ch)? } else { Vec::new() };
            let (buf, short) = audio::music_track(&src, fmt, &m, n);
            if short {
                eprintln!("曲（{dur:.1} 秒）が動画より先に終わります。その後は無音です（繰り返すなら --parts-music-loop）");
            }
            music = Some(buf);
        }
        let mut out = vec![0.0f32; n * fmt.ch];
        // 曲に掛ける大きさ（効果音とジングルの下げを、小さいほうで合わせる）
        let mut duck_all = vec![1.0f32; n];
        if let Some(se) = &o.se {
            let cfg = audio::SeCfg::from(&o.se_set)?;
            let mut files: [Vec<(Vec<f32>, f64)>; 6] = Default::default();
            for (k, list) in se.iter().enumerate() {
                if audio::is_none(list) {
                    continue;
                }
                if audio::is_synth(list) {
                    // reveal・finale はジャジャーン（GDR-IO-021）、land・big は合図ごとに図形から作る（GDR-IO-020）
                    let pcm = if k >= 4 {
                        synth::fanfare(&synth::FanfareCfg::from(&o.fanfare_set)?, fmt.rate, fmt.ch)
                    } else if k == 2 {
                        synth::whoosh(&synth::WhooshCfg::from(&o.whoosh_set), fmt.rate, fmt.ch)
                    } else if k == 3 {
                        // ドラムロール: 長さは既定で合図 charge から reveal まで（答えの瞬間に鳴り終わる）
                        let dc = synth::DrumrollCfg::from(&o.drumroll_set);
                        let at = |kind: parts::CueKind| q.iter().find(|c| c.kind == kind).map(|c| c.t);
                        let len = dc.len.or_else(|| Some(at(parts::CueKind::Reveal)? - at(parts::CueKind::Charge)?)).filter(|l| *l > 0.05).unwrap_or(1.7);
                        synth::drumroll(&dc, len, fmt.rate, fmt.ch)
                    } else {
                        Vec::new()
                    };
                    files[k].push((pcm, list[0].gain));
                    continue;
                }
                for f in list {
                    let d = crate::platform::audio_duration(&f.path)?;
                    files[k].push((crate::platform::audio_read(&f.path, 0.0, d, fmt.rate, fmt.ch)?, f.gain));
                }
            }
            let cq: Vec<audio::CueAt> = q.iter().map(|c| audio::CueAt { at: fmt.frames(c.t), kind: c.kind as usize, strength: c.strength }).collect();
            // はまる音を図形から作る（GDR-IO-020）: synth の種類（big を書かず land が synth なら big も）の合図ごとに
            let syn_kind = |k: usize| audio::is_synth(&se[k]) || (k == 1 && se[1].is_empty() && audio::is_synth(&se[0]));
            // big=none は land の音でも鳴らさない（音無し。GDR-IO-021）
            let cq: Vec<audio::CueAt> = cq.into_iter().filter(|c| !(c.kind == 1 && audio::is_none(&se[1]))).collect();
            let q: Vec<parts::Cue> = q.iter().filter(|c| !(c.kind as usize == 1 && audio::is_none(&se[1]))).cloned().collect();
            let mut voices: Vec<Option<Vec<f32>>> = vec![None; q.len()];
            if syn_kind(0) || syn_kind(1) {
                let sc = synth::SynthCfg::from(&o.synth_set)?;
                let (mut lo, mut hi, mut folded, mut made) = (f64::MAX, 0.0f64, 0, 0);
                for (i, c) in q.iter().enumerate() {
                    if let Some(si) = c.shape
                        && (c.kind as usize) <= 1
                        && syn_kind(c.kind as usize)
                    {
                        let t = synth_tap(&shapes[si], w, h);
                        let (f0, fo) = synth::pitch(&t, &sc);
                        lo = lo.min(f0);
                        hi = hi.max(f0);
                        folded += fo as usize;
                        made += 1;
                        voices[i] = Some(synth::voice(&t, &sc, c.kind as usize, fmt.rate, fmt.ch));
                    }
                }
                say!("はまる音を図形から {made} 個作りました（基音 {lo:.0}〜{hi:.0} Hz・範囲へ折り返した {folded} 個。GDR-IO-020）");
            }
            let (se_buf, duck) = audio::render_se(&cq, &files, &voices, &cfg, fmt, n);
            audio::min_into(&mut duck_all, &duck);
            audio::mix_into(&mut out, &se_buf);
        }
        if o.jingle.is_some() {
            let cfg = audio::JingleCfg::from(&o.jingle_set)?;
            let ch = jingle_choice(o)?;
            let mut js: [Option<(usize, Vec<f32>, f64)>; 5] = Default::default();
            for p in 0..5 {
                let Some(f) = &ch[p] else { continue };
                let d = crate::platform::audio_duration(&f.path)?;
                let pcm = crate::platform::audio_read(&f.path, 0.0, d, fmt.rate, fmt.ch)?;
                // end は鳴り終わりが動画の終わりにそろうよう逆算（長ければ頭から）
                let start = if p == 4 { n.saturating_sub(pcm.len() / fmt.ch) } else { match jingle_start(p, q) { Some(t) => fmt.frames(t), None => continue } };
                js[p] = Some((start, pcm, f.gain));
            }
            let (jb, duck) = audio::render_jingle(&js, &cfg, fmt, n);
            audio::min_into(&mut duck_all, &duck);
            audio::mix_into(&mut out, &jb);
        }
        if let Some(mb) = &mut music {
            audio::apply_gain(mb, &duck_all, fmt.ch);
        }
        if let Some(mb) = &music {
            audio::mix_into(&mut out, mb);
        }
        audio::limit(&mut out, fmt, lim);
        Ok((fmt, br, out))
    }))
}

fn run(o: &Opt) -> Result<(), String> {
    // 層の設定（描く前に読む。層の名前と、層の中の範囲・穴のファイルを確かめに使う）
    let ls: Vec<Layer> = match &o.layers {
        None => vec![Layer {
            name: String::new(),
            n: o.shapes,
            region: o.region.clone(),
            holes: o.holes.clone(),
            fill: o.fill,
            grow: o.grow,
            depth: 0.0,
            kinds: o.kinds,
            colors: o.colors,
            palette: o.palette.clone(),
            mv: Default::default(),
            angle: 6.0,
            line: String::new(),
        }],
        Some(f) => {
            let text = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
            let base = std::path::Path::new(f).parent().unwrap_or(std::path::Path::new("."));
            let ls = layers::parse(&text, base, o.shapes, o.grow).map_err(|e| format!("{f}: {e}"))?;
            if ls.iter().any(|l| l.kinds.as_slice().contains(&Kind::Digit)) {
                return Err(format!("{f}: 数字の図形（shape = digit）は層の設定では使えません"));
            }
            ls
        }
    };
    // 読むファイル・書き出すファイルを描く前に確かめる（GDR-CLI-007）
    let named: Vec<Layer> = ls.iter().filter(|l| o.layers.is_some() && !l.name.is_empty()).cloned().collect();
    let mut ins = inputs(o, &named);
    ins.extend(src_images(o));
    iocheck::files(&ins, &outputs(o, &named))?;
    // 図形の数: 層の設定の n にも上限・精度の段階で 0 枚になって 1 枚に繰り上げるときは知らせる（GDR-CLI-009）
    {
        let lv = &LEVELS[o.quality];
        for ly in &ls {
            let at = if ly.name.is_empty() { String::new() } else { format!("層 {} の ", ly.name) };
            if ly.n > LIMIT_SHAPES {
                return Err(format!("{at}図形の数 {} が上限 {LIMIT_SHAPES} を超えます", ly.n));
            }
            if ly.n * lv.num / lv.den == 0 && o.digit_set.num("grid") == 0.0 {
                say!("{at}図形の数 {} は精度の段階 {} で 0 枚になるので、1 枚で描きます", ly.n, lv.name);
            }
        }
    }
    check_audio(o)?;
    // 動画の入力は、--effect-video-start の最初の値の秒のコマで描く（GDR-ANIM-036）
    // --video は --video-start の秒のコマ（大きさを決める。GDR-ANIM-037）
    let start0 = if o.video_out.is_some() { o.grain_set.num("start") } else { o.video_set.nums("start")[0] };
    let mut src = if effect::video::is_video(&o.input) { video_poster(&o.input, start0)? } else { bmp::load(&o.input)? };
    if src.opaque.is_some() {
        if o.morph.is_some() {
            say!("入力に透明な所がありますが、--morph では透明を見ずに描きます");
            src.opaque = None;
        } else if src.opaque.as_ref().is_some_and(|op| !op.contains(&true)) {
            return Err("入力の絵に不透明な画素がありません（全部が透明です）".into());
        } else {
            say!("入力に透明な所があるので、不透明な所だけを描き、SVG の透明な所は透明のままにします");
        }
    }
    let lv = &LEVELS[o.quality];
    // 竜巻の足元は絵の中（描く前に確かめる。GDR-ANIM-020）
    // 野火の下の絵があるか（描く前に確かめる。GDR-ANIM-032）
    for u in &o.effect_under {
        if !std::path::Path::new(u).is_file() {
            return Err(format!("--effect-under の絵がありません: {u}"));
        }
    }
    // 動画の層: 読めるか・start が長さより前か（描く前に確かめる。GDR-ANIM-036）
    let starts = o.video_set.nums("start");
    let mut has_audio = Vec::new();
    for (k, path) in std::iter::once(&o.input).chain(&o.effect_under).enumerate() {
        if !effect::video::is_video(path) {
            has_audio.push(false);
            continue;
        }
        let info = platform::video_info(path)?;
        let st = starts[k.min(starts.len() - 1)];
        if st + 1.0 / 30.0 > info.dur {
            return Err(format!("--effect-video-start の層 {k} の {st} 秒が、動画の長さ {:.2} 秒より前ではありません: {path}", info.dur));
        }
        has_audio.push(info.audio);
    }
    match o.video_set.str("audio") {
        "none" => {}
        "follow" if !has_audio.contains(&true) => return Err("--effect-video-audio follow: 音のある動画の層がありません".into()),
        "follow" => {}
        a => {
            let k: usize = a.parse().unwrap_or(0);
            if !has_audio.get(k).copied().unwrap_or(false) {
                return Err(format!("--effect-video-audio {k}: 層 {k} は音のある動画ではありません"));
            }
        }
    }
    for &(x, y) in &o.effect_ats {
        if !(0.0..=src.w as f64).contains(&x) || !(0.0..=src.h as f64).contains(&y) {
            return Err(format!("--effect-at は絵の中（0〜{}, 0〜{}）です: {x},{y}", src.w, src.h));
        }
    }
    if o.movie.is_some() || o.quiz.is_some() || o.camera.is_some() || o.anim.is_some() || o.morph.is_some() || o.effect.is_some() {
        movie::check_tool()?;
    }
    let long = (src.w.max(src.h) as f64).min(if o.video_out.is_some() { grain::DEFAULT_SIZE } else { 800.0 });
    let size = o.size.unwrap_or(lv.size.unwrap_or(long));
    let batch = o.batch.unwrap_or(lv.batch);
    let searches = o.searches.unwrap_or(lv.k);
    let mut work = shrink(&src, size);
    if let Some(st) = o.style
        && !st.prep.is_empty()
    {
        // 下ごしらえ（GDR-FIT-013）: 透明な所は先にまわりの不透明な色で埋め、加工の前の絵を残す
        if let Some(op) = &work.opaque {
            let hole: Vec<bool> = op.iter().map(|v| !v).collect();
            mask::fill_holes(&mut work.px, &hole, &vec![true; work.w * work.h], work.w, work.h, Fill::Smooth, [255.0; 3]);
        }
        work.orig = Some(work.px.clone());
        prep::apply(&mut work.px, work.w, work.h, st.prep);
    }
    // 組み上がる 2 枚目（GDR-ANIM-045）: 1 枚目を描く前に読み、評価の大きさに切り抜く（読めなければ描く前に誤り）
    let hole_to = o.hole_set.str("to").trim().to_string();
    let hole_b: Option<Vec<f64>> = if o.effect.is_some() && !hole_to.is_empty() { Some(fit_to(&bmp::load(&hole_to)?, work.w, work.h)) } else { None };
    // 部品箱の全画面の完成形は、入力が評価の大きさより大きければ元の解像度から作る（不透明な絵だけ。GDR-ANIM-013）
    // エフェクトの背景も同じ（GDR-ANIM-017）
    if (o.parts.is_some() && o.parts_quiz || o.effect.is_some()) && src.opaque.is_none() && src.w > work.w {
        // src はこの後使わないので、写さずに移す（レビュー B-1）
        work.hi = Some((src.w, src.h, std::mem::take(&mut src.px).into_flattened()));
    }
    // 数字の図形（GDR-FIT-016）: 字形をフォントから取り、並びの縛りがあれば 1 ラウンドに 1 枚
    let digit = digit_setup(o, lv, &work)?;
    // 並びの縛りがあれば 1 ラウンドに 1 枚。図形で補うときは、文の字の間だけ 1 枚ずつ（GDR-FIT-021）
    let batch = match digit.as_deref() {
        Some(d) if !d.order.is_free() && d.order.fill().is_some() => {
            if batch > 1 {
                say!("文の順の字の間は 1 ラウンドに 1 枚ずつ、補う図形は {batch} 枚ずつ探します");
            }
            batch
        }
        Some(d) if !d.order.is_free() => {
            if batch > 1 {
                let ord = if d.order.is_text() { "text（文の順）".to_string() } else { order_label(o.digit_set.str("order")) };
                say!("--digit-order {ord} なので、1 ラウンドに 1 枚だけ探します（--batch 1）");
            }
            1
        }
        _ => batch,
    };
    let cm = Common { o, size, batch, searches, digit };
    let scale = |n: usize| (n * lv.num / lv.den).max(1);
    if let Some(mp4) = &o.video_out {
        return run_grain(&cm, &work, mp4, scale(o.shapes));
    }

    let started = std::time::Instant::now();
    let mut drawn = Vec::new();
    for ly in &ls {
        let ly = Layer { n: scale(ly.n), ..ly.clone() };
        let d = draw(&cm, &work, &ly, started)?;
        let label = if d.name.is_empty() { String::new() } else { format!("層 {}: ", d.name) };
        let mix = if cm.digit.as_ref().is_some_and(|d| d.order.fill().is_some()) {
            format!("。字 {}・楕円 {}・三角形 {}・長方形 {}", d.by_kind[3], d.by_kind[0], d.by_kind[1], d.by_kind[2])
        } else if ly.kinds.only().is_some() {
            String::new()
        } else {
            format!("。楕円 {}・三角形 {}・長方形 {}", d.by_kind[0], d.by_kind[1], d.by_kind[2])
        };
        say!(
            "{label}図形 {}（重なりで捨てた {}{mix}）。評価の中の RMSE {:.3} / PSNR {:.2}（{:.1} 秒）",
            d.count,
            d.discarded,
            d.rmse,
            psnr(d.rmse),
            started.elapsed().as_secs_f64()
        );
        drawn.push((ly, d));
    }

    if o.layers.is_none() {
        let (ly, d) = &drawn[0];
        write_file(&o.output, &svg(&cm, &work, &[(ly, d)]))?;
        say!("→ {}（描いた結果の画質は scripts/quality.sh で測る）", o.output);
        if let (Some(mp4), Some(to)) = (&o.morph, &o.to) {
            // モーフィング: B を A と同じ大きさ・設定で描き、図形どうしを補間する（GDR-ANIM-002）
            let mut wb = Work { px: fit_to(&bmp::load(to)?, work.w, work.h), ow: work.ow, oh: work.oh, w: work.w, h: work.h, k: work.k, opaque: None, orig: None, hi: None };
            if let Some(st) = o.style {
                prep::apply(&mut wb.px, wb.w, wb.h, st.prep);
            }
            let db = draw(&cm, &wb, ly, started)?;
            say!("変わった先 {to}: 図形 {}（重なりで捨てた {}）", db.count, db.discarded);
            let scr = movie::Screen::new(work.w, work.h, o.aspect);
            let t = Target { w: work.w, h: work.h, px: Vec::new(), mask: vec![true; work.w * work.h], params: Params { alpha: o.alpha, ..Params::default() }, palette: Vec::new(), digit: None };
            morph::write(&t, &d.placed, &db.placed, (d.avg, db.avg), &scr, o.threads, movie::open(mp4)).map_err(|e| format!("モーフィング: {e}"))?;
            say!("→ {mp4}（モーフィングの動画）");
        }
        if let (Some(mp4), Some(raw)) = (&o.effect, &hole_b) {
            // 2 枚目を同じ大きさ・設定で描く（種類と数は --effect-hole-to-shape・to-n で替えられる）
            let mut wb = Work { px: raw.clone(), ow: work.ow, oh: work.oh, w: work.w, h: work.h, k: work.k, opaque: None, orig: None, hi: None };
            if let Some(st) = o.style
                && !st.prep.is_empty()
            {
                wb.orig = Some(wb.px.clone());
                prep::apply(&mut wb.px, wb.w, wb.h, st.prep);
            }
            let mut lb = (*ly).clone();
            let ts = o.hole_set.str("to-shape").trim();
            if !ts.is_empty() {
                lb.kinds = Kinds::parse(ts)?;
            }
            let tn = o.hole_set.num("to-n");
            if !tn.is_nan() {
                lb.n = tn as usize;
            }
            let db = draw(&cm, &wb, &lb, started)?;
            say!("組み上がる絵 {hole_to}: 図形 {}（重なりで捨てた {}）", db.count, db.discarded);
            let t = Target { w: work.w, h: work.h, px: Vec::new(), mask: vec![true; work.w * work.h], params: Params { alpha: o.alpha, ..Params::default() }, palette: Vec::new(), digit: None };
            let pb = wb.orig.clone().unwrap_or_else(|| wb.px.clone());
            write_effect(o, mp4, &work, &d.placed, &t, d.avg, Some((&db.placed, &pb, db.avg)))?;
        }
        if let (Some(res), Some(mp4)) = (&d.movie, &o.movie) {
            res.clone()?;
            say!("→ {mp4}（制作の過程の動画）");
        }
        if let (Some(res), Some(mp4)) = (&d.quiz, &o.quiz) {
            res.clone()?;
            say!("→ {mp4}（クイズの動画）");
        }
        return Ok(());
    }
    let all: Vec<(&Layer, &Drawn)> = drawn.iter().map(|(l, d)| (l, d)).collect();
    write_file(&o.output, &svg(&cm, &work, &all))?;
    let mut parts = Vec::new();
    for (ly, d) in &drawn {
        let one = svg(&cm, &work, &[(ly, d)]);
        write_file(&layer_name(&o.output, &d.name), &one)?;
        parts.push((d.depth, one));
    }
    say!("→ {}（層ごとの SVG は {}）", o.output, layer_name(&o.output, "名前"));
    if let Some(mp4) = &o.camera {
        // カメラの動画: 層を奥から手前へ重ね、奥行きで横に流れ、全体がゆっくり寄る（GDR-IO-007）
        let scr = movie::Screen::new(work.w, work.h, o.aspect);
        if drawn.iter().all(|(l, _)| l.depth == 0.0) {
            say!("どの層も depth が 0 なので、カメラは寄るだけになります");
        }
        let imgs: Vec<camera::LayerImg> = drawn
            .iter()
            .map(|(l, d)| {
                let (c, m) = d.canvas.as_ref().unwrap();
                camera::prepare(c, m, work.w, work.h, l.depth)
            })
            .collect();
        camera::write(&imgs, work.w, work.h, &scr, movie::open(mp4)).map_err(|e| format!("カメラ: {e}"))?;
        say!("→ {mp4}（カメラの動画）");
    }
    if let Some(mp4) = &o.anim {
        // 層の動きの動画: まばたき・うなずき（GDR-ANIM-001）
        let scr = movie::Screen::new(work.w, work.h, o.aspect);
        if drawn.iter().all(|(l, _)| l.mv == anim::Move::None) {
            say!("どの層にも move がないので、動きません（層の設定に move=blink・move=nod を書く）");
        }
        let imgs: Vec<camera::LayerImg> = drawn
            .iter()
            .map(|(l, d)| {
                let (c, m) = d.canvas.as_ref().unwrap();
                camera::prepare(c, m, work.w, work.h, l.depth)
            })
            .collect();
        let moves: Vec<(anim::Move, f64)> = drawn.iter().map(|(l, _)| (l.mv, l.angle)).collect();
        anim::write(&imgs, &moves, work.w, work.h, &scr, movie::open(mp4)).map_err(|e| format!("動き: {e}"))?;
        say!("→ {mp4}（動きの動画）");
    }
    if let Some(p) = &o.preview && o.scroll {
        let srcs: Vec<(f64, String)> = drawn.iter().map(|(_, d)| (d.depth, rel_path(p, &layer_name(&o.output, &d.name)))).collect();
        write_file(p, &layers::preview_scroll(&srcs, work.ow, work.oh))?;
        say!("→ {p}（スクロールで動く見本のページ。「ここから写す」〜「ここまで」を貼り、層の SVG を同じ場所に置く）");
    } else if let Some(p) = &o.preview {
        write_file(p, &layers::preview(&parts, work.ow, work.oh))?;
        say!("→ {p}（ブラウザで開き、マウスを動かす）");
    }
    Ok(())
}

/// 動画を図形で描き、粒度を時刻で変える動画を書く（GDR-ANIM-037・GDR-FIT-017）。SVG は最後のコマの図形
fn run_grain(cm: &Common, work: &Work, mp4: &str, n: usize) -> Result<(), String> {
    let o = cm.o;
    let gs = &o.grain_set;
    movie::check_tool()?;
    let info = platform::video_info(&o.input)?;
    let start = gs.num("start");
    if start + 1.0 / grain::FPS > info.dur {
        return Err(format!("--video-start {start} 秒が、動画の長さ {:.2} 秒より前ではありません", info.dur));
    }
    let rest = info.dur - start;
    let mut len = if gs.num("len").is_nan() { rest } else { gs.num("len") };
    if len > rest + 1e-9 {
        say!("--video-len {len} 秒は残り {rest:.2} 秒より長いので、終わりまでにします");
        len = rest;
    }
    if len > 600.0 {
        say!("使う長さを 600 秒までにします");
        len = 600.0;
    }
    let frames = ((len * grain::FPS).round() as usize).max(1);
    let (w, h) = (work.w, work.h);
    // 書き出しの大きさ: 元の縦横比で長い辺を --video-size に
    let ko = gs.num("size") / work.ow.max(work.oh) as f64;
    let (ow, oh) = (((work.ow as f64 * ko).round() as usize).max(2), ((work.oh as f64 * ko).round() as usize).max(2));
    let ks = ow as f64 / w as f64;
    let (cap, circle) = o.style.map(|st| (st.cap.map(|c| c * cm.size).unwrap_or(f64::INFINITY), st.circle)).unwrap_or((f64::INFINITY, false));
    // 決まったパレット（--palette・作風の色の組）はコマで変わらないので使える。下ごしらえはコマごと・下地は作風の色
    let pal: Vec<[f64; 3]> = o.palette.clone().unwrap_or_default();
    let prep_steps = o.style.map_or(&[][..], |st| st.prep);
    let base = o.style.and_then(|st| st.base).map(|b| b.map(|v| v as f64));
    let min_r = o.min_r.unwrap_or(if pal.is_empty() { fit::MIN_R } else { PALETTE_MIN_R });
    let min_h = if o.min_r.is_none() && pal.is_empty() { fit::MIN_H } else { 2.0 * min_r };
    let params = Params { alpha: o.alpha, kinds: o.kinds, min_r, min_h, elong: o.elong, cap, circle, digit_min: (o.digit_set.num("min") * 10.0).ceil() / 10.0, tilt: o.digit_set.num("tilt").to_radians(), ..Params::default() };
    let mut t = Target { w, h, px: Vec::new(), mask: vec![true; w * h], params, palette: pal.clone(), digit: cm.digit.clone() };
    let plan = Plan { shapes: n, searches: cm.searches, threads: o.threads, seed: o.seed, max_r0: cm.size / 3.0, pow: o.pow, batch: cm.batch };
    let kind = match gs.str("grain-curve") {
        "linear" => grain::Kind::Linear,
        "ease" => grain::Kind::Ease,
        _ => grain::Kind::Log,
    };
    // 数字の格子（GDR-FIT-018）: 曲線の物差しの図形の数は、いちばん細かい格子のマスの数
    let mut gridv = match &cm.digit {
        Some(dg) if o.digit_set.num("grid") > 0.0 => Some(GridVideo::new(cm, dg, w, h)?),
        _ => None,
    };
    let n = gridv.as_ref().map_or(n, |g| g.cells);
    let curve = grain::Curve::new(&grain::parse_points(gs.str("grain"))?, len, kind, gs.num("grain-steps").round() as usize, n)?;
    let (renew, band) = (gs.num("renew"), gs.num("renew-band"));
    say!(
        "動画 {}×{}・{:.2} 秒（{start} 秒から {len:.2} 秒・{frames} コマ）。評価 {w}×{h}・書き出し {ow}×{oh}・図形 {n}",
        info.w,
        info.h,
        info.dur
    );
    let mut src = grain::Frames::open(&o.input, &info, start, w, h)?;
    let (fw, fh) = (ow.div_ceil(8) * 8, oh + oh % 2);
    // 音: 使う区間の動画の音（--video-audio。形式と抑えは GDR-IO-017 と同じ）
    let audio_fn: Option<movie::AudioFn> = if gs.str("audio") == "on" && info.audio {
        let input = o.input.clone();
        Some(Box::new(move |nf: usize| {
            let fmt = audio::Fmt { rate: 48000, ch: 2 };
            let secs = nf as f64 / grain::FPS;
            let total = fmt.frames(secs);
            let m = audio::Music { start, volume: gs.num("volume"), fade_in: gs.num("audio-fade-in"), fade_out: gs.num("audio-fade-out"), fade_sine: true, delay: 0.0, looped: false, loop_end: None, xfade: 0.0, xfade_sine: true };
            let (st, l) = audio::read_range(&m, info.dur, secs);
            let src = platform::audio_read(&input, st, l, fmt.rate, fmt.ch)?;
            let (mut mix, _) = audio::music_track(&src, fmt, &m, total);
            audio::limit(&mut mix, fmt, audio::Limiter::Lookahead { limit: 0.9, look: 0.005, release: 0.2 });
            Ok((fmt, 192_000, mix))
        }))
    } else {
        if gs.str("audio") == "on" {
            say!("動画に音がないので、音なしで書きます");
        }
        None
    };
    let open = movie::open_with_audio(mp4, audio_fn);
    let mut sink = open(fw, fh, frames).map_err(|e| format!("動画: {e}"))?;
    let mut follow = fit::Follow::default();
    let started = std::time::Instant::now();
    let (mut sum, mut avg) = (fit::FollowStats::default(), [0.0; 3]);
    let (mut avg_prev, hold) = ([0.0; 3], gs.num("ground-hold"));
    let mut t_draw = 0.0;
    let mut last_shapes: Vec<Shape> = Vec::new();
    if gridv.is_some() && o.digit_set.is_given("text") && curve.at((frames.max(1) - 1) as f64 / grain::FPS) <= 0.0 {
        say!("最後のコマの粒度が 0 で字がないので、--digit-text は空のテキストになります");
    }
    for f in 0..frames {
        let tt = f as f64 / grain::FPS;
        avg = grain::set_target(&mut t, src.at(start + tt)?);
        if !prep_steps.is_empty() {
            prep::apply(&mut t.px, w, h, prep_steps);
            avg = grain::mean(&t.px);
        }
        // 地の色: 平均 → パレットのいちばん近い色（前のコマの色を保つ）→ 下地（GDR-ANIM-038）
        let prev = (f > 0).then_some(avg_prev);
        avg = grain::ground(avg, &pal, base, prev, hold);
        avg_prev = avg;
        if let Some(gd) = gridv.as_mut() {
            // 数字の格子（GDR-FIT-018）: 粒度で列を決め、全部のマスを評価し直す
            let g = curve.at(tt);
            let shapes = gd.frame(cm, &t, avg, g, start + tt)?;
            let t0 = std::time::Instant::now();
            let hi = grain::render(&t, &shapes, avg, ow, oh, ks);
            let (rgb, _, _) = movie::frame(&hi, ow, oh);
            movie::Sink::push(&mut sink, &rgb).map_err(|e| format!("動画: {e}"))?;
            t_draw += t0.elapsed().as_secs_f64();
            if f % 30 == 29 || f + 1 == frames {
                let el = started.elapsed().as_secs_f64();
                say!("コマ {}/{frames}・粒度 {g:.3}・{} {} 列 × {} 行・入れ替わった字 {}（描き直し {t_draw:.1} 秒・{el:.0} 秒・残り {:.0} 秒）", f + 1, if gd.dg.glyphs.cell { "文字の格子" } else { "数字の格子" }, gd.cols, gd.rows, gd.changed, el / (f + 1) as f64 * (frames - f - 1) as f64);
            }
            last_shapes = shapes;
            continue;
        }
        let upto = curve.upto(curve.at(tt));
        let (_, st) = grain::step(&t, &mut follow, &plan, f, avg, upto, band, renew);
        let t0 = std::time::Instant::now();
        let shapes: Vec<Shape> = follow.list.iter().map(|k| k.s).collect();
        let hi = grain::render(&t, &shapes, avg, ow, oh, ks);
        let (rgb, _, _) = movie::frame(&hi, ow, oh);
        movie::Sink::push(&mut sink, &rgb).map_err(|e| format!("動画: {e}"))?;
        t_draw += t0.elapsed().as_secs_f64();
        sum.cut += st.cut;
        sum.dropped += st.dropped;
        sum.searched += st.searched;
        sum.placed += st.placed;
        sum.t_fit += st.t_fit;
        sum.t_search += st.t_search;
        if f % 30 == 29 || f + 1 == frames {
            let el = started.elapsed().as_secs_f64();
            say!(
                "コマ {}/{frames}・粒度 {:.3}（{upto} 番まで）・図形 {}・捨てた {}・探した {}・置いた {}（合わせ直し {:.1} 秒・探索 {:.1} 秒・描き直し {:.1} 秒・{el:.0} 秒・残り {:.0} 秒）",
                f + 1,
                curve.at(tt),
                follow.list.len(),
                st.dropped,
                st.searched,
                st.placed,
                sum.t_fit,
                sum.t_search,
                t_draw,
                el / (f + 1) as f64 * (frames - f - 1) as f64
            );
        }
    }
    movie::Sink::finish(sink).map_err(|e| format!("動画: {e}"))?;
    if let Some(gd) = &gridv {
        say!("→ {mp4}（{frames} コマ・{:.1} 秒）", started.elapsed().as_secs_f64());
        // 最後のコマの格子をテキストに（GDR-IO-027）
        if o.digit_set.is_given("text") {
            write_grid_text(o.digit_set.str("text"), gd.last.as_ref().map(|(lay, vis)| (lay, gd.prev.as_slice(), vis.as_slice())), &gd.dg)?;
        }
        follow.list = last_shapes.iter().enumerate().map(|(i, s)| fit::Kept { n: i + 1, s: *s, rate: 0.0 }).collect();
    } else {
        say!("→ {mp4}（{frames} コマ・{:.1} 秒。粒度で捨てた {}・合わせ直しで捨てた {}・探した {}・置いた {}）", started.elapsed().as_secs_f64(), sum.cut, sum.dropped, sum.searched, sum.placed);
    }
    // SVG: 最後のコマの図形
    let ly = Layer { name: String::new(), n, region: None, holes: None, fill: Fill::Horizontal, grow: 0.0, depth: 0.0, kinds: o.kinds, colors: None, palette: None, mv: Default::default(), angle: 6.0, line: String::new() };
    let mut d = Drawn { name: String::new(), depth: 0.0, avg, ground: None, clip: String::new(), shapes: String::new(), count: follow.list.len(), by_kind: [0; 4], discarded: 0, rmse: 0.0, movie: None, quiz: None, palette: String::new(), canvas: None, placed: Vec::new() };
    let id = cm.digit.as_ref().map_or("kd", |dg| dg.glyphs.id());
    for k in &follow.list {
        d.shapes.push_str(&shape_svg_id(&k.s, id));
    }
    let last = Work { px: t.px.clone(), ow: work.ow, oh: work.oh, w, h, k: work.k, opaque: None, orig: None, hi: None };
    write_file(&o.output, &svg(cm, &last, &[(&ly, &d)]))?;
    say!("→ {}（最後のコマの図形）", o.output);
    Ok(())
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

/// 知らせに出す --digit-order の値。長い数字の列は頭の 20 桁と桁の数だけにする（e の 2500 桁などで知らせが埋まらないように）
fn order_label(ord: &str) -> String {
    const HEAD: usize = 20;
    let n = ord.chars().count();
    if n <= HEAD + 4 {
        return ord.to_string();
    }
    let head: String = ord.chars().take(HEAD).collect();
    format!("{head}…（{n} 桁）")
}

/// 字の図形（GDR-FIT-016・018〜022・GDR-IO-025〜027）の引数の検査（`parse_args` から。誤りの文と返す順は変えない。GDR-DEV-006）
/// 部品箱の動画の開始時の下地（GDR-FIT-025）: 画像・動画の下地を画面に合わせ、絵の無い所は描く場所の中を下地の色 avg・外を今の地の色で埋める。
/// 背景を消す形（--ground-fade が 0 でない）のときだけ。色・auto・残す形は None（今と同じ地。残す形は探索の始めの絵が下地）
fn ground_of(o: &Opt, gpic: &Option<ground::Pic>, t: &Target, avg: [f64; 3]) -> Result<Option<parts::Ground>, String> {
    let gs = &o.ground_set;
    let Some(pic) = gpic else { return Ok(None) };
    let ((sw, sh), r) = ground_frame(o, t.w, t.h);
    let scr = ground::place(pic, sw, sh, ground::Fit::parse(gs.str("fit")));
    let px = ground::screen(&scr, sw, r, avg, parts::PAGE);
    Ok(Some(if ground_fades(o) {
        say!("下地: {} の{}（{sw}×{sh} に {}）・背景は {} 秒で消えます（SVG・--movie・--quiz には入りません。残すなら --ground-fade 0）", o.ground, if matches!(ground::parse(&o.ground), ground::Src::Video(_)) { "コマ" } else { "絵" }, gs.str("fit"), gs.num("fade"));
        parts::Ground { px, keep: false, start: gs.num("fade-start"), fade: gs.num("fade"), ease: gs.str("fade-curve") == "ease", ui_in: gs.num("ui-in") }
    } else {
        // 残す形: 描く場所の中は下地のまま・余白だけ --ground-margin-fade 秒で今の地の色へ（0 で残す）
        parts::Ground { px, keep: true, start: 0.0, fade: gs.num("margin-fade"), ease: true, ui_in: gs.num("ui-in") }
    }))
}

/// 背景を消す形か（GDR-FIT-025）: 画像・動画の下地で、部品箱の動画があり --ground-fade が 0 でない
fn ground_fades(o: &Opt) -> bool {
    ground::parse(&o.ground).is_pic() && o.parts.is_some() && o.ground_set.num("fade") > 0.0
}

/// 下地を合わせる画面と、その中の描く場所（GDR-FIT-025）: 部品箱の動画があればその画面全体、なければ描く場所（w×h）
fn ground_frame(o: &Opt, w: usize, h: usize) -> ((usize, usize), (f64, f64, f64, f64)) {
    if o.parts.is_none() {
        return ((w, h), (0.0, 0.0, w as f64, h as f64));
    }
    let ui = if o.parts_stream {
        parts::Ui::Stream
    } else if o.parts_shot {
        parts::Ui::Shot
    } else {
        parts::Ui::Box
    };
    let meter = o.hype.then(|| hype::Hype::from(&o.hype_set)).filter(|h| h.meter).map(|h| (h.meter_pos, h.meter_h));
    parts::pic_rect(ui, w, h, o.aspect == Some((16, 9)), o.title.is_some() && !o.parts_reverse, meter)
}

/// 開始時の下地（GDR-FIT-025）の組み合わせ。形は「画像・動画の下地で、部品箱の動画があり --ground-fade が 0 でなければフェードの形・
/// それ以外は残す形」。効かないオプションを付けたら誤り（直し方を添える）
fn check_ground(o: &Opt) -> Result<(), String> {
    let gs = &o.ground_set;
    let src = ground::parse(&o.ground);
    if src != ground::Src::Auto {
        for (on, k) in [(o.layers.is_some(), "--layers"), (o.no_paper, "--no-paper"), (o.video_out.is_some(), "--video"), (o.morph.is_some(), "--morph"), (o.effect.is_some(), "--effect")] {
            if on {
                return Err(format!("--ground は {k} と一緒に使えません（GDR-FIT-025）"));
            }
        }
    }
    let pic = src.is_pic();
    if gs.is_given("at") && !matches!(src, ground::Src::Video(_)) {
        return Err("--ground-at は動画の下地（--ground 動画.mp4）と一緒に使います".into());
    }
    if gs.is_given("fit") && !pic {
        return Err("--ground-fit は画像・動画の下地と一緒に使います".into());
    }
    let parts = o.parts.is_some();
    for k in ["fade", "margin-fade", "ui-in"] {
        if gs.is_given(k) && !(parts && pic) {
            return Err(format!("--ground-{k} は部品箱の動画（--parts）で画像・動画の下地のときに使います"));
        }
    }
    if gs.is_given("ui-in") && !(o.parts_stream || o.parts_shot) {
        return Err("--ground-ui-in はストリーム UI・撃ち込む UI（--parts-ui stream|shot）のときに使います（箱 UI は始まりのコマに重ねがない）".into());
    }
    let fade = parts && pic && gs.num("fade") > 0.0;
    for k in ["fade-start", "fade-curve"] {
        if gs.is_given(k) && !fade {
            return Err(format!("--ground-{k} は背景を消すとき（--parts で画像・動画の下地・--ground-fade が 0 でない）に使います"));
        }
    }
    if gs.is_given("margin-fade") && fade {
        return Err("--ground-margin-fade は下地を残すとき（--ground-fade 0）に使います（背景を消すときは余白も一緒に消える）".into());
    }
    if pic && o.parts_reverse {
        return Err("画像・動画の下地は --parts-reverse と一緒に使えません（逆向きの型は写真から始まる）".into());
    }
    // 残す形: 探索と SVG に下地が入る
    if pic && !fade {
        if o.digit_set.num("grid") > 0.0 {
            return Err("下地を残すとき（画像・動画の下地で --ground-fade 0 か --parts なし）は数字の格子（--digit-grid）と一緒に使えません（格子は地を 1 色と見る。--parts で背景を消す形なら使えます）".into());
        }
        if o.every.is_some() {
            return Err("下地を残すとき（画像・動画の下地で --ground-fade 0 か --parts なし）は -e と一緒に使えません（途中の SVG の数だけ下地の絵が埋まる。--parts で背景を消す形なら使えます）".into());
        }
    }
    Ok(())
}

fn check_digit(o: &mut Opt) -> Result<(), String> {
    if let Some(k) = o.digit_set.given()
        && o.kinds.only() != Some(Kind::Digit)
    {
        return Err(format!("{k} は --shape digit と一緒に使います"));
    }
    if o.kinds.only() == Some(Kind::Digit) {
        digits_file(o)?;
        if o.layers.is_some() || o.morph.is_some() || o.effect.is_some() {
            return Err("数字の図形（--shape digit）は --layers・--morph・--effect と一緒に使えません".into());
        }
        if o.style.is_some_and(|st| st.stroke.is_some() || st.grid.is_some()) {
            return Err("数字の図形（--shape digit）は縁の線・格子の作風（stainedglass・pixelart）と一緒に使えません".into());
        }
        let ord = o.digit_set.str("order").to_string();
        let ord = ord.as_str();
        if !(ord == "free" || ord == "pi" || ord == "random" || !ord.is_empty() && ord.bytes().all(|b| b.is_ascii_digit())) {
            return Err(format!("--digit-order は free・pi・random・数字の列（0〜9）です: {ord}"));
        }
        let ds = &o.digit_set;
        let grid = ds.num("grid") > 0.0;
        // random は探して置くときだけ（GDR-FIT-020）
        if ord == "random" && grid {
            return Err("--digit-order random は字を探して置くとき（--digit-grid なし）だけ使えます".into());
        }
        // 文の順（GDR-FIT-020）: 字の組は文から決まるので、ほかの並び・字の組のオプションとは使わない
        let (ot, of) = (ds.is_given("order-text"), ds.is_given("order-file"));
        if ot && of {
            return Err("--digit-order-text と --digit-order-file は一緒に使えません".into());
        }
        if ot && ds.str("order-text").is_empty() || of && ds.str("order-file").is_empty() {
            return Err("文の順の文が空です".into());
        }
        for k in ["order-file-as", "order-file-max"] {
            if ds.is_given(k) && !of {
                return Err(format!("--digit-{k} は --digit-order-file と一緒に使います"));
            }
        }
        if ds.is_given("order-fill") && !["repeat", "kaomoji"].contains(&ds.str("order-fill")) {
            fill_kinds(ds.str("order-fill"))?;
        }
        for k in ["order-fill-kaomoji", "order-fill-kaomoji-whole"] {
            if ds.is_given(k) && ds.str("order-fill") != "kaomoji" {
                return Err(format!("--digit-{k} は --digit-order-fill kaomoji と一緒に使います"));
            }
        }
        if ds.is_given("order-fill-kaomoji") && ds.str("order-fill-kaomoji").split_whitespace().next().is_none() {
            return Err("--digit-order-fill-kaomoji の顔文字の一覧が空です".into());
        }
        if ds.is_given("order-fill") && !(ot || of) {
            return Err("--digit-order-fill は文の順（--digit-order-text・--digit-order-file）と一緒に使います".into());
        }
        // src の区切り（GDR-FIT-023）: 文の順のときだけ・上限は塊を作る区切りのときだけ・行の頭の記号は mixed のときだけ
        let unit = ds.str("order-unit");
        for k in ["order-unit", "order-unit-max", "order-prefix-whole", "order-prefix-image", "order-prefix-escape"] {
            if ds.is_given(k) && !(ot || of) {
                return Err(format!("--digit-{k} は文の順（--digit-order-text・--digit-order-file）と一緒に使います"));
            }
        }
        if ds.is_given("order-unit-max") && ["char", "image"].contains(&unit) {
            return Err(format!("--digit-order-unit-max は --digit-order-unit line・word・mixed と一緒に使います（今は {unit}）"));
        }
        for k in ["order-prefix-whole", "order-prefix-image", "order-prefix-escape"] {
            if ds.is_given(k) && unit != "mixed" {
                return Err(format!("--digit-{k} は --digit-order-unit mixed と一緒に使います"));
            }
        }
        if unit == "mixed" {
            prefixes(ds)?;
        }
        if unit != "char" {
            if of && ds.str("order-file-as") != "text" {
                return Err(format!("--digit-order-unit {unit} は --digit-order-file-as text（既定）と一緒に使います"));
            }
            if ds.str("order-fill") == "kaomoji" {
                return Err(format!("--digit-order-fill kaomoji は --digit-order-unit {unit} と一緒に使えません（繰り返し・図形で補うは使えます）"));
            }
        }
        // 画像の部品（GDR-FIT-024）: --digit-image-* は image・mixed のときだけ。image はフォントを使わない
        if let Some(k) = ["image-threshold", "image-invert", "image-size", "image-simplify"].iter().find(|k| ds.is_given(k))
            && !["image", "mixed"].contains(&unit)
        {
            return Err(format!("--digit-{k} は --digit-order-unit image・mixed と一緒に使います"));
        }
        if unit == "image" {
            if let Some(k) = ["font", "curve"].iter().find(|k| ds.is_given(k)) {
                return Err(format!("--digit-{k} は --digit-order-unit image と一緒に使えません（画像の部品はフォントを使わない）"));
            }
        }
        if unit == "image" && !platform::AVAILABLE {
            return Err("画像の部品はこの OS では使えません".into());
        }
        if ot || of {
            let by = o.style.map_or(String::new(), |st| format!("（作風 {} が決めています）", st.name));
            for k in ["order", "set", "chars", "message", "message-file", "message-offset"] {
                if ds.is_given(k) {
                    return Err(format!("--digit-{k} は文の順（--digit-order-text・--digit-order-file）と一緒に使えません"));
                }
            }
            if !ds.str("chars").is_empty() || grid {
                return Err(format!("文の順（--digit-order-text・--digit-order-file）は --digit-grid・--digit-chars と一緒に使えません{by}"));
            }
            if o.hype_set.str("meter-digits") == "on" {
                return Err("--parts-hype-meter-digits on は文の順と一緒に使えません（メーターは数字だけ）".into());
            }
        }
        // 文字の格子（GDR-FIT-019）・文字の図形（GDR-FIT-020）: 効いている --digit-chars で決め、使う数字・埋める文は付けたら誤り
        if ds.is_given("chars") && ds.str("chars").is_empty() {
            return Err("--digit-chars は 1 字以上です".into());
        }
        let chars_on = !ds.str("chars").is_empty();
        if chars_on {
            glyph::parse_chars(ds.str("chars"))?;
            let by = if ds.is_given("chars") { String::new() } else { format!("（作風 {} が --digit-chars を決めています）", o.style.map_or("", |st| st.name)) };
            let what = if grid { "文字の格子" } else { "文字の図形" };
            for k in ["set", "message", "message-file", "message-offset"] {
                if ds.is_given(k) {
                    return Err(format!("--digit-{k} は{what}（--digit-chars）と一緒に使えません{by}"));
                }
            }
            if grid && ds.is_given("order") {
                return Err(format!("--digit-order は文字の格子（--digit-chars と --digit-grid）と一緒に使えません{by}"));
            }
            if !(ord == "free" || ord == "random") {
                return Err("文字の図形（--digit-chars）の並び（--digit-order）は free・random です".into());
            }
            if o.hype_set.str("meter-digits") == "on" {
                return Err(format!("--parts-hype-meter-digits on は{what}（--digit-chars）と一緒に使えません（メーターは数字だけ）"));
            }
        }
        // テキストの書き出し（GDR-IO-026）
        if ds.is_given("text") {
            let tp = ds.str("text");
            if tp.is_empty() {
                return Err("--digit-text のファイルの名前が空です".into());
            }
            if ds.num("grid") == 0.0 {
                return Err("--digit-text は --digit-grid と一緒に使います（格子の字を書き出すファイル。文の順に置くのは --digit-order-text）".into());
            }
        }
        // 埋める文（GDR-IO-025）: 0 と 1 だけ・並びの縛りとは一緒に使わない
        let (msg, mf) = (ds.is_given("message"), ds.is_given("message-file"));
        if msg && mf {
            return Err("--digit-message と --digit-message-file は一緒に使えません".into());
        }
        if msg && ds.str("message").is_empty() || mf && ds.str("message-file").is_empty() {
            return Err("埋める文が空です".into());
        }
        if msg || mf {
            if ord != "free" {
                return Err("--digit-message・--digit-message-file と --digit-order は一緒に使えません".into());
            }
            if ds.is_given("set") && digit::parse_set(ds.str("set"))? != vec![0, 1] {
                return Err("埋める文は 0 と 1 だけで置きます（--digit-set は 01）".into());
            }
            o.digit_set.preset("set", "01")?;
            if o.video_out.is_some() && o.digit_set.num("grid") == 0.0 {
                return Err("--video で文を埋めるのは数字の格子（--digit-grid）のときだけです".into());
            }
        }
        if o.digit_set.is_given("message-offset") && !(mf && o.video_out.is_some()) {
            return Err("--digit-message-offset は --digit-message-file と --video と一緒に使います".into());
        }
        if !chars_on {
            let set = digit::parse_set(o.digit_set.str("set"))?;
            if ord != "free" && ord != "random" {
                order::check_order(ord, &set)?;
            }
        }
        digit_grid_check(o)?;
    }
    Ok(())
}

/// 演出の台本の行（`--parts-script` を書いた順につなぐ。書かなければ None = 既定の台本と近道に任せる。GDR-ANIM-040）
fn script_lines(o: &Opt) -> Result<Option<Vec<scenario::Line>>, String> {
    if o.parts_script.is_empty() {
        return Ok(None);
    }
    let mut v = Vec::new();
    for sp in &o.parts_script {
        v.extend(scenario::load(sp)?);
    }
    Ok(Some(v))
}

/// 行の頭の記号（`--digit-order-prefix-*`。GDR-FIT-023）: どれも空白・制御文字でない 1 字で、互いに違う字
fn prefixes(ds: &opts::Set) -> Result<textsrc::Prefix, String> {
    let one = |k: &str| {
        let s = ds.str(k);
        let mut c = s.chars();
        match (c.next(), c.next()) {
            (Some(x), None) if !x.is_whitespace() && !x.is_control() => Ok(x),
            _ => Err(format!("--digit-{k} は空白・制御文字でない 1 字です: {s:?}")),
        }
    };
    let p = textsrc::Prefix { whole: one("order-prefix-whole")?, image: one("order-prefix-image")?, escape: one("order-prefix-escape")? };
    if p.whole == p.image || p.whole == p.escape || p.image == p.escape {
        return Err("--digit-order-prefix-whole・-image・-escape は互いに違う字にします".into());
    }
    Ok(p)
}

/// 区切った src の字形と並び（`--digit-order-unit` が char でないとき。GDR-FIT-023）: 文を区切り、1 字と塊を 1 つの表にする
fn order_units(o: &Opt, n: usize, curve: usize) -> Result<glyph::TextOrder, String> {
    let ds = &o.digit_set;
    let (font, unit) = (ds.str("font"), ds.str("order-unit"));
    let text = if ds.is_given("order-text") {
        ds.str("order-text").to_string()
    } else {
        let mib = ds.num("order-file-max");
        let (t, skipped) = textsrc::read_text(ds.str("order-file"), (mib * 1048576.0) as usize, mib)?;
        if skipped > 0 {
            say!("歌詞の時刻の印のない行 {} 行は読みません", skipped);
        }
        t
    };
    let max = ds.num("order-unit-max").round() as usize;
    let pre = prefixes(ds).unwrap_or(textsrc::Prefix { whole: '=', image: '@', escape: '\\' });
    let (parts, cut) = textsrc::split_units(&text, unit, max, pre);
    if cut > 0 {
        say!("置く字が {max} 字を超える塊 {cut} 個は、頭から {max} 字で切ります（--digit-order-unit-max）");
    }
    let mut pieces = Vec::new();
    let mut shapes: std::collections::HashMap<String, glyph::Piece> = std::collections::HashMap::new();
    for p in parts {
        match p {
            textsrc::Part::Chars(s) => pieces.extend(s.chars().map(glyph::Piece::Char)),
            textsrc::Part::Whole(w) => pieces.push(glyph::Piece::Whole(w)),
            textsrc::Part::Image(path, line) => {
                let full = image_path(o, &path)?;
                if !shapes.contains_key(&full) {
                    let at = if unit == "mixed" { format!("{line} 行目の画像の行（{}{path}）", pre.image) } else { format!("{line} 行目の画像（{path}）") };
                    let hint = if unit == "mixed" { format!("（行の頭の {} を字として置くなら {}{} と書きます）", pre.image, pre.escape, pre.image) } else { String::new() };
                    let (contours, hw) = image_shape(ds, &full).map_err(|e| format!("{at}: {e}{hint}"))?;
                    let label: String = path.chars().filter(|&c| glyph::is_text_char(c)).collect();
                    shapes.insert(full.clone(), glyph::Piece::Image { key: full.clone(), label, contours, hw });
                }
                pieces.push(shapes[&full].clone());
            }
        }
    }
    if pieces.is_empty() {
        return Err("文の順の文が空です（置く部品がありません）".into());
    }
    if !shapes.is_empty() {
        let edges: usize = shapes.values().map(|p| if let glyph::Piece::Image { contours, .. } = p { contours.iter().map(Vec::len).sum() } else { 0 }).sum();
        say!("画像の部品 {} 種（輪郭の辺 {edges}）", shapes.len());
    }
    // 画像だけの src（unit image）はフォントを使わない（GDR-FIT-024）
    let font = if unit == "image" { "" } else { font };
    let mut to = glyph::Glyphs::load_pieces(font, curve, &pieces)?;
    if to.cut {
        say!("文の順の部品が 255 種を超えたので、256 種目の部品の手前で切ります（{} 部品）", to.seq.len());
    }
    if !to.skipped.is_empty() {
        let list: Vec<String> = to.skipped.iter().take(10).map(|(c, k)| format!("「{c}」{k}")).collect();
        let more = if to.skipped.len() > 10 { "・ほか" } else { "" };
        say!("フォント {font} で置けない字 {} 種（{}{more}）は飛ばします", to.skipped.len(), list.join("・"));
    }
    to.seq.truncate(n);
    Ok(to)
}

/// 画像の部品のパス（GDR-FIT-024）: src のファイルからの相対（--digit-order-text なら作業の場所から）。`~/` は HOME から
fn image_path(o: &Opt, path: &str) -> Result<String, String> {
    let ds = &o.digit_set;
    if let Some(rest) = path.strip_prefix("~/") {
        let home = std::env::var("HOME").map_err(|_| format!("~/ を開く HOME がありません: {path}"))?;
        return Ok(format!("{}/{rest}", home.trim_end_matches('/')));
    }
    let p = std::path::Path::new(path);
    if p.is_absolute() || !ds.is_given("order-file") {
        return Ok(path.to_string());
    }
    let base = std::path::Path::new(ds.str("order-file")).parent().unwrap_or(std::path::Path::new(""));
    Ok(base.join(p).to_string_lossy().into_owned())
}

/// 画像を読んで部品の形にする（GDR-FIT-024）: 白黒にし、輪郭を取り、外接の箱の真ん中を原点に高さ 2 に
fn image_shape(ds: &opts::Set, path: &str) -> Result<(Vec<Vec<(f64, f64)>>, f64), String> {
    if !platform::AVAILABLE {
        return Err("画像の部品はこの OS では使えません".into());
    }
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let (w, h, px) = platform::image_load(&b).ok_or_else(|| format!("{path} を画像として読めません"))?;
    let cfg = silhouette::Cfg { size: ds.num("image-size").round() as usize, threshold: ds.num("image-threshold"), invert: ds.str("image-invert") == "on", simplify: ds.num("image-simplify") };
    let (m, mw, mh) = silhouette::mask(&px, w, h, &cfg);
    let cs = silhouette::trace(&m, mw, mh, cfg.simplify);
    silhouette::normalize(&cs).ok_or_else(|| format!("{path} の形が空です（--digit-image-threshold・--digit-image-invert で形にする所を変えます）"))
}

/// src の画像の部品（読むファイルの確かめに足す。GDR-CLI-007）: 行の番号付きの名前とパス。src を読めなければ空（誤りは読む所で出す）
fn src_images(o: &Opt) -> Vec<iocheck::File> {
    let ds = &o.digit_set;
    let unit = ds.str("order-unit");
    if o.kinds.only() != Some(Kind::Digit) || !["image", "mixed"].contains(&unit) {
        return Vec::new();
    }
    let text = if ds.is_given("order-text") {
        ds.str("order-text").to_string()
    } else {
        let mib = ds.num("order-file-max");
        match textsrc::read_text(ds.str("order-file"), (mib * 1048576.0) as usize, mib) {
            Ok((t, _)) => t,
            Err(_) => return Vec::new(),
        }
    };
    let Ok(pre) = prefixes(ds) else { return Vec::new() };
    let (parts, _) = textsrc::split_units(&text, unit, 64, pre);
    parts
        .into_iter()
        .filter_map(|p| if let textsrc::Part::Image(path, line) = p { image_path(o, &path).ok().map(|f| iocheck::File::new(format!("src の {line} 行目の画像"), f)) } else { None })
        .collect()
}

/// 数字の列のファイル（`--digit-order-file-as digits`。GDR-ANIM-040）: 読んだ列を --digit-order の数字の列に移し、
/// 文の順のオプション（--digit-order-file・-as・-max）は付けなかったことにする（以後は数字の列と同じ道）
fn digits_file(o: &mut Opt) -> Result<(), String> {
    let ds = &o.digit_set;
    if ds.str("order-file-as") != "digits" {
        return Ok(());
    }
    if !ds.is_given("order-file") {
        return Err("--digit-order-file-as は --digit-order-file と一緒に使います".into());
    }
    for k in ["order", "order-text"] {
        if ds.is_given(k) {
            return Err(format!("--digit-{k} は --digit-order-file-as digits と一緒に使えません（数字の列はファイルから読みます）"));
        }
    }
    let mib = ds.num("order-file-max");
    let seq = textsrc::read_digits(ds.str("order-file"), (mib * 1048576.0) as usize, mib)?;
    o.digit_set.force("order", &seq)?;
    for k in ["order-file", "order-file-as", "order-file-max"] {
        o.digit_set.clear(k);
    }
    Ok(())
}

/// 数字の図形の設定（GDR-FIT-016）: 字形をフォントから取り、置いてよい数字と並びを決めて束ねる（`run` から。GDR-DEV-006）
fn digit_setup(o: &Opt, lv: &Level, work: &Work) -> Result<Option<std::sync::Arc<digit::Digits>>, String> {
    Ok(if o.kinds.only() == Some(Kind::Digit) {
        let ds = &o.digit_set;
        // 文字の格子（GDR-FIT-019）は --digit-chars の字・字の枠の位置のまま
        let chars = (!ds.str("chars").is_empty()).then(|| glyph::parse_chars(ds.str("chars"))).transpose()?;
        let curve = ds.num("curve").round() as usize;
        // 文の順（GDR-FIT-020）: 字の組と並びは文から
        let text_order = ds.is_given("order-text") || ds.is_given("order-file");
        let mut oseq = None;
        let mut kao: Option<usize> = None;
        let mut wholes = Vec::new();
        let g = match (text_order, &chars) {
            (true, _) => {
                let n0 = (o.shapes * lv.num / lv.den).max(1);
                let mut to = order_glyphs(o, n0, curve)?;
                // 顔文字で補う（GDR-FIT-022）: 字形の表に顔文字の字と丸ごとの顔文字を足し、並びを図形の数まで延ばす
                if ds.str("order-fill") == "kaomoji" && to.seq.len() < n0 {
                    let msg_len = to.seq.len();
                    to = kaomoji_order(o, to, n0, curve)?;
                    kao = Some(msg_len);
                }
                oseq = Some(to.seq);
                wholes = to.wholes;
                to.glyphs
            }
            (false, Some(c)) => glyph::Glyphs::load_chars(ds.str("font"), curve, c, ds.num("grid") > 0.0)?,
            (false, None) => glyph::Glyphs::load(ds.str("font"), curve)?,
        };
        // 格子でない文字の図形は空白を置かない
        let set: Vec<u8> = match &chars {
            _ if text_order => (0..g.g.len() as u8).collect(),
            Some(c) if ds.num("grid") == 0.0 => (0..g.g.len() as u8).filter(|&i| !glyph::is_space(c[i as usize])).collect(),
            Some(_) => (0..g.g.len() as u8).collect(),
            None => digit::parse_set(ds.str("set"))?,
        };
        // 数字の格子なら、円周率の桁の数はマスの数（GDR-FIT-018）
        let n = if ds.num("grid") > 0.0 {
            let hw = set.iter().map(|&d| g.g[d as usize].hw).fold(0.0, f64::max);
            dgrid::Layout::new(work.w, work.h, ds.num("grid") as usize, ds.num("grid-gap"), hw).len()
        } else {
            (o.shapes * lv.num / lv.den).max(1)
        };
        // 埋める文（GDR-IO-025）: 並びを文のビットにする（時刻付きの歌詞は 1 枚の絵ならすべての行をつなぐ。動画はコマごとに替える）
        // 動画の時刻付きの歌詞は、並びに入れずにコマごとに引く
        let (text, lyrics) = match message(o)? {
            Some(Msg::Text(t)) => (Some(t), None),
            Some(Msg::Timed(l)) if o.video_out.is_some() => (None, Some(l)),
            Some(Msg::Timed(l)) => (Some(l.all()), None),
            None => (None, None),
        };
        let order = match &text {
            Some(t) => crate::bits::bits(t).iter().map(|b| char::from(b'0' + b)).collect(),
            None => ds.str("order").to_string(),
        };
        let mut dg = digit::Digits::new(g, &order, n)?.with_set(set)?;
        dg.wholes = wholes;
        dg.point = match ds.str("order-point") {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
        if order == "random" {
            dg.randomize(n, o.seed);
        }
        if let Some(seq) = oseq {
            let len = kao.unwrap_or(seq.len());
            // 知らせの数の語（src を区切ったら部品の数。GDR-FIT-023）
            let u = if ds.str("order-unit") == "char" { "字" } else { "部品" };
            let tail = match ds.str("order-fill") {
                "repeat" => order::Tail::Repeat,
                "kaomoji" => order::Tail::Kaomoji { whole: ds.num("order-fill-kaomoji-whole").round() as usize, custom: !ds.str("order-fill-kaomoji").is_empty() },
                f => order::Tail::Shapes(fill_kinds(f)?),
            };
            match (&tail, kao) {
                (_, Some(m)) => {
                    let whole = (ds.num("order-fill-kaomoji-whole").round() as usize).min(n - m);
                    say!("文の順の文 {m} 字を置いた後、残りの {} 枚は顔文字で補います（頭の {whole} 枚は顔文字を丸ごと、その後は 1 字ずつ）", n - m);
                }
                _ if len >= n => say!("文の順の文の頭から、図形の数の {n} {u}を置きます"),
                (order::Tail::Repeat, None) => say!("文の順の文 {len} {u}を {:.1} 回くり返して置きます", n as f64 / len as f64),
                (order::Tail::Shapes(k), None) => say!("文の順の文 {len} {u}を置いた後、残りの {} 枚は {} で補います", n - len, k.label()),
                // 顔文字で補い文が短ければ、並びは顔文字の分まで延びている（kao がある）
                (order::Tail::Kaomoji { .. }, None) => unreachable!("顔文字で補う並びは延ばしてある"),
            }
            dg.order.rule = order::Rule::Text { len, tail };
            dg.order.seq = seq;
        }
        if let Some(l) = lyrics {
            dg.order.rule = order::Rule::Bits { bytes: l.all().len(), lyrics: Some(l) };
        }
        if let Some(t) = &text {
            dg.order.rule = order::Rule::Bits { bytes: t.len(), lyrics: None };
            if dg.order.seq.len() > n {
                say!("埋める文が入りきりません（{} バイト中 {} バイト。区切りを含めて {} 個のビットに {} 個の図形）", t.len(), (n / 8).min(t.len()), dg.order.seq.len(), n);
            }
        }
        Some(std::sync::Arc::new(dg))
    } else {
        None
    })
}

/// 文の順（GDR-FIT-020・GDR-FIT-021）の字形と並び。--digit-order-text はそのまま。--digit-order-file は --digit-order-file-as の読み方で:
/// text は丸ごと読み（上限を超えたら誤り）、時刻付きの歌詞なら時刻の順の行をつなぎ、行の中の時刻を外す。
/// lossy・bytes・hex は置ける字が n に届くまで少しずつ読み、置けない字で足りなければ読み足す（ファイルの終わり・上限・256 種目まで）。並びは n 字で切る
/// --digit-order-fill の補う種類（--shape と同じ書き方。数字は誤り。GDR-FIT-021）
fn fill_kinds(s: &str) -> Result<Kinds, String> {
    let k = Kinds::parse(s).map_err(|e| format!("--digit-order-fill: {e}"))?;
    if k.as_slice().contains(&Kind::Digit) {
        return Err("--digit-order-fill は ellipse・triangle・rect・mix（カンマで並べる）か repeat です（digit は使えません）".into());
    }
    Ok(k)
}

/// 顔文字で補う並び（GDR-FIT-022）: 文の字の後に、一覧から乱数で選んだ顔文字を図形の数 n まで並べる。
/// 頭の --digit-order-fill-kaomoji-whole 枚は丸ごとの字形 1 枚ずつ、その後は顔文字の字を 1 字ずつ
fn kaomoji_order(o: &Opt, to: glyph::TextOrder, n: usize, curve: usize) -> Result<glyph::TextOrder, String> {
    let ds = &o.digit_set;
    let mut list: Vec<String> = if ds.str("order-fill-kaomoji").is_empty() { textsrc::KAOMOJI.iter().map(|s| s.to_string()).collect() } else { ds.str("order-fill-kaomoji").split_whitespace().map(String::from).collect() };
    // 置けない字を含む顔文字は一覧から外す（レビュー A-5）
    let probe = glyph::Glyphs::load_text(ds.str("font"), curve, &list.concat()).map_err(|_| format!("顔文字の一覧に、フォント {} で置ける字がありません", ds.str("font")))?;
    let bad: Vec<char> = probe.skipped.iter().map(|x| x.0).collect();
    let before = list.len();
    list.retain(|k| !k.chars().any(|c| bad.contains(&c)));
    if list.len() < before {
        say!("フォント {} で置けない字を含む顔文字 {} 個は使いません", ds.str("font"), before - list.len());
    }
    // 字の表の残りに入るものだけ（文の字 → 顔文字の字 → 丸ごとの字形。255 種まで。レビュー A-4）
    let mut kinds: Vec<char> = to.glyphs.chars.clone();
    let mut fit_list = Vec::new();
    for k in list {
        let mut add: Vec<char> = Vec::new();
        for c in glyph::text_chars(&k) {
            if !kinds.contains(&c) && !add.contains(&c) {
                add.push(c);
            }
        }
        if kinds.len() + add.len() + fit_list.len() < 255 {
            kinds.extend(add);
            fit_list.push(k);
        }
    }
    let list = fit_list;
    if list.is_empty() {
        return Err("顔文字の一覧に、置ける顔文字がありません（字の種類が 255 を超えるか、フォントで置けない字があります）".into());
    }
    let msg: String = to.seq.iter().map(|&i| to.glyphs.chars[i as usize]).collect();
    let m = to.seq.len();
    let whole_n = (ds.num("order-fill-kaomoji-whole").round() as usize).min(n - m);
    let mut r = rng::Rng::new(o.seed ^ 0x6B61_6F6D_6F6A_6921);
    let picks: Vec<usize> = (0..whole_n).map(|_| r.n(list.len() as u64) as usize).collect();
    // 1 字ずつの分: 置く字が残りの数に届くまで顔文字をつなぐ
    let mut tail = String::new();
    let need = n - m - whole_n;
    while glyph::text_chars_count(&tail) < need {
        tail.push_str(&list[r.n(list.len() as u64) as usize]);
    }
    let text = format!("{msg}{tail}");
    let t = glyph::Glyphs::load_text_whole(ds.str("font"), curve, &text, &list)?;
    if !t.skipped.is_empty() {
        let lst: Vec<String> = t.skipped.iter().take(10).map(|(c, k)| format!("「{c}」{k}")).collect();
        say!("顔文字の字のうち、フォントで置けない字 {} 種（{}）は飛ばします", t.skipped.len(), lst.join("・"));
    }
    let mut seq: Vec<u8> = t.seq[..m.min(t.seq.len())].to_vec();
    seq.extend(picks.iter().filter_map(|&k| t.whole[k]));
    seq.extend(t.seq[m.min(t.seq.len())..].iter().copied());
    seq.truncate(n);
    Ok(glyph::TextOrder { seq, ..t })
}

fn order_glyphs(o: &Opt, n: usize, curve: usize) -> Result<glyph::TextOrder, String> {
    let ds = &o.digit_set;
    let font = ds.str("font");
    if ds.str("order-unit") != "char" {
        return order_units(o, n, curve);
    }
    let mut to = if ds.is_given("order-text") {
        glyph::Glyphs::load_text(font, curve, ds.str("order-text"))?
    } else {
        let path = ds.str("order-file");
        let mode = ds.str("order-file-as");
        let mib = ds.num("order-file-max");
        let max = (mib * 1048576.0) as usize;
        if mode == "text" {
            let (t, skipped) = textsrc::read_text(path, max, mib)?;
            if skipped > 0 {
                say!("歌詞の時刻の印のない行 {} 行は読みません", skipped);
            }
            if glyph::text_chars(&t).is_empty() {
                return Err("文の順の文が空です（置く字がありません）".into());
            }
            glyph::Glyphs::load_text(font, curve, &t)?
        } else {
            let mut want = n;
            loop {
                let ft = textsrc::read_text_file(path, mode, want, max, 1 << 16)?;
                let stop = ft.eof || ft.bytes >= max;
                if glyph::text_chars(&ft.text).is_empty() {
                    if stop {
                        return Err(format!("{path} に置く字がありません（--digit-order-file-as {mode}）"));
                    }
                    want = want.saturating_mul(2);
                    continue;
                }
                let to = glyph::Glyphs::load_text(font, curve, &ft.text)?;
                if to.seq.len() >= n || stop || to.cut {
                    if ft.bytes >= max && !ft.eof && to.seq.len() < n {
                        say!("{path} は読む上限 {mib} MiB で止めました（置ける字 {}）", to.seq.len());
                    } else if !ft.eof {
                        say!("{path} は頭から {} バイトだけ読みました", ft.bytes);
                    }
                    break to;
                }
                want += (n - to.seq.len()) * 2;
            }
        }
    };
    if to.cut {
        say!("文の順の文の字が 255 種を超えたので、256 種目の字の手前で切ります（{} 字）", to.seq.len());
    }
    if !to.skipped.is_empty() {
        let list: Vec<String> = to.skipped.iter().take(10).map(|(c, k)| format!("「{c}」{k}")).collect();
        let more = if to.skipped.len() > 10 { "・ほか" } else { "" };
        say!("フォント {font} で置けない字 {} 種（{}{more}）は飛ばします", to.skipped.len(), list.join("・"));
    }
    to.seq.truncate(n);
    Ok(to)
}

/// 見える字のマス（GDR-IO-026）: 空白でなく、SVG に書く色が地の色と違う
fn visible_cells(painted: &[Option<Shape>], ground: [f64; 3]) -> Vec<bool> {
    painted.iter().map(|b| b.is_some_and(|b| rgb(b.color) != rgb(ground))).collect()
}

/// 格子の字をテキストに書く（GDR-IO-026）。格子がない（--video の最後のコマの粒度が 0。GDR-IO-027）なら空のテキスト
fn write_grid_text(path: &str, grid: Option<(&dgrid::Layout, &[u8], &[bool])>, dg: &digit::Digits) -> Result<(), String> {
    let (txt, rows) = match grid {
        Some((lay, ds, vis)) => (dgrid::text(lay, ds, &dg.glyphs.chars, vis, dg.glyphs.wide), lay.rows),
        None => (String::new(), 0),
    };
    std::fs::write(path, txt).map_err(|e| format!("{path}: {e}"))?;
    say!("テキスト → {path}（{rows} 行）");
    Ok(())
}

/// 数字の格子の字の選び方: auto は、文字の格子なら合う字（delta。GDR-FIT-019）、ほかは 1 枚の絵は誤差拡散・動画は表のディザ
fn grid_pick(ds: &opts::Set, dg: &digit::Digits, video: bool) -> dgrid::Pick {
    if ds.str("grid-pick") == "auto" && dg.glyphs.cell { dgrid::Pick::Delta } else { dgrid::Pick::parse(ds.str("grid-pick"), video) }
}

/// 数字の格子の割り付け（GDR-FIT-018）。いちばん細かい格子の字が --digit-min より小さければ誤り（足りる -s を書く）
fn grid_layout(cm: &Common, dg: &digit::Digits, w: usize, h: usize, cols: usize) -> Result<dgrid::Layout, String> {
    let ds = &cm.o.digit_set;
    let hw = dg.set.iter().map(|&d| dg.glyphs.g[d as usize].hw).fold(0.0, f64::max);
    let lay = dgrid::Layout::new(w, h, cols, ds.num("grid-gap"), hw);
    let min = (ds.num("min") * 10.0).ceil() / 10.0;
    if lay.s < min {
        let need = (cm.size * min / lay.s).ceil();
        return Err(format!("数字の格子の字が小さすぎます（字の大きさ {} < --digit-min {min}）。列を減らすか -s を {need} 以上にしてください", lay.s));
    }
    Ok(lay)
}

/// 数字の格子（GDR-FIT-018）の検査: 列の数・付けたオプションの組み合わせ
fn digit_grid_check(o: &Opt) -> Result<(), String> {
    let ds = &o.digit_set;
    let g = ds.num("grid");
    if !(g == 0.0 || g.fract() == 0.0 && (2.0..=512.0).contains(&g)) {
        return Err(format!("--digit-grid は 0 か 2〜512 の整数です: {g}"));
    }
    if g == 0.0 {
        for k in ["grid-gap", "grid-pick", "grid-norm", "grid-min", "grid-hold"] {
            if ds.is_given(k) {
                return Err(format!("--digit-{k} は --digit-grid と一緒に使います"));
            }
        }
        return Ok(());
    }
    for k in ["grid-min", "grid-hold"] {
        if ds.is_given(k) && o.video_out.is_none() {
            return Err(format!("--digit-{k} は --video と一緒に使います"));
        }
    }
    if ds.num("grid-min").fract() != 0.0 {
        return Err("--digit-grid-min は整数です".into());
    }
    if o.video_out.is_some() && ds.num("grid-min") > g {
        return Err("--digit-grid-min が --digit-grid より大きいです".into());
    }
    // 数字の格子で意味がなくなるもの・一緒に使えないもの
    let bad = [
        ("-n", o.set.shapes),
        ("-k", o.set.searches),
        ("--batch", o.set.batch),
        ("--pow", o.set.pow),
        ("--seed", o.set.seed),
        ("--digit-tilt", ds.is_given("tilt")),
        ("--video-renew", o.grain_set.is_given("renew")),
        ("--video-renew-band", o.grain_set.is_given("renew-band")),
        ("--movie", o.movie.is_some()),
        ("--quiz", o.quiz.is_some()),
        ("-e", o.every.is_some()),
        ("--region", o.region.is_some()),
        ("--holes", o.holes.is_some()),
    ];
    if let Some((k, _)) = bad.iter().find(|b| b.1) {
        return Err(format!("数字の格子（--digit-grid）は {k} と一緒に使えません"));
    }
    Ok(())
}

/// 層を 1 つ描く
fn draw(cm: &Common, work: &Work, ly: &Layer, started: std::time::Instant) -> Result<Drawn, String> {
    let (w, h, k) = (work.w, work.h, work.k);
    let read = |p: &Option<String>| p.as_deref().map(|f| Area::read(f, work.ow, work.oh)).transpose();
    let (region, holes) = (read(&ly.region)?, read(&ly.holes)?);
    // 範囲と穴は元の絵の座標。評価の画素の中心で判定する
    let at = |i: usize| (((i % w) as f64 + 0.5) / k, ((i / w) as f64 + 0.5) / k);
    // 範囲 かつ 不透明（GDR-IO-008）
    let m: Vec<bool> = (0..w * h).map(|i| region.as_ref().is_none_or(|a| a.contains(at(i).0, at(i).1)) && work.opaque.as_ref().is_none_or(|o| o[i])).collect();
    let hole0: Vec<bool> = (0..w * h).map(|i| holes.as_ref().is_some_and(|a| a.contains(at(i).0, at(i).1))).collect();
    let hole = mask::dilate(&hole0, w, h, (ly.grow * k).round() as i64);

    // 下地の色は、範囲の中で穴を除いた平均
    let (mut avg, mut cnt) = ([0.0; 3], 0.0);
    for i in 0..w * h {
        if m[i] && !hole[i] {
            for c in 0..3 {
                avg[c] += work.px[i * 3 + c];
            }
            cnt += 1.0;
        }
    }
    if cnt == 0.0 {
        return Err(format!("{}描く範囲に画素がありません（範囲と穴を確かめてください）", if ly.name.is_empty() { String::new() } else { format!("層 {}: ", ly.name) }));
    }
    avg = avg.map(|v| v / cnt);
    let mut px = work.px.clone();
    mask::fill_holes(&mut px, &hole, &m, w, h, ly.fill, avg);
    // 広げた帯（穴の外）は元の色に戻す。広げるのは、埋める色を輪郭の線から取らないためで、帯そのものは手前の層に隠れない
    for i in 0..w * h {
        if hole[i] && !hole0[i] {
            px[i * 3..i * 3 + 3].copy_from_slice(&work.px[i * 3..i * 3 + 3]);
        }
    }

    let clip = match &region {
        None => String::new(),
        Some(Area::Polys(ps)) => ps
            .iter()
            .map(|p| format!(r#"<polygon points="{}"/>"#, p.iter().map(|(x, y)| format!("{},{}", num1(x * k), num1(y * k))).collect::<Vec<_>>().join(" ")))
            .collect(),
        Some(Area::Bits { .. }) => format!(r#"<path d="{}"/>"#, mask::runs_path(&m, w, h)),
    };

    let o = cm.o;
    // 開始時の下地の絵（GDR-FIT-025）: 読めない画像・動画で長い探索を無駄にしないよう、探索の前に読む
    let gpic = ground::load(&ground::parse(&o.ground), o.ground_set.str("at"))?;
    let mut d_palette = String::new();
    // パレット（GDR-FIT-007）: 指定の色か、穴を埋めた後の絵の描いてよい画素から選んだ色。下地もパレットの色
    let pal: Vec<[f64; 3]> = match (&ly.palette, ly.colors) {
        (Some(p), _) => p.clone(),
        (None, Some(n)) => {
            let p = palette::kmeans(&px, &m, w, h, n, o.seed);
            if p.len() < n {
                say!("絵の色が少ないので、パレットは {} 色です", p.len());
            }
            p
        }
        _ => Vec::new(),
    };
    if !pal.is_empty() {
        avg = palette::nearest(&pal, &avg);
    }
    // 作風の下地の色（GDR-FIT-013。白い紙など）
    if let Some(b) = o.style.and_then(|st| st.base) {
        avg = b.map(|v| v as f64);
    }
    // 開始時の下地の色（GDR-FIT-025）: パレット・作風の下地の色より優先する（パレットに入っていなくてよい）
    if let ground::Src::Color(c) = ground::parse(&o.ground) {
        avg = c;
    }
    if !pal.is_empty() {
        say!("{}パレット: {}", if ly.name.is_empty() { String::new() } else { format!("層 {}: ", ly.name) }, palette::label(&pal));
        d_palette = palette::label(&pal);
    }
    let min_r = o.min_r.unwrap_or(if pal.is_empty() { fit::MIN_R } else { PALETTE_MIN_R });
    let min_h = if o.min_r.is_none() && pal.is_empty() { fit::MIN_H } else { 2.0 * min_r };
    let (cap, circle) = o.style.map(|st| (st.cap.map(|c| c * cm.size).unwrap_or(f64::INFINITY), st.circle)).unwrap_or((f64::INFINITY, false));
    let grid = o.style.and_then(|st| st.grid).map_or(0.0, |c| prep::cell(w, h, c) as f64);
    let t = Target { w, h, px, mask: m, params: Params { alpha: o.alpha, kinds: ly.kinds, min_r, min_h, elong: o.elong, cap, circle, grid, digit_min: (o.digit_set.num("min") * 10.0).ceil() / 10.0, tilt: o.digit_set.num("tilt").to_radians(), ..Params::default() }, palette: pal, digit: cm.digit.clone() };
    let mut cur: Vec<f64> = (0..w * h * 3).map(|i| avg[i % 3]).collect();
    // 透明のある絵: 動画のコマでは透明を表せないので、透明な所は白にする（図形は不透明な所だけに置く。GDR-IO-008）
    if let Some(op) = &work.opaque {
        for i in (0..w * h).filter(|&i| !op[i]) {
            cur[i * 3..i * 3 + 3].copy_from_slice(&[255.0; 3]);
        }
    }
    // 下地を残す形（GDR-FIT-025）: 探索の始めの絵を、画面に合わせた下地の描く場所の部分にする（透明な所・範囲の外も下地のまま）
    let mut d_ground = None;
    if let Some(pic) = gpic.as_ref().filter(|_| !ground_fades(o)) {
        let ((sw, sh), r) = ground_frame(o, w, h);
        let scr = ground::place(pic, sw, sh, ground::Fit::parse(o.ground_set.str("fit")));
        cur = ground::over(&ground::crop(&scr, sw, sh, r, w, h), avg);
        let bytes: Vec<u8> = cur.iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect();
        let name = std::path::Path::new(&o.ground).file_name().map_or(o.ground.clone(), |f| f.to_string_lossy().into_owned());
        let mut meta = format!(" ground={name}");
        if matches!(ground::parse(&o.ground), ground::Src::Video(_)) {
            write!(meta, " ground-at={}", o.ground_set.str("at")).unwrap();
        }
        write!(meta, " ground-fit={} ground-screen={sw}x{sh} ground-rect={},{},{},{}", o.ground_set.str("fit"), num1(r.0), num1(r.1), num1(r.2), num1(r.3)).unwrap();
        say!("下地: {} の{}（{sw}×{sh} に {}）を残し、その上に描きます（SVG・--movie・--quiz にも入ります）", o.ground, if matches!(ground::parse(&o.ground), ground::Src::Video(_)) { "コマ" } else { "絵" }, o.ground_set.str("fit"));
        d_ground = Some((ground::base64(&ground::bmp(&bytes, w, h)), meta));
    }
    let plan = Plan { shapes: ly.n, searches: cm.searches, threads: o.threads, seed: o.seed, max_r0: cm.size / 3.0, pow: o.pow, batch: cm.batch };
    let mut d = Drawn { name: ly.name.clone(), depth: ly.depth, avg, ground: None, clip, shapes: String::new(), count: 0, by_kind: [0; 4], discarded: 0, rmse: 0.0, movie: None, quiz: None, palette: d_palette, canvas: None, placed: Vec::new() };
    d.ground = d_ground;
    let every = o.every.unwrap_or(ly.n).max(1);
    // 動画の画面（GDR-IO-006）
    let screen = movie::Screen::new(w, h, o.aspect);
    // 動画: コマは Swift の層で MP4 に書く（GDR-IO-003・GDR-IO-013）
    let mut mv = match &o.movie {
        None => None,
        Some(mp4) => Some(movie::Movie::start(movie::open(mp4), &cur, screen, ly.n).map_err(|e| format!("動画: {e}"))?),
    };
    // クイズ: 文字の絵を先に作り（失敗を早く知る）、置いた図形の並びを持つ（GDR-IO-005）
    let quiz_texts = match &o.quiz {
        None => None,
        Some(_) => {
            Some(quiz::Texts::render(&o.title.as_deref().unwrap_or(quiz::DEFAULT_TITLE).split('|').map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("　"), o.answer.as_deref(), o.quiz_words.as_ref().unwrap_or(&quiz::DEFAULT_WORDS.map(String::from)), &screen)?)
        }
    };
    let base = cur.clone();
    let mut placed: Vec<Shape> = Vec::new();
    let gcols = o.digit_set.num("grid") as usize;
    let st = if gcols > 0
        && let Some(dg) = &t.digit
    {
        // 数字の格子（GDR-FIT-018）: 探さずに 1 マスに 1 字
        let ds = &o.digit_set;
        let lay = grid_layout(cm, dg, w, h, gcols)?;
        let order = dgrid::by_ink(&dg.set, |d| dg.glyphs.ink(d as usize));
        let seq = (!dg.order.is_free()).then_some(dg.order.seq.as_slice());
        let (digits, _) = dgrid::choose(&t, &cur, &lay, &order, seq, grid_pick(ds, dg, false), ds.str("grid-norm") == "rank", avg, o.threads);
        // 文字の格子は空白のマスに図形を作らないので、置いた字の数で確かめる（GDR-FIT-019）
        if o.parts.is_some() && !dg.glyphs.cell && lay.len() > parts::MAX_SHAPES {
            let hw = dg.set.iter().map(|&d| dg.glyphs.g[d as usize].hw).fold(0.0, f64::max);
            let fit = dgrid::max_cols(w, h, ds.num("grid-gap"), hw, parts::MAX_SHAPES).map_or(String::new(), |(c, n)| format!("。この絵なら --digit-grid {c}（{n} マス）まで"));
            return Err(format!("--parts は図形 {} 枚までです（数字の格子が {} マス{fit}。GDR-ANIM-039）", parts::MAX_SHAPES, lay.len()));
        }
        let painted = dgrid::paint(&t, &cur, &lay, &digits, o.threads);
        let n_put = painted.iter().flatten().count();
        if o.parts.is_some() && n_put > parts::MAX_SHAPES {
            return Err(format!("--parts は図形 {} 枚までです（文字の格子に置いた字が {n_put}。列を減らしてください。GDR-FIT-019）", parts::MAX_SHAPES));
        }
        if o.parts.is_some() && n_put == 0 {
            return Err("文字の格子に置いた字がないので、部品箱の動画を作れません".into());
        }
        let id = dg.glyphs.id();
        for b in painted.iter().flatten() {
            if o.parts.is_some() {
                placed.push(*b);
            }
            t.apply(&mut cur, b);
            d.shapes.push_str(&shape_svg_id(b, id));
            d.count += 1;
        }
        // テキストに書き出す（GDR-IO-026）
        if ds.is_given("text") {
            write_grid_text(ds.str("text"), Some((&lay, &digits, &visible_cells(&painted, avg))), dg)?;
        }
        if dg.glyphs.cell {
            say!("文字の格子: {} 列 × {} 行（{} マス・置いた字 {n_put}・字の大きさ {}）", lay.cols, lay.rows, lay.len(), lay.s);
        } else {
            say!("数字の格子: {} 列 × {} 行（{} マス・字の大きさ {}）", lay.cols, lay.rows, lay.len(), lay.s);
        }
        fit::Stats::default()
    } else {
        let gid = cm.digit.as_ref().map_or("kd", |dg| dg.glyphs.id());
        t.run(&mut cur, &plan, |n, best, now| {
        if let Some(m) = mv.as_mut() {
            m.step(n, now).map_err(|e| format!("動画: {e}"))?;
        }
        if let Some(b) = best
            && (quiz_texts.is_some() || o.morph.is_some() || o.parts.is_some() || o.effect.is_some())
        {
            placed.push(*b);
        }
        if let Some(b) = best {
            d.shapes.push_str(&shape_svg_id(b, gid));
            d.count += 1;
            d.by_kind[match b.e.kind() {
                Kind::Ellipse => 0,
                Kind::Triangle => 1,
                Kind::Rect => 2,
                // 数字はほかの種類と並べない（GDR-FIT-016）。図形で補うときだけ内訳を出す（GDR-FIT-021）
                Kind::Digit => 3,
            }] += 1;
        }
        if o.every.is_some() && n % every == 0 && n != ly.n {
            let name = step_name(&o.output, n);
            write_file(&name, &svg(cm, work, &[(ly, &d)]))?;
            say!("{n}/{} 枚目 図形 {} → {name}（{:.1} 秒）", ly.n, d.count, started.elapsed().as_secs_f64());
        }
        Ok(())
    })?
    };
    d.discarded = st.discarded;
    d.rmse = t.rmse(&cur);
    if let Some(n) = st.stopped {
        // 止めた（GDR-FIT-010）: 動画は完成の絵で残りのコマを埋める
        say!(
            "{}評価の RMSE が {} 以下・差がどこでも {} 階調以下になったので、{n}/{} 枚目で止めました",
            if ly.name.is_empty() { String::new() } else { format!("層 {}: ", ly.name) },
            fit::STOP_RMSE,
            fit::STOP_DIFF,
            ly.n
        );
        if let Some(m) = mv.as_mut() {
            m.step(ly.n, &cur).map_err(|e| format!("動画: {e}"))?;
        }
    }
    if o.morph.is_some() {
        d.placed = placed.clone();
    }
    if o.camera.is_some() || o.anim.is_some() {
        d.canvas = Some((cur.clone(), t.mask.clone()));
    }
    if let Some(m) = mv {
        let res = m.finish().map_err(|e| format!("動画: {e}"));
        d.movie = Some(res);
    }
    if let (Some(texts), Some(mp4)) = (&quiz_texts, &o.quiz) {
        // 透明のある絵: 透明な所は写真の代わりに描き終えた絵の色にする（切り替えで色が飛ばない。GDR-IO-008）
        let mut photo = work.orig.clone().unwrap_or_else(|| work.px.clone());
        if let Some(op) = &work.opaque {
            for i in (0..w * h).filter(|&i| !op[i]) {
                photo[i * 3..i * 3 + 3].copy_from_slice(&cur[i * 3..i * 3 + 3]);
            }
        }
        // 線画から始める（GDR-ANIM-003）: sketch の組で線の図形をもう 1 回描く（加工の前の写真から。範囲は同じ）
        let lines = if o.quiz_lines {
            let sk = STYLES.iter().find(|st| st.name == "sketch").unwrap();
            let mut lp = work.orig.clone().unwrap_or_else(|| work.px.clone());
            prep::apply(&mut lp, w, h, sk.prep);
            let pal = palette::parse(sk.palette.unwrap())?;
            let paper: Vec<f64> = (0..w * h * 3).map(|i| sk.base.unwrap()[i % 3] as f64).collect();
            let lt = Target { w, h, px: lp, mask: t.mask.clone(), params: Params { alpha: sk.alpha, kinds: Kinds::parse(sk.kinds)?, min_r: sk.min_r.unwrap(), min_h: 2.0 * sk.min_r.unwrap(), elong: sk.elong.unwrap(), ..Params::default() }, palette: pal, digit: None };
            let lv = &LEVELS[o.quality];
            let lplan = Plan { shapes: (sk.n * lv.num / lv.den).max(1), ..plan };
            let mut lcur = paper.clone();
            let mut lshapes: Vec<Shape> = Vec::new();
            lt.run(&mut lcur, &lplan, |_, b, _| {
                if let Some(b) = b {
                    lshapes.push(*b);
                }
                Ok(())
            })?;
            say!("クイズの線: 図形 {}", lshapes.len());
            Some((lt, lshapes, paper))
        } else {
            None
        };
        let inp = quiz::Input {
            t: &t,
            shapes: &placed,
            base: &base,
            photo: &photo,
            w,
            h,
            seed: o.seed,
            scr: screen,
            lines: lines.as_ref().map(|(lt, ls, p)| quiz::Lines { t: lt, shapes: ls, base: p, color: quiz::color_frames(o.quiz_color_len.unwrap_or(1.0)) }),
        };
        let res = quiz::write(&inp, texts, movie::open(mp4)).map_err(|e| format!("クイズ: {e}"));
        d.quiz = Some(res);
    }
    if let Some(mp4) = &o.parts {
        // 部品箱の動画（GDR-ANIM-005・006）
        if o.answer.is_some() && o.quiz.is_none() && o.parts_quiz {
            eprintln!("--answer は部品箱の動画では使いません（最後は文字なしで写真を画面いっぱいに見せます。GDR-ANIM-011）");
        }
        if hides_last_text(o) {
            eprintln!("--parts-texts の 7 つ目（完成形）は --parts-quiz では出しません（最後は文字なしで写真を画面いっぱいに見せます。GDR-ANIM-016）");
        }
        let texts = o.parts_texts.as_ref().map(|t| {
            let v: Vec<String> = if t == "quiz" {
                parts::QUIZ_TEXTS.iter().map(|s| s.to_string()).chain(std::iter::once(o.answer.clone().unwrap_or_default())).collect()
            } else {
                t.split(',').map(|s| s.trim().to_string()).collect()
            };
            std::array::from_fn(|i| v[i].clone())
        });
        let photo = work.orig.clone().unwrap_or_else(|| work.px.clone());
        if o.parts_shot {
            // 撃ち込む UI（箱なし。照準を合わせて部品を撃ち込む。GDR-FIT-016 の追記）
            let inp = parts::Input { shapes: &placed, alpha: t.params.alpha, base: avg, photo: &photo, mask: &t.mask, w, h, texts: None, pause: 0.0, avalanche: false, landscape: o.aspect == Some((16, 9)), full_finale: false, hi: None, reverse: false, burst: false, hype: None, extra: 0.0, finale_text: if o.finale_cta || !o.finale_texts.is_empty() { Some(finale::FinaleText::from(&finale_rows(o), &o.finale_set)?) } else { None }, title: None, digit: t.digit.clone(), script: None, ground: ground_of(o, &gpic, &t, avg)? };
            let scenes = parts::shot::write(&inp, &o.shot_set, movie::open_with_audio(mp4, audio_fn(o, &[], &placed, w, h)))?.1;
            let table: String = scenes.iter().map(|s| format!("{:.1}\t{:.1}\t{}\n", s.start, s.end, s.name)).collect();
            let txt = iocheck::sidecar(mp4, ".txt");
            write_file(&txt, &format!("始まり（秒）\t終わり（秒）\t場面\n{table}"))?;
            say!("→ {mp4}（部品箱の動画・撃ち込む UI。{:.1} 秒）・{txt}（区切りの時刻）", scenes.last().map_or(0.0, |s| s.end));
        } else if o.parts_stream {
            // ストリーム UI（箱なし。数字の図形のほか、楕円・三角形・長方形も。GDR-FIT-016 の追記）
            let inp = parts::Input { shapes: &placed, alpha: t.params.alpha, base: avg, photo: &photo, mask: &t.mask, w, h, texts: None, pause: 0.0, avalanche: false, landscape: o.aspect == Some((16, 9)), full_finale: false, hi: None, reverse: false, burst: false, hype: None, extra: 0.0, finale_text: if o.finale_cta || !o.finale_texts.is_empty() { Some(finale::FinaleText::from(&finale_rows(o), &o.finale_set)?) } else { None }, title: None, digit: t.digit.clone(), script: script_lines(o)?, ground: ground_of(o, &gpic, &t, avg)? };
            let scenes = parts::stream::write(&inp, &o.stream_set, movie::open_with_audio(mp4, audio_fn(o, &[], &placed, w, h)))?.1;
            let table: String = scenes.iter().map(|s| format!("{:.1}\t{:.1}\t{}\n", s.start, s.end, s.name)).collect();
            let txt = iocheck::sidecar(mp4, ".txt");
            write_file(&txt, &format!("始まり（秒）\t終わり（秒）\t場面\n{table}"))?;
            say!("→ {mp4}（部品箱の動画・ストリーム UI。{:.1} 秒）・{txt}（区切りの時刻）", scenes.last().map_or(0.0, |s| s.end));
        } else {
        // 合図（GDR-ANIM-029）は描く前に決まる（効果音・ジングルが使う）。逆向きの型にはない
        let q = if o.parts_reverse { Vec::new() } else { parts::cues(&placed, w, h, o.parts_pause, o.parts_avalanche, o.parts_quiz, &parts::CueCfg::from(&o.cue_set)) };
        // ジングルを鳴り終わるまで見せるときの、完成形に足す秒（GDR-IO-019）
        let grp = parts::groups(&placed, w, h);
        let len0 = if o.parts_reverse { parts::frames_rev(&grp, o.parts_pause, o.parts_avalanche) } else { parts::frames(&grp, o.parts_pause, o.parts_avalanche) } as f64 / 30.0;
        let mut extra = jingle_extra(o, &q, len0)?;
        // 完成形の文字を読む時間まで延ばす（GDR-ANIM-030。ジングルの分と大きいほう）
        if o.finale_cta || !o.finale_texts.is_empty() {
            let ft = finale::FinaleText::from(&finale_rows(o), &o.finale_set)?;
            if ft.read > 0.0
                && let Some(tf) = q.iter().find(|c| c.kind == parts::CueKind::Finale).map(|c| c.t)
            {
                let over = tf + ft.need() - len0;
                if over > extra + 1e-9 {
                    extra = (over * 30.0).ceil() / 30.0;
                }
            }
        }
        let inp = parts::Input { shapes: &placed, alpha: t.params.alpha, base: avg, photo: &photo, mask: &t.mask, w, h, texts, pause: o.parts_pause, avalanche: o.parts_avalanche, landscape: o.aspect == Some((16, 9)), full_finale: o.parts_quiz, hi: work.hi.as_ref().map(|(hw, hh, px)| (&px[..], *hw, *hh)), reverse: o.parts_reverse, burst: o.parts_burst.unwrap_or(true), hype: o.hype.then(|| hype::Hype::from(&o.hype_set)), extra, finale_text: if o.finale_cta || !o.finale_texts.is_empty() { Some(finale::FinaleText::from(&finale_rows(o), &o.finale_set)?) } else { None }, title: if o.parts_reverse { None } else { o.title.as_ref().map(|t| match t.split_once('|') { Some((a, b)) => (a.trim().to_string(), Some(b.trim().to_string())), None => (t.trim().to_string(), None) }) }, digit: t.digit.clone(), script: script_lines(o)?, ground: ground_of(o, &gpic, &t, avg)? };
        // 印の桁のスロー（GDR-FIT-016 の追記）: 合図の時刻も動画の時刻にずらす
        let mut q = q;
        if let Some(st) = parts::stretch(&inp)? {
            for c in &mut q {
                c.t = st.to_video(c.t);
            }
        }
        let scenes = parts::write(&inp, movie::open_with_audio(mp4, audio_fn(o, &q, &placed, w, h)))?.1;
        if inp.extra > 0.0 {
            say!("完成形を {:.2} 秒延ばしました（ジングルを鳴り終わるまで・完成形の文字を読む時間まで。--parts-jingle-extend・--parts-finale-text-read）", inp.extra);
        }
        let table: String = scenes.iter().map(|s| format!("{:.1}\t{:.1}\t{}\n", s.start, s.end, s.name)).collect();
        let txt = iocheck::sidecar(mp4, ".txt");
        write_file(&txt, &format!("始まり（秒）\t終わり（秒）\t場面\n{table}"))?;
        say!("→ {mp4}（部品箱の動画。{:.1} 秒）・{txt}（区切りの時刻）", scenes.last().map_or(0.0, |s| s.end));
        // 合図の表（GDR-ANIM-029）。逆向きの型では書かない
        if !o.parts_reverse && !o.no_cues {
            let path = o.cues.clone().unwrap_or_else(|| iocheck::sidecar(mp4, ".cues.txt"));
            write_file(&path, &parts::cue_table(&q, o.cue_set.num("digits").round() as usize))?;
            say!("→ {path}（合図の表。{} 行）", q.len());
        }
        }
    }
    // 組み上がる 2 枚目があるときは、2 枚目も描いてから run で書く（GDR-ANIM-045）
    if let Some(mp4) = &o.effect
        && o.hole_set.str("to").trim().is_empty()
    {
        write_effect(o, mp4, &work, &placed, &t, avg, None)?;
    }
    if o.effect.is_some() && !o.hole_set.str("to").trim().is_empty() {
        d.placed = placed.clone();
    }
    Ok(d)
}

/// エフェクトの動画を書く（GDR-ANIM-017）。種を選び、背景の写真を画面の長い辺 1920 までの大きさにして、写しを動かす
/// 砂で絵が流れる既定の速さ（絵の幅の割合毎秒。GDR-ANIM-023）
const SLIDE_SPEED: f64 = 0.09;

/// 崩す族の写真を長い辺 1280 で（元の解像度があればそこから。砂・野火）: 幅・高さ・評価の大きさからの倍率・画素
fn hi_photo(work: &Work, photo: &[f64]) -> (usize, usize, f64, Vec<f64>) {
    let (w, h) = (work.w, work.h);
    let ks = 1280.0 / w.max(h) as f64;
    let (iw, ih) = (((w as f64 * ks).round() as usize).max(1), ((h as f64 * ks).round() as usize).max(1));
    let (sw, sh, src): (usize, usize, &[f64]) = match &work.hi {
        Some((hw, hh, px)) => (*hw, *hh, &px[..]),
        None => (w, h, photo),
    };
    let img = if (iw, ih) == (sw, sh) { src.to_vec() } else { movie::resample(src, sw, sh, iw, ih) };
    (iw, ih, ks, img)
}

/// 絵を、縦横比 w:h に真ん中で切り抜き、w×h へ伸び縮みさせる（透明な所は白。--effect-under。GDR-ANIM-031 の追記）
fn cover(src: &bmp::Image, w: usize, h: usize) -> Vec<f64> {
    let (sw, sh) = (src.w as f64, src.h as f64);
    let (cw, ch) = if sw / sh > w as f64 / h as f64 { ((sh * w as f64 / h as f64).round() as usize, src.h) } else { (src.w, (sw * h as f64 / w as f64).round() as usize) };
    let (cw, ch) = (cw.clamp(1, src.w), ch.clamp(1, src.h));
    let (x0, y0) = ((src.w - cw) / 2, (src.h - ch) / 2);
    let mut px = Vec::with_capacity(cw * ch * 3);
    for y in y0..y0 + ch {
        for x in x0..x0 + cw {
            let i = y * src.w + x;
            px.extend(if src.opaque.as_ref().is_some_and(|o| !o[i]) { [255.0; 3] } else { src.px[i] });
        }
    }
    if (cw, ch) == (w, h) { px } else { movie::resample(&px, cw, ch, w, h) }
}

/// 動画の start 秒のコマを、向きを直した元の大きさの絵にする（動画の入力で描く絵。GDR-ANIM-036）
fn video_poster(path: &str, start: f64) -> Result<bmp::Image, String> {
    let info = platform::video_info(path)?;
    let (w, h) = if info.rot % 180 == 90 { (info.h, info.w) } else { (info.w, info.h) };
    let g = effect::video::Geom::new(&info, w, h);
    let mut r = platform::VideoReader::open(path, start, g.rw, g.rh)?;
    let mut b = vec![0u8; g.rw * g.rh * 3];
    r.next(&mut b)?.ok_or_else(|| format!("{path}: {start} 秒のコマがありません"))?;
    let px = g.fit(&b).as_chunks::<3>().0.iter().map(|c| c.map(|v| v as f64)).collect();
    Ok(bmp::Image { w, h, px, opaque: None })
}

/// 層 k の動画の層（読める動画なら Video・そうでなければ空の Image）。reveal は層が見え始める時刻（GDR-ANIM-036）
fn video_layer(o: &Opt, k: usize, path: &str, iw: usize, ih: usize, reveal: f64, need: (f64, f64)) -> Result<effect::video::Layer, String> {
    if !effect::video::is_video(path) {
        return Ok(effect::video::Layer::Still);
    }
    let info = platform::video_info(path)?;
    Ok(effect::video::Feed::video(path, &info, iw, ih, effect::video::Timing::of(&o.video_set, k, reveal), need))
}

/// 動画の層の音（`--effect-video-audio`。GDR-ANIM-036）: none なら None。数は層の 1 つ・follow は燃え継ぐのに合わせて層から層へ。
/// 層の時刻の決め方（start・from・end）は絵と同じ。形式と抑えは曲（GDR-IO-017）と同じ固定の値
/// 差し込む音（GDR-IO-024）があれば足してから、リミッターを 1 度だけ掛ける。どちらもなければ None
fn video_audio<'a>(o: &'a Opt, plan: &[(f64, f64)], paths: &[String], burns: &'a [effect::fire_sound::StageBurn], fire: Option<effect::fire_sound::SeCfg>) -> Option<movie::AudioFn<'a>> {
    let mode = o.video_set.str("audio").to_string();
    let se = effect::fire_sound::parse_se(o.fire_set.str("se")).unwrap_or_default();
    if mode == "none" && se.is_empty() {
        return None;
    }
    let (plan, paths) = (plan.to_vec(), paths.to_vec());
    Some(Box::new(move |frames: usize| {
        let fmt = audio::Fmt { rate: 48000, ch: 2 };
        let secs = frames as f64 / effect::FPS;
        let total = fmt.frames(secs);
        let sine = o.video_set.str("audio-curve") == "sine";
        let vols = o.video_set.nums("volume");
        let mut mix = vec![0f32; total * fmt.ch];
        for (j, path) in paths.iter().enumerate().filter(|_| mode != "none") {
            let chosen = mode == "follow" || mode.parse::<usize>().ok() == Some(j);
            if !chosen || !effect::video::is_video(path) {
                continue;
            }
            let info = platform::video_info(path)?;
            if !info.audio {
                continue;
            }
            let tm = effect::video::Timing::of(&o.video_set, j, if j == 0 { 0.0 } else { plan[j - 1].0 });
            let m = audio::Music {
                start: tm.start,
                volume: vols[j.min(vols.len() - 1)],
                fade_in: 0.0,
                fade_out: 0.0,
                fade_sine: sine,
                delay: tm.begin,
                looped: tm.looped,
                loop_end: None,
                xfade: o.video_set.num("audio-xfade"),
                xfade_sine: sine,
            };
            let (st, len) = audio::read_range(&m, info.dur, (secs - tm.begin).max(0.0));
            let src = platform::audio_read(path, st, len, fmt.rate, fmt.ch)?;
            let (mut tr, _) = audio::music_track(&src, fmt, &m, total);
            if mode == "follow" {
                for (k, fr) in tr.chunks_exact_mut(fmt.ch).enumerate() {
                    let w = effect::video::follow_weight(j, k as f64 / fmt.rate as f64, &plan, sine) as f32;
                    fr.iter_mut().for_each(|v| *v *= w);
                }
            }
            audio::mix_into(&mut mix, &tr);
        }
        // 頭と終わりのフェード（書き出し全体に）
        let (fi, fo) = (fmt.frames(o.video_set.num("audio-fade-in")), fmt.frames(o.video_set.num("audio-fade-out")));
        for (k, fr) in mix.chunks_exact_mut(fmt.ch).enumerate() {
            let mut g = 1.0;
            if fi > 0 && k < fi {
                g *= audio::rise(k as f64 / fi as f64, sine);
            }
            let rest = total - k;
            if fo > 0 && rest <= fo {
                g *= audio::rise((rest - 1) as f64 / fo as f64, sine);
            }
            fr.iter_mut().for_each(|v| *v *= g as f32);
        }
        // 差し込む音（フェードは自分の音だけ。足してから抑える）
        if let Some(c) = fire.filter(|_| !se.is_empty()) {
            let mut sounds = Vec::new();
            for f in &se {
                let dur = platform::audio_duration(&f.path)?;
                sounds.push(effect::fire_sound::SeSound { kind: f.kind, gain: f.gain, pcm: platform::audio_read(&f.path, 0.0, dur, fmt.rate, fmt.ch)? });
            }
            audio::mix_into(&mut mix, &effect::fire_sound::place(burns, &sounds, &c, fmt.rate, total));
        }
        audio::limit(&mut mix, fmt, audio::Limiter::Lookahead { limit: 0.9, look: 0.005, release: 0.2 });
        Ok((fmt, 192_000, mix))
    }))
}

/// 野火の段の数（GDR-ANIM-032）: 下の絵の枚数（最後も燃やすなら + 1）。下の絵がなければ 1
fn fire_stages(o: &Opt, fp: &effect::FireParams) -> usize {
    if o.effect_under.is_empty() { 1 } else { o.effect_under.len() + fp.burn_last as usize }
}

/// 描いた絵を 1280 の大きさで描き直す（図形を ks 倍。砂・野火）
fn drawn_hi(placed: &[Shape], t: &Target, avg: [f64; 3], iw: usize, ih: usize, ks: f64) -> Vec<f64> {
    let tt = fit::Target { w: iw, h: ih, px: Vec::new(), mask: vec![true; iw * ih], params: t.params.clone(), palette: Vec::new(), digit: t.digit.clone() };
    let mut full: Vec<f64> = (0..iw * ih * 3).map(|i| avg[i % 3]).collect();
    for s in placed {
        tt.apply_alpha(&mut full, &effect::scaled(s, ks), tt.params.alpha);
    }
    full
}

/// second は組み上がる 2 枚目（図形・写真・地の色。blackhole-move。GDR-ANIM-045）
fn write_effect(o: &Opt, mp4: &str, work: &Work, placed: &[Shape], t: &Target, avg: [f64; 3], second: Option<(&[Shape], &[f64], [f64; 3])>) -> Result<(), String> {
    let (w, h, k) = (work.w, work.h, work.k);
    let name = o.effect_type.as_deref().unwrap_or("sakura");
    let inf = effect::info(name).ok_or("--effect-type が分かりません")?;
    let photo0 = || {
        let mut p = work.orig.clone().unwrap_or_else(|| work.px.clone());
        if let Some(op) = &work.opaque {
            for i in (0..w * h).filter(|&i| !op[i]) {
                p[i * 3..i * 3 + 3].copy_from_slice(&[255.0; 3]);
            }
        }
        p
    };
    // 崩す族: 評価の大きさで、描いた図形を全部使う（GDR-ANIM-020）
    if inf.family == effect::Family::Sweep {
        let photo = photo0();
        let opts = effect::Opts { wind: 180.0, amount: 1.0, len: o.effect_len.unwrap_or(effect::hole::default_len(name)), seed: o.seed, dim: 0.0 };
        let (scr, pl, region) = effect::sweep_place(w, h, o.aspect);
        let base = scr.render(&photo);
        // 野火（GDR-ANIM-031）: 写真に 1 点から火が付いて燃え広がり、描いた絵（wildfire）か焼け野原（wildfire-away）が現れる。長い辺 1280 で描く
        if name.starts_with("wildfire") {
            let mut fp = effect::FireParams::from(&o.fire_set);
            let wind = o.effect_wind.unwrap_or(90.0);
            let n = fire_stages(o, &fp);
            let (plan, len) = fp.plan(n, o.effect_len)?;
            let opts = effect::Opts { wind, amount: o.effect_amount.unwrap_or(1.0), len, seed: o.seed, dim: 0.0 };
            let total = opts.frames().1;
            let (iw, ih, ks, img) = hi_photo(work, &photo);
            let (scr, pl, _) = effect::sweep_place(iw, ih, o.aspect);
            // 段ごとの火の付く所: 書いた順（足りない段は最後の値）。書かなければ 下の真ん中 → 左下 → 右下 を回す（GDR-ANIM-032）
            const CYCLE: [(f64, f64); 3] = [(0.5, 0.9), (0.15, 0.85), (0.85, 0.85)];
            let at = |k: usize| match o.effect_ats.len() {
                0 => (CYCLE[k % 3].0 * iw as f64, CYCLE[k % 3].1 * ih as f64),
                m => {
                    let (x, y) = o.effect_ats[k.min(m - 1)];
                    (x * iw as f64 / work.ow as f64, y * ih as f64 / work.oh as f64)
                }
            };
            // 段 k の natural の炎の色: --effect-color の k 番目（足りない段は最後。GDR-ANIM-033）
            let flame = |k: usize| o.effect_color.as_ref().map_or([255.0, 140.0, 40.0], |c| c[k.min(c.len() - 1)]);
            let fronts: Vec<effect::FireFront> = plan.iter().enumerate().map(|(k, &(st, sp))| effect::FireFront::new(iw, ih, at(k), wind, &fp.stage(st, sp), o.seed + k as u64, total)).collect();
            // 燃える音と合図の表のための段の燃え方（GDR-IO-023）
            let stage_ends: Vec<f64> = plan.iter().map(|&(st, sp)| st + sp + fp.end()).collect();
            let burns: Vec<effect::fire_sound::StageBurn> = plan
                .iter()
                .enumerate()
                .map(|(k, &(st, _))| {
                    let fade = (k > 0 && st < stage_ends[k - 1]).then_some(fp.fadein);
                    let spots = fronts[k].ignitions.iter().filter(|g| !g.3).map(|g| g.2).collect();
                    effect::fire_sound::StageBurn::new(&fronts[k].tc, fp.burn, st, stage_ends[k], fade, spots)
                })
                .collect();
            if fp.cues {
                let path = iocheck::sidecar(mp4, ".cues.txt");
                let rows = effect::fire_sound::cues(&burns);
                write_file(&path, &parts::cue_text(&rows, 2))?;
                say!("→ {path}（合図の表。{} 行）", rows.len());
            }
            let mut unused = Vec::new();
            if o.effect_color.is_some() && (0..n).all(|k| fp.clone().nth(k).palette() != "natural") {
                unused.push("--effect-color（natural の段がない）");
            }
            // 絵の色に寄せる: 焼け野原の段・透明では寄せる先がない（GDR-ANIM-033）
            let away_only = name == "wildfire-away" && o.effect_under.is_empty();
            if fp.tint > 0.0 && (o.effect_alpha || away_only) {
                unused.push("--effect-fire-tint");
                fp.tint = 0.0;
            }
            if o.effect_dim.is_some() {
                unused.push("--effect-dim");
            }
            if o.effect_ats.len() > n {
                unused.push("段より多い --effect-at");
            }
            if o.effect_under.is_empty() && o.fire_set.is_given("last") {
                unused.push("--effect-fire-last");
            }
            let se = effect::fire_sound::parse_se(o.fire_set.str("se"))?;
            if se.is_empty() && ["se-volume", "se-follow", "se-xfade", "se-fade-in", "se-fade-out"].iter().any(|k| o.fire_set.is_given(k)) {
                unused.push("差し込む音の値（--effect-fire-se と一緒に）");
            }
            // 最後の段の end は動画の終わりなので鳴らない（GDR-IO-024）
            if se.iter().any(|f| f.kind == "end") && stage_ends.last().is_some_and(|&e| e + 1e-9 >= total) {
                unused.push("--effect-fire-se の最後の段の end（動画の終わり）");
            }
            if n == 1 && o.fire_set.is_given("overlap") {
                unused.push("--effect-fire-overlap（段が 1 つ）");
            }
            let overlapped = plan.windows(2).any(|q| q[1].0 < q[0].0 + q[0].1 + fp.end());
            if !overlapped && o.fire_set.is_given("fadein") {
                unused.push("--effect-fire-fadein（重ねた段がない）");
            }
            if o.effect_alpha {
                if o.fire_set.is_given("ground") {
                    unused.push("--effect-fire-ground");
                }
                let p0 = fp.stage(plan[0].0, plan[0].1);
                let mk = |c: f64| effect::Wildfire::new(&fronts[0], &img, vec![c; iw * ih * 3], scr, &p0, flame(0), wind, opts.amount, o.seed).with_margin([c; 3]);
                // 入力が動画なら、黒と白の 2 本で動画の層を共有する（GDR-ANIM-036）
                let feed = effect::video::Feed::new(vec![video_layer(o, 0, &o.input, iw, ih, 0.0, (0.0, f64::INFINITY))?]);
                let end0 = vec![plan[0].0 + plan[0].1 + fp.end()];
                let (fb, fwh) = (effect::fire::Stages::new(vec![mk(0.0)], end0.clone(), fp.fadein).with_feed(&feed), effect::fire::Stages::new(vec![mk(255.0)], end0, fp.fadein).with_feed(&feed));
                let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
                say!("エフェクト {name}（{}）: {}・透明では wildfire と wildfire-away は同じ{extra}", inf.ja, fb.note());
                effect::write_matte(&pl, &fb, &fwh, &opts, o.threads, movie::open_alpha(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
                say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}・透明。燃え尽きた所は透明・下のものは入れない・重ね方は通常・ProRes 4444。絵は左上 ({}, {}) に {}×{}）", total, scr.fw, scr.fh, scr.ox, scr.oy, iw, ih);
                return Ok(());
            }
            // 層: 入力の写真 → 下に現れる絵（書いた順）→（下の絵がないか、最後も燃やすとき）描いた絵か焼け野原
            let mut layers = vec![img.clone()];
            for u in &o.effect_under {
                // 動画は start 秒のコマを代わりの絵に（動画のコマは Feed から。GDR-ANIM-036）
                let im = if effect::video::is_video(u) { video_poster(u, 0.0)? } else { bmp::load(u)? };
                layers.push(cover(&im, iw, ih));
            }
            if o.effect_under.is_empty() || fp.burn_last {
                layers.push(if name == "wildfire" { drawn_hi(placed, t, avg, iw, ih, ks) } else { (0..iw * ih * 3).map(|i| fp.ground[i % 3]).collect() });
            }
            let stages: Vec<effect::Wildfire> = (0..n)
                .map(|k| {
                    // 最後も燃やす wildfire-away の焼け野原の段は、寄せる先がない
                    let mut pk = fp.stage(plan[k].0, plan[k].1).nth(k);
                    if name == "wildfire-away" && k + 1 == n && (o.effect_under.is_empty() || fp.burn_last) {
                        pk.tint = 0.0;
                    }
                    effect::Wildfire::new(&fronts[k], &layers[k], layers[k + 1].clone(), scr, &pk, flame(k), wind, opts.amount, o.seed + k as u64)
                })
                .collect();
            let ends: Vec<f64> = plan.iter().map(|&(st, sp)| st + sp + fp.end()).collect();
            // 動画の層（GDR-ANIM-036）: 層 k は段 k − 1 の火から（層 0 は頭から）、段 k の終わりまで（最後の層は終わりまで）読む
            let paths: Vec<&String> = std::iter::once(&o.input).chain(&o.effect_under).collect();
            let mut feed_layers = Vec::new();
            for k in 0..layers.len() {
                let from = if k == 0 { 0.0 } else { plan[k - 1].0 };
                let until = if k < n { ends[k] } else { f64::INFINITY };
                feed_layers.push(match paths.get(k) {
                    Some(path) if effect::video::is_video(path) => video_layer(o, k, path, iw, ih, from, (from, until))?,
                    _ => effect::video::Layer::Still,
                });
            }
            let feed = effect::video::Feed::new(feed_layers);
            let fx = effect::fire::Stages::new(stages, ends, fp.fadein).with_feed(&feed);
            for (k, path) in paths.iter().enumerate().filter(|(_, p)| effect::video::is_video(p)) {
                let i = platform::video_info(path)?;
                let tm = effect::video::Timing::of(&o.video_set, k, if k == 0 { 0.0 } else { plan[k - 1].0 });
                say!("  層 {k}: 動画 {}×{}・{:.1} 秒・向き {} 度・{:.1} 秒から・{:.1} 秒に流し始め・{}", i.w, i.h, i.dur, i.rot, tm.start, tm.begin, if tm.looped { "繰り返す" } else { "最後で止める" });
            }
            let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
            say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
            if n > 1 {
                for (k, &(st, sp)) in plan.iter().enumerate() {
                    let (x, y) = at(k);
                    say!("  段 {}: 火 {:.1} 秒・({:.0}, {:.0})・燃え広がる {:.1} 秒・終わり {:.1} 秒", k + 1, st, x / iw as f64 * work.ow as f64, y / ih as f64 * work.oh as f64, sp, st + sp + fp.end());
                }
            }
            let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
            effect::write(&scr.render(&img), &pl, &fx, &opts, o.threads, movie::open_with_audio(mp4, video_audio(o, &plan, &paths, &burns, Some(fp.se_cfg)))).map_err(|e| format!("エフェクト: {e}"))?;
            say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}・{n} 段）", total, scr.fw, scr.fh);
            return Ok(());
        }
        // 砂（GDR-ANIM-023）: 写真が 1 点から砂になって崩れ、描いた絵（sand）か地（sand-away）が現れる。長い辺 1280 で描く
        if name.starts_with("sand") {
            let (sdir, sspd) = o.effect_slide.unwrap_or((180.0, SLIDE_SPEED));
            let opts = effect::Opts { wind: o.effect_wind.unwrap_or(if sspd > 0.0 { sdir } else { 180.0 }), amount: o.effect_amount.unwrap_or(1.0), len: o.effect_len.unwrap_or(15.0), seed: o.seed, dim: 0.0 };
            let (iw, ih, ks, img) = hi_photo(work, &photo);
            let (scr, pl, _) = effect::sweep_place(iw, ih, o.aspect);
            let base = scr.render(&img);
            let g = o.effect_at.map_or((0.5 * iw as f64, 0.5 * ih as f64), |(x, y)| (x * iw as f64 / work.ow as f64, y * ih as f64 / work.oh as f64));
            let under = if name == "sand" {
                drawn_hi(placed, t, avg, iw, ih, ks)
            } else {
                // 地: 既定は暗い地（元の試作の色）。--effect-color で替えられる
                let c = o.effect_color.as_ref().map_or([15.0, 17.0, 21.0], |c| c[0]);
                (0..iw * ih * 3).map(|i| c[i % 3]).collect()
            };
            let glow = (name == "sand").then(|| o.effect_color.as_ref().map_or([255.0, 150.0, 60.0], |c| c[0]));
            let slide = (sdir, sspd * iw as f64);
            let mut unused = Vec::new();
            if o.effect_dim.is_some() {
                unused.push("--effect-dim");
            }
            // 透明（GDR-ANIM-024）: 下のものを黒と白にした 2 つの砂の差から透明を求める（下のものは入れない）
            if o.effect_alpha {
                if name == "sand-away" && o.effect_color.is_some() {
                    unused.push("--effect-color");
                }
                let mk = |c: f64| effect::Sand::new(&img, vec![c; iw * ih * 3], iw, ih, scr, g, glow, slide, &opts).with_margin([c; 3]);
                let (fb, fwh) = (mk(0.0), mk(255.0));
                let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
                say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fb.note());
                effect::write_matte(&pl, &fb, &fwh, &opts, o.threads, movie::open_alpha(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
                say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}・透明。崩れた所は透明・下のものは入れない・ProRes 4444。絵は左上 ({}, {}) に {}×{}）", opts.frames().1, scr.fw, scr.fh, scr.ox, scr.oy, iw, ih);
                if sspd > 0.0 {
                    say!("  絵が流れるので、編集ソフトで下に置いた絵とは崩れた後の位置がずれます（同じ絵にするなら --effect-slide none）");
                }
                return Ok(());
            }
            let fx = effect::Sand::new(&img, under, iw, ih, scr, g, glow, slide, &opts);
            let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
            say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
            effect::write(&base, &pl, &fx, &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
            say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}）", opts.frames().1, scr.fw, scr.fh);
            return Ok(());
        }
        if placed.is_empty() {
            say!("エフェクト: {}で動かす図形がないので、動画は書きません", if name.starts_with("blackhole") { "黒い穴" } else { "竜巻" });
            return Ok(());
        }
        // 黒い穴（GDR-ANIM-041）: 穴の中心は既定で絵の真ん中。blackhole-move（GDR-ANIM-043）は書いた順に 吸い込む穴・組み上げる穴
        //（既定は横 30%・縦 50% と、それを左右に返した所）
        if name.starts_with("blackhole") {
            let ats: Vec<(f64, f64)> = o.effect_ats.iter().map(|&(x, y)| (x * k, y * k)).collect();
            let mvg = name == "blackhole-move";
            let g = ats.first().copied().unwrap_or(if mvg { (0.3 * w as f64, 0.5 * h as f64) } else { (0.5 * w as f64, 0.5 * h as f64) });
            let mut fx = effect::BlackHole::with_move(name, t, placed, &photo, avg, scr, g, ats.get(1).copied(), &opts, effect::HoleParams::from(&o.hole_set));
            if let Some((sb, pb, ab)) = second {
                fx = fx.with_second(sb, pb, ab, o.seed);
            }
            let mut unused = Vec::new();
            for (given, n) in [
                (o.effect_wind.is_some(), "--effect-wind"),
                (o.effect_amount.is_some(), "--effect-amount"),
                (o.effect_dim.is_some(), "--effect-dim"),
                (mvg && o.hole_set.is_given("close"), "--effect-hole-close"),
                (mvg && o.hole_set.is_given("hold"), "--effect-hole-hold"),
                (mvg && o.hole_set.str("flow") == "overlap" && o.hole_set.is_given("move"), "--effect-hole-move（overlap では穴がずっと動く。sequential で使う）"),
            ] {
                if given {
                    unused.push(n);
                }
            }
            let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
            say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
            effect::write(&base, &pl, &fx, &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
            say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}）", opts.frames().1, scr.fw, scr.fh);
            return Ok(());
        }
        let g = o.effect_at.map_or((0.5 * w as f64, 0.95 * h as f64), |(x, y)| (x * k, y * k));
        let c = effect::Ctx { name, seeds: &[], pl, o: opts.clone(), region, colors: vec![], base: &base, at: None };
        let fx = effect::Sweep::new(&c, t, placed, &photo, avg, scr, g, &opts);
        let mut unused = Vec::new();
        if o.effect_wind.is_some() {
            unused.push("--effect-wind");
        }
        if o.effect_amount.is_some() {
            unused.push("--effect-amount");
        }
        if o.effect_dim.is_some() {
            unused.push("--effect-dim");
        }
        let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
        say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
        effect::write(&base, &pl, &fx, &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
        say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}）", opts.frames().1, scr.fw, scr.fh);
        return Ok(());
    }
    let area = o.effect_region.as_ref().map(|p| mask::Area::read(p, work.ow, work.oh)).transpose()?;
    // そよぐ（GDR-ANIM-027）: 描いた絵を長い辺 1280 で毎コマ描き直し、指定の色の図形と近くの図形を風の場で動かす
    if name == "sway" {
        let opts = effect::Opts { wind: o.effect_wind.unwrap_or(180.0), amount: o.effect_amount.unwrap_or(1.0), len: o.effect_len.unwrap_or(15.0), seed: o.seed, dim: 0.0 };
        let ks = 1280.0 / w.max(h) as f64;
        let (iw, ih) = (((w as f64 * ks).round() as usize).max(1), ((h as f64 * ks).round() as usize).max(1));
        let (scr, pl, _) = effect::sweep_place(iw, ih, o.aspect);
        let groups = match &o.effect_color {
            Some(cs) => vec![effect::SwayGroup::of(cs.clone())],
            None => o.effect_sway.clone(),
        };
        let region = area.as_ref().map(|a| effect::Region::new(&pl, |x, y| a.contains(x * work.ow as f64 / iw as f64, y * work.oh as f64 / ih as f64)));
        let big: Vec<_> = placed.iter().map(|s| effect::scaled(s, ks)).collect();
        // 組ごとの範囲（GDR-ANIM-027）
        let regions = groups
            .iter()
            .map(|g| -> Result<Option<effect::Region>, String> {
                if g.region.is_empty() {
                    return Ok(None);
                }
                let areas = g.region.iter().map(|p| mask::Area::read(p, work.ow, work.oh)).collect::<Result<Vec<_>, _>>()?;
                Ok(Some(effect::Region::new(&pl, |x, y| areas.iter().any(|a| a.contains(x * work.ow as f64 / iw as f64, y * work.oh as f64 / ih as f64)))))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let fx = effect::Sway::new(t, &big, avg, scr, groups, region.as_ref(), &regions, &opts);
        let chosen = fx.chosen();
        if chosen.iter().all(|&c| c == 0) {
            say!("エフェクト: そよがせる色の図形がないので、動画は書きません（--effect-sway の色・tol・region を見直してください）");
            return Ok(());
        }
        for (i, _) in chosen.iter().enumerate().filter(|(_, c)| **c == 0) {
            say!("エフェクト: 組 {} の色の図形がありません（その組はそよぎません）", i + 1);
        }
        let extra = if o.effect_dim.is_some() { "・使わない指定: --effect-dim" } else { "" };
        say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
        for line in fx.groups_note() {
            say!("  {line}");
        }
        let mut base = vec![0u8; scr.fw * scr.fh * 3];
        fx.draw(&mut base, 0.0);
        effect::write(&base, &pl, &fx, &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
        say!("→ {mp4}（エフェクト {name}。{:.1} 秒のループ・{}×{}）", opts.frames().1, scr.fw, scr.fh);
        return Ok(());
    }
    // 散る族と竜巻は種を選ぶ（GDR-ANIM-017・018）
    let seeds = if inf.family == effect::Family::Scatter {
        effect::pick(placed, |x, y| area.as_ref().is_none_or(|a| a.contains(x / k, y / k)), o.effect_color.as_deref(), effect::seed_rule(name), w.max(h) as f64, o.seed)
    } else {
        Vec::new()
    };
    let cond = match &o.effect_color {
        Some(cs) => format!("色 {}（差 {} 以内）", palette::label(cs), effect::COLOR_DIST),
        None => format!("{name} の色"),
    };
    if inf.family == effect::Family::Scatter && seeds.is_empty() && name != "embers" {
        say!("エフェクト: 写しにする図形がないので、動画は書きません（{cond}。--effect-region・--effect-color を見直してください）");
        return Ok(());
    }
    // 背景: 元の写真（下ごしらえの前。透明な所は白）。元の解像度があればそこから
    let photo = photo0();
    let (sw, sh, src): (usize, usize, &[f64]) = match &work.hi {
        Some((hw, hh, px)) => (*hw, *hh, &px[..]),
        None => (w, h, &photo[..]),
    };
    let long = |iw: usize, ih: usize| {
        let s = movie::Screen::new(iw, ih, o.aspect);
        s.fw.max(s.fh)
    };
    let mut f = (1920.0 / long(sw, sh) as f64).min(1.0);
    let (iw, ih) = loop {
        let (iw, ih) = (((sw as f64 * f).round() as usize).max(1), ((sh as f64 * f).round() as usize).max(1));
        if long(iw, ih) <= 1920 || f < 0.01 {
            break (iw, ih);
        }
        f *= 0.995;
    };
    let img = if (iw, ih) == (sw, sh) { src.to_vec() } else { movie::resample(src, sw, sh, iw, ih) };
    let scr = movie::Screen::new(iw, ih, o.aspect);
    let mut base = scr.render(&img);
    let opts = effect::Opts { wind: o.effect_wind.unwrap_or(inf.wind.unwrap_or(180.0)), amount: o.effect_amount.unwrap_or(1.0), len: o.effect_len.unwrap_or(15.0), seed: o.seed, dim: o.effect_dim.unwrap_or(0.0) };
    effect::dim(&mut base, opts.dim);
    let pl = effect::Place { ox: scr.ox as f64, oy: scr.oy as f64, scale: iw as f64 / w as f64, fw: scr.fw, fh: scr.fh, iw, ih };
    let region = match &area {
        Some(a) => effect::Region::new(&pl, |x, y| a.contains(x * work.ow as f64 / iw as f64, y * work.oh as f64 / ih as f64)),
        None => effect::Region::rect(&pl, inf.rect),
    };
    // 色: 指定・写真から（紙吹雪・蝶）・種類の既定（GDR-ANIM-018）
    let colors = match &o.effect_color {
        Some(cs) => cs.clone(),
        None if matches!(name, "confetti" | "butterflies") => effect::photo_palette(&photo, work.opaque.as_deref(), &effect::default_colors(name)),
        None => effect::default_colors(name),
    };
    let at = o.effect_at.map(|(x, y)| (pl.ox + x * iw as f64 / work.ow as f64, pl.oy + y * ih as f64 / work.oh as f64));
    // 絵が流れる（花びらの組。GDR-ANIM-026）: ループがつながるよう速さを丸める
    let vel = match o.effect_slide {
        Some((d, sp)) if sp > 0.0 => effect::loop_slide(d, sp * iw as f64, iw, ih, opts.frames().1),
        _ => (0.0, 0.0),
    };
    // 枚数で指定（GDR-ANIM-025）: 倍率 1 で数えた同時の枚数から倍率を決め、丸めのずれを 1 度直す
    let mut opts = opts;
    if let Some(nc) = o.effect_count {
        // 作って数え、合うまで倍率を直す（2% 以内か 12 回まで）。0 枚なら倍率を 4 倍にして作り直す。倍率は 0.1〜5 の外でもよい
        let mut best = (f64::INFINITY, opts.amount);
        for _ in 0..12 {
            let c = effect::on_screen(&effect::Ctx { name, seeds: &seeds, pl, o: opts.clone(), region: region.clone(), colors: colors.clone(), base: &base, at }, vel);
            if c <= 0.0 {
                opts.amount *= 4.0;
                continue;
            }
            let err = (c - nc as f64).abs() / nc as f64;
            if err < best.0 {
                best = (err, opts.amount);
            }
            if err <= 0.02 {
                break;
            }
            opts.amount *= nc as f64 / c;
        }
        opts.amount = best.1;
    }
    let ctx = effect::Ctx { name, seeds: &seeds, pl, o: opts.clone(), region, colors: colors.clone(), base: &base, at };
    let fx = if vel != (0.0, 0.0) { effect::build_slide(&ctx, vel) } else { effect::build(&ctx) };
    let mut unused = Vec::new();
    if o.effect_wind.is_some() && inf.wind.is_none() {
        unused.push("--effect-wind");
    }
    if o.effect_amount.is_some() && !inf.amount {
        unused.push("--effect-amount");
    }
    let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
    let cols = if matches!(name, "confetti" | "butterflies") && o.effect_color.is_none() { format!("・写真から取った色 {}", palette::label(&colors)) } else { String::new() };
    let picked = if inf.family == effect::Family::Scatter { format!("（{cond}）") } else { String::new() };
    let mut cnt = o.effect_count.map_or(String::new(), |n| format!("（--effect-count {n}。倍率 {:.3}）", opts.amount));
    if vel != (0.0, 0.0) {
        let (sp, dir) = (vel.0.hypot(vel.1), (vel.1).atan2(-vel.0).to_degrees().rem_euclid(360.0));
        cnt += &format!("・絵が流れる（ループがつながるよう {:.0} 度・絵の幅の {:.3}/秒 に丸めた）", dir, sp / iw as f64);
    }
    say!("エフェクト {name}（{}）: {}{cnt}{picked}{cols}{extra}", inf.ja, fx.note());
    if o.effect_alpha {
        effect::write_alpha(&pl, fx.as_ref(), &opts, o.threads, movie::open_alpha(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
        say!("→ {mp4}（エフェクト {name}。{:.1} 秒のループ・{}×{}・透明。写真なし・ProRes 4444。絵は左上 ({}, {}) に {}×{}）", opts.frames().1, scr.fw, scr.fh, scr.ox, scr.oy, iw, ih);
    } else {
        effect::write(&base, &pl, fx.as_ref(), &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
        say!("→ {mp4}（エフェクト {name}。{:.1} 秒のループ・{}×{}）", opts.frames().1, scr.fw, scr.fh);
    }
    Ok(())
}

/// 図形 1 つの SVG。楕円は <ellipse>、三角形と長方形は <polygon>（GDR-FIT-006）（数字の字形の id の頭を与える。数字は kd・文字の格子は kc。GDR-FIT-019）
fn shape_svg_id(b: &Shape, id: &str) -> String {
    let poly = |p: &[(f64, f64)]| {
        let pts: Vec<String> = p.iter().map(|(x, y)| format!("{},{}", num1(*x), num1(*y))).collect();
        format!(r#"<polygon points="{}" fill="{}"/>"#, pts.join(" "), rgb(b.color))
    };
    match &b.e {
        Geom::Ellipse(e) => format!(
            r#"<ellipse rx="{}" ry="{}" transform="translate({} {}) rotate({})" fill="{}"/>"#,
            num1(e.rx),
            num1(e.ry),
            num1(e.x),
            num1(e.y),
            num1(e.a * 180.0 / PI),
            rgb(b.color)
        ),
        Geom::Rect(e) => poly(&e.corners()),
        Geom::Tri(p) => poly(p),
        // 数字: 字形は <defs> に 1 回だけ書き、<use> で置く（GDR-FIT-016）
        Geom::Digit { e, d } => format!(
            r##"<use href="#{id}{d}" transform="translate({} {}) rotate({}) scale({})" fill="{}"/>"##,
            num1(e.x),
            num1(e.y),
            num1(e.a.to_degrees().rem_euclid(360.0)),
            num1(e.ry),
            rgb(b.color)
        ),
    }
}

/// XML の文字を置き換える
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// パスからファイル名だけを取り出す（配った SVG に場所を残さない）
fn base(p: &str) -> String {
    std::path::Path::new(p).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()
}

/// 作り直しに要る設定（GDR-IO-002）
fn metadata(cm: &Common, layers: &[(&Layer, &Drawn)]) -> String {
    let o = cm.o;
    let mut m = format!(
        "kasane={} input={} size={} alpha={} searches={} batch={} pow={} seed={} quality={}",
        env!("CARGO_PKG_VERSION"),
        base(&o.input),
        cm.size,
        o.alpha,
        cm.searches,
        cm.batch,
        o.pow,
        o.seed,
        LEVELS[o.quality].name
    );
    match &o.layers {
        None => {
            let ly = layers[0].0;
            write!(m, " n={} fill={} grow={} shape={}", ly.n, ly.fill.name(), ly.grow, ly.kinds.label()).unwrap();
            if cm.digit.is_some() {
                let ds = &o.digit_set;
                match &cm.digit {
                    // 文字の格子（GDR-FIT-019）: 並びの縛り・傾き・使う数字は書かない
                    Some(dg) if dg.glyphs.cell && ds.num("grid") > 0.0 => write!(m, " digit-font={} digit-min={} digit-curve={} digit-chars={}", ds.str("font"), (ds.num("min") * 10.0).ceil() / 10.0, ds.num("curve").round(), glyph::chars_label(&dg.glyphs.chars)).unwrap(),
                    // 文字の図形・文の順（GDR-FIT-020）: 使う数字は書かない。文の順は文そのものは書かず字の数だけ
                    Some(dg) if dg.glyphs.cell => {
                        let ord = dg.order.meta_order(ds.str("order"));
                        // src の区切り（GDR-FIT-023）: 1 字の字形が無い区切り（line・word・image）は digit-chars を書かない。
                        // 画像だけ（image）はフォントを使わないので digit-font・digit-curve も書かない（GDR-FIT-024）
                        let unit = ds.str("order-unit");
                        if unit == "image" {
                            write!(m, " digit-order={ord} digit-min={} digit-tilt={}", (ds.num("min") * 10.0).ceil() / 10.0, ds.num("tilt")).unwrap();
                        } else {
                            write!(m, " digit-order={ord} digit-font={} digit-min={} digit-curve={} digit-tilt={}", ds.str("font"), (ds.num("min") * 10.0).ceil() / 10.0, ds.num("curve").round(), ds.num("tilt")).unwrap();
                        }
                        if !["line", "word", "image"].contains(&unit) {
                            write!(m, " digit-chars={}", glyph::chars_label(&dg.glyphs.chars)).unwrap();
                        }
                        if let Some(t) = dg.order.meta_text() {
                            // 区切ったら数は部品の数（Nparts）
                            m.push_str(&if unit == "char" { t } else { t.replacen("chars", "parts", 1) });
                            if unit != "char" {
                                write!(m, " digit-order-unit={unit}").unwrap();
                                if unit != "image" {
                                    write!(m, " digit-order-unit-max={}", ds.num("order-unit-max").round()).unwrap();
                                }
                                for k in ["order-prefix-whole", "order-prefix-image", "order-prefix-escape"] {
                                    if unit == "mixed" && ds.is_given(k) {
                                        write!(m, " digit-{k}={}", ds.str(k)).unwrap();
                                    }
                                }
                                if ["image", "mixed"].contains(&unit) {
                                    write!(m, " digit-image-threshold={} digit-image-invert={} digit-image-size={} digit-image-simplify={}", ds.num("image-threshold"), ds.str("image-invert"), ds.num("image-size").round(), ds.num("image-simplify")).unwrap();
                                }
                            }
                            if ds.is_given("order-file") {
                                write!(m, " digit-order-file-as={}", ds.str("order-file-as")).unwrap();
                            }
                        }
                    }
                    _ => write!(m, " digit-order={} digit-font={} digit-min={} digit-curve={} digit-tilt={} digit-set={}", ds.str("order"), ds.str("font"), (ds.num("min") * 10.0).ceil() / 10.0, ds.num("curve").round(), ds.num("tilt"), ds.str("set")).unwrap(),
                }
                if ds.num("grid") > 0.0 {
                    write!(m, " digit-grid={} digit-grid-gap={} digit-grid-pick={} digit-grid-norm={}", ds.num("grid"), ds.num("grid-gap"), ds.str("grid-pick"), ds.str("grid-norm")).unwrap();
                }
                // 小数点の書き方（GDR-ANIM-040）は付けたときだけ
                if ds.is_given("order-point") {
                    write!(m, " digit-order-point={}", ds.str("order-point")).unwrap();
                }
                // 埋めた文は書かない（絵の字だけに文がある。GDR-IO-025）
                if let Some(t) = cm.digit.as_ref().and_then(|dg| dg.order.meta_message()) {
                    m.push_str(&t);
                }
            }
            if let Some(st) = o.style {
                write!(m, " style={}", st.name).unwrap();
            }
            if o.no_paper {
                m.push_str(" no-paper");
            }
            // 開始時の下地（GDR-FIT-025）: 色は付けたときだけ・画像と動画は残す形のときだけ（ファイル名と合わせた画面と描く場所）
            if let ground::Src::Color(c) = ground::parse(&o.ground) {
                write!(m, " ground={:02x}{:02x}{:02x}", c[0] as u8, c[1] as u8, c[2] as u8).unwrap();
            }
            if let Some((_, g)) = &layers[0].1.ground {
                m.push_str(g);
            }
            if !layers[0].1.palette.is_empty() {
                write!(m, " palette={}", layers[0].1.palette).unwrap();
            }
            if let Some(r) = &ly.region {
                write!(m, " region={}", base(r)).unwrap();
            }
            if let Some(r) = &ly.holes {
                write!(m, " holes={}", base(r)).unwrap();
            }
        }
        Some(f) => {
            write!(m, " layers={}", base(f)).unwrap();
            for (ly, _) in layers {
                write!(m, "\nlayer: {}", ly.line).unwrap();
            }
        }
    }
    format!("<metadata>{}</metadata>", esc(&m))
}

/// SVG を組む。図形の座標は評価の座標のまま、元の絵の大きさで表示される（GDR-IO-002）
fn svg(cm: &Common, work: &Work, layers: &[(&Layer, &Drawn)]) -> String {
    let (vw, vh) = (work.ow as f64 * work.k, work.oh as f64 * work.k);
    let mut defs = String::new();
    let mut body = String::new();
    for (_, d) in layers {
        let id = if d.name.is_empty() { "c".to_string() } else { format!("c-{}", d.name) };
        let cuse = if d.clip.is_empty() {
            String::new()
        } else {
            write!(defs, r#"<clipPath id="{id}">{}</clipPath>"#, d.clip).unwrap();
            format!(r#" clip-path="url(#{id})""#)
        };
        let gid = if d.name.is_empty() { String::new() } else { format!(r#" id="{}""#, d.name) };
        // 図形の縁の線（GDR-IO-011。評価・動画には入れない飾り）
        let stroke = match cm.o.style.and_then(|st| st.stroke) {
            Some((c, r)) => format!(r#" stroke="{}" stroke-width="{}" stroke-linejoin="round""#, rgb(c.map(|v| v as f64)), num1((r * cm.size).max(0.5))),
            None => String::new(),
        };
        write!(
            body,
            r#"<g{gid}{cuse}><rect width="{vw}" height="{vh}" fill="{}"/>{}<g fill-opacity="{}"{stroke}>{}</g></g>"#,
            rgb(d.avg),
            // 下地を残す形の地の絵（GDR-FIT-025。描く場所の部分を BMP で埋める）
            d.ground.as_ref().map_or(String::new(), |(b, _)| format!(r#"<image width="{vw}" height="{vh}" preserveAspectRatio="none" href="data:image/bmp;base64,{b}"/>"#)),
            cm.o.alpha,
            d.shapes
        )
        .unwrap();
    }
    // 地を透明にする（GDR-IO-010）: 線の色の図形を白・地の色の図形（と下地）を黒にした mask を、線の色の長方形に掛ける
    if let Some((bg, fg)) = cm.o.paper {
        let (b, f) = (format!(r#"fill="{}""#, rgb(bg)), format!(r#"fill="{}""#, rgb(fg)));
        let m = body.replace(&f, "fill=\u{1}").replace(&b, r##"fill="#000""##).replace("fill=\u{1}", r##"fill="#fff""##);
        write!(defs, r#"<mask id="paper" maskUnits="userSpaceOnUse" x="0" y="0" width="{vw}" height="{vh}">{m}</mask>"#).unwrap();
        body = format!(r#"<rect width="{vw}" height="{vh}" fill="{}" mask="url(#paper)"/>"#, rgb(fg));
    }
    // 透明のある絵: 全体を不透明の切り抜きで囲む（GDR-IO-008）
    if let Some(op) = &work.opaque {
        write!(defs, r#"<clipPath id="alpha"><path d="{}"/></clipPath>"#, mask::runs_path(op, work.w, work.h)).unwrap();
        body = format!(r#"<g clip-path="url(#alpha)">{body}</g>"#);
    }
    // 数字の字形（GDR-FIT-016）: 使った字だけ <defs> に 1 回書く。--no-paper では図形が mask（defs の中）に移っているので、そこも見る
    if let Some(dg) = &cm.digit {
        let id = dg.glyphs.id();
        for d in 0..dg.glyphs.g.len() {
            let r = format!("\"#{id}{d}\"");
            if body.contains(&r) || defs.contains(&r) {
                write!(defs, r#"<path id="{id}{d}" d="{}"/>"#, dg.glyphs.path(d)).unwrap();
            }
        }
    }
    let defs = if defs.is_empty() { defs } else { format!("<defs>{defs}</defs>") };
    // 格子の作風は縁をぼかさない（升目の境に下の層の色の細い線を出さない。GDR-FIT-015）
    let crisp = if cm.o.style.is_some_and(|st| st.grid.is_some()) { r#" shape-rendering="crispEdges""# } else { "" };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {vw} {vh}" width="{}" height="{}"{crisp}>{}{defs}{body}</svg>"#,
        work.ow,
        work.oh,
        metadata(cm, layers)
    )
}

/// 色を四捨五入して 16 進にする（3 桁にできれば #rgb。GDR-IO-009）
fn rgb(c: [f64; 3]) -> String {
    let q = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    let v = [q(c[0]), q(c[1]), q(c[2])];
    if v.iter().all(|x| x >> 4 == x & 15) {
        format!("#{:x}{:x}{:x}", v[0] & 15, v[1] & 15, v[2] & 15)
    } else {
        format!("#{:02x}{:02x}{:02x}", v[0], v[1], v[2])
    }
}

/// 数を小数 1 桁に丸めて書き、末尾の `.0` を省く（`-0` は `0`。GDR-IO-009）
fn num1(v: f64) -> String {
    let s = format!("{v:.1}");
    let s = s.strip_suffix(".0").unwrap_or(&s);
    if s == "-0" { "0".to_string() } else { s.to_string() }
}

/// 途中の SVG の名前。ファイル名の拡張子の前に _N を入れる（拡張子がなければ末尾に付ける）
fn step_name(output: &str, n: usize) -> String {
    layer_name(output, &n.to_string())
}

/// HTML（from）から見たファイル（to）の場所。同じ場所ならファイル名だけ。違えば相対の道筋（`../` を使う）
fn rel_path(from: &str, to: &str) -> String {
    let dir = |p: &str| {
        let d = std::path::Path::new(p).parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
        std::fs::canonicalize(d).unwrap_or_else(|_| d.to_path_buf())
    };
    let (a, b) = (dir(from), dir(to));
    let name = base(to);
    if a == b {
        return name;
    }
    let (ac, bc): (Vec<_>, Vec<_>) = (a.components().collect(), b.components().collect());
    let common = ac.iter().zip(&bc).take_while(|(x, y)| x == y).count();
    let mut s = String::new();
    for _ in common..ac.len() {
        s.push_str("../");
    }
    for c in &bc[common..] {
        s.push_str(&c.as_os_str().to_string_lossy());
        s.push('/');
    }
    s + &name
}

/// 層ごとの SVG の名前（出力_名前.svg）
fn layer_name(output: &str, tag: &str) -> String {
    let p = std::path::Path::new(output);
    match (p.file_stem(), p.extension()) {
        (Some(stem), Some(ext)) => p.with_file_name(format!("{}_{tag}.{}", stem.to_string_lossy(), ext.to_string_lossy())).to_string_lossy().into_owned(),
        _ => format!("{output}_{tag}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Result<Opt, String> {
        parse_args(s.split_whitespace().map(String::from))
    }

    /// src の区切り（GDR-FIT-023）の引数
    #[test]
    fn unit_args() {
        let err = |s: &str, want: &str| {
            let e = args(s).unwrap_err();
            assert!(e.contains(want), "{s}: {e}");
        };
        let d = "a.png b.svg --shape digit";
        assert!(args(&format!("{d} --digit-order-text abc --digit-order-unit line --digit-order-unit-max 8")).is_ok());
        assert!(args(&format!("{d} --digit-order-file s.txt --digit-order-unit mixed --digit-order-prefix-whole * --digit-order-fill repeat")).is_ok());
        err(&format!("{d} --digit-order-unit line"), "文の順");
        err(&format!("{d} --digit-order-text abc --digit-order-unit-max 8"), "line・word・mixed");
        err(&format!("{d} --digit-order-text abc --digit-order-unit line --digit-order-prefix-whole *"), "mixed と一緒");
        err(&format!("{d} --digit-order-text abc --digit-order-unit mixed --digit-order-prefix-whole @"), "互いに違う字");
        err(&format!("{d} --digit-order-text abc --digit-order-unit mixed --digit-order-prefix-image ab"), "1 字です");
        err(&format!("{d} --digit-order-file s.bin --digit-order-file-as bytes --digit-order-unit word"), "--digit-order-file-as text");
        err(&format!("{d} --digit-order-text abc --digit-order-unit line --digit-order-fill kaomoji"), "一緒に使えません");
        // 画像の部品（GDR-FIT-024）
        assert!(args(&format!("{d} --digit-order-file s.txt --digit-order-unit image --digit-image-threshold 0.3 --digit-image-invert on")).is_ok());
        err(&format!("{d} --digit-order-text abc --digit-order-unit line --digit-image-size 64"), "image・mixed と一緒");
        err(&format!("{d} --digit-order-file s.txt --digit-order-unit image --digit-font Menlo"), "フォントを使わない");
        err(&format!("{d} --digit-order-file s.txt --digit-order-unit image --digit-order-unit-max 4"), "line・word・mixed");
    }

    /// 画像の部品を通しで描く（GDR-FIT-024）: src のファイルからの相対のパス・同じ画像は 1 種・読めない画像は行の番号付きの誤り
    #[test]
    fn image_parts_run() {
        let d = std::env::temp_dir().join(format!("kasane_img_{}", std::process::id()));
        std::fs::create_dir_all(d.join("icons")).unwrap();
        // 8×8 の白地に黒い四角（BMP・24 ビット・下の行から）
        let mut px = Vec::new();
        for y in (0..8).rev() {
            for x in 0..8 {
                let on = (2..6).contains(&x) && (2..6).contains(&y);
                px.extend(if on { [0u8; 3] } else { [255u8; 3] });
            }
        }
        let mut bmp = b"BM".to_vec();
        for v in [54 + px.len() as u32, 0, 54, 40, 8, 8] {
            bmp.extend(v.to_le_bytes());
        }
        bmp.extend(1u16.to_le_bytes());
        bmp.extend(24u16.to_le_bytes());
        for v in [0u32, px.len() as u32, 2835, 2835, 0, 0] {
            bmp.extend(v.to_le_bytes());
        }
        bmp.extend(&px);
        std::fs::write(d.join("icons/sq.bmp"), &bmp).unwrap();
        std::fs::write(d.join("in.bmp"), &bmp).unwrap();
        std::fs::write(d.join("src.txt"), "あ\n@icons/sq.bmp\n@icons/sq.bmp\n").unwrap();
        std::fs::write(d.join("bad.txt"), "あ\n@icons/nai.bmp\n").unwrap();
        let p = |s: &str| d.join(s).to_string_lossy().into_owned();
        let run = |src: &str, out: &str| run_args(format!("{} {} --shape digit -s 64 -n 6 --digit-order-file {} --digit-order-unit mixed --digit-order-fill repeat", p("in.bmp"), p(out), p(src)).split_whitespace().map(String::from));
        let (code, e) = run("src.txt", "a.svg");
        assert_eq!(code, 0, "{e}");
        let svg = std::fs::read_to_string(p("a.svg")).unwrap();
        assert!(svg.contains("digit-order-text=3parts") && svg.contains("digit-order-unit=mixed") && svg.contains("digit-image-size=128"), "{svg}");
        // 表は あ と四角の 2 種
        assert_eq!(svg.matches("<path id=").count(), 2);
        let (code, e) = run("bad.txt", "b.svg");
        assert!(code == 1 && e.contains("src の 2 行目の画像のファイルがありません"), "{e}");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// 2 回書いたら誤り・数の上限・値が無いときの文（GDR-CLI-009）
    #[test]
    fn twice_and_limits() {
        let err = |s: &str, want: &str| {
            let e = args(s).unwrap_err();
            assert!(e.contains(want), "{s}: {e}");
        };
        err("a.png b.svg -n 5 -n 7", "-n が 2 回あります");
        err("a.png b.svg -n 5 --shapes 7", "（-n と --shapes は同じことを決めるオプション）");
        err("a.png b.svg --movie m.mp4 --movie n.mp4", "--movie が 2 回");
        err("a.png b.svg --draft --draft", "--draft が 2 回");
        err("a.png b.svg -n 100 --parts p.mp4 --parts-avalanche --no-parts-avalanche", "同じことを決める");
        err("a.png b.svg --parts-hype-meter-digits on --parts-hype-meter-digits off", "2 回あります");
        assert!(args("a.png b.svg --draft -q draft").is_ok());
        assert!(args("a.png b.svg -n 100 --effect e.mp4 --effect-type wildfire --effect-under u.jpg --effect-under v.jpg").is_ok());
        // 上限（桁違いを止める）
        err("a.png b.svg -s 20000", "--size は 1〜8192");
        assert!(args("a.png b.svg -s 8192").is_ok());
        err("a.png b.svg -n 99999999999", "--shapes は 1〜1000000");
        assert!(args("a.png b.svg -n 1000000 -q max").is_ok());
        err("a.png b.svg -k 1000000", "--searches は 1〜1024");
        err("a.png b.svg --batch 5000", "--batch は 1〜1024");
        err("a.png b.svg -j 0", "--threads は 1〜1024");
        err("a.png b.svg -e 1", "途中の SVG が 1000 枚まで");
        assert!(args("a.png b.svg -e 45").is_ok());
        // 値が無いとき
        err("a.png b.svg --quiz q.mp4 --quiz-from", "--quiz-from に値がありません");
        err("a.png b.svg --fill", "--fill に値がありません");
    }

    /// 手書きのオプションの一覧（hand_name）が parse_args の腕と同じか（足し忘れると 2 回の誤りが効かない）
    #[test]
    fn hand_names_match_arms() {
        let src = include_str!("mod.rs");
        let body = &src[src.find("fn parse_args(").unwrap()..];
        let body = &body[..body.find("s if o.hype_set.take").unwrap()];
        for line in body.lines().map(str::trim).filter(|l| l.starts_with('"') && l.contains("=>")) {
            let head = &line[..line.find("=>").unwrap()];
            for name in head.split('|').map(|s| s.trim().trim_matches('"')).filter(|s| s.starts_with('-') && *s != "--digit-read") {
                assert!(hand_name(name).is_some(), "hand_name に {name} がありません");
            }
        }
    }

    /// 誤りは 1 行だけ・-h は終了コード 0 で使い方（GDR-CLI-008）
    #[test]
    fn error_is_one_line() {
        let run = |s: &str| run_args(s.split_whitespace().map(String::from));
        let (code, e) = run("in.jpg");
        assert_eq!((code, e.as_str()), (2, "入力と出力を指定してください"));
        let (code, e) = run("a.png b.svg --nai");
        assert!(code == 2 && !e.contains('\n'), "{e}");
        let (code, u) = run("-h");
        assert!(code == 0 && u.starts_with("使い方: kasane"), "{u}");
    }

    /// 読むファイル・書き出すファイルの確かめ（GDR-CLI-007）: 名前だけで分かるものは引数を読んだ最後、ファイルシステムに聞くものは描く前
    #[test]
    fn io_checks() {
        let err = |s: &str, want: &str| {
            let e = args(s).unwrap_err();
            assert!(e.contains(want), "{s}: {e}");
        };
        // 出力の形式（入力と同じ名前を書いても .svg でないので止まる）
        err("in.jpg in.jpg", "出力は .svg");
        err("in.jpg a.png", "出力は .svg");
        err("a.mp4 b.svg --video out.txt --style binary", "--video は .mp4");
        err("a.png b.svg --layers l.txt --preview p.txt", "--preview は .html");
        assert!(args("a.png B.SVG --layers l.txt --preview p.HTM").is_ok());
        // 名前の重なり（`./`・大文字小文字の違い・名前を作って書くファイル・入力の動画）
        err("a.png b.svg --movie d/./x.mp4 --quiz d/x.mp4", "--movie と --quiz が同じ名前");
        err("a.png b.svg --quiz Q.MP4 --movie q.mp4", "大文字小文字だけ");
        err("in.jpg a.svg --shape digit -s 400 -n 30 --digit-order-file msg.txt --parts msg.mp4 --parts-ui stream", "--digit-order-file と --parts の区切りの表");
        err("v.mp4 o.svg --video v.mp4 --style binary", "入力と --video ");
        err("a.png b.svg -n 100 --parts p.mp4 --parts-cues b.svg", "同じ名前");
        // ファイルシステムに聞く確かめ（描く前）
        let d = std::env::temp_dir().join(format!("kasane_io_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let inp = d.join("in.jpg");
        std::fs::write(&inp, b"").unwrap();
        let ip = inp.to_string_lossy().into_owned();
        let run = |s: String| run_args(s.split_whitespace().map(String::from));
        let (code, e) = run(format!("{ip} {}/nai/a.svg", d.display()));
        assert!(code == 1 && e.contains("書き出し先のフォルダがありません"), "{e}");
        let (code, e) = run(format!("{ip} {}/a.svg --shape triangle --morph {}/m.mp4 --to {}/nai.jpg", d.display(), d.display(), d.display()));
        assert!(code == 1 && e.contains("--to のファイルがありません"), "{e}");
        let (code, e) = run(format!("{ip} {}", d.display()));
        assert!(code == 2 && e.contains("出力は .svg"), "{e}");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// 知らせの --digit-order は長い列を頭の 20 桁と桁の数に縮める
    #[test]
    fn order_label_short() {
        assert_eq!(order_label("pi"), "pi");
        assert_eq!(order_label("271828"), "271828");
        let e = "2718281828459045235360287471352662497757";
        assert_eq!(order_label(e), "27182818284590452353…（40 桁）");
    }

    /// 動画を図形で描く（GDR-ANIM-037）の引数
    #[test]
    fn digit_grid_args() {
        // 作風 binary は数字の表の値を持つ（付けたオプション > 作風 > 表の既定。GDR-FIT-018）
        let o = args("a.png b.svg --style binary").unwrap();
        assert_eq!(o.kinds.only(), Some(Kind::Digit));
        assert_eq!((o.digit_set.str("set"), o.digit_set.num("grid"), o.digit_set.str("font")), ("01", 96.0, "Menlo-Bold"));
        assert_eq!(o.size, Some(960.0));
        let o = args("a.png b.svg --style binary --digit-grid 48 --digit-set 10").unwrap();
        assert_eq!((o.digit_set.str("set"), o.digit_set.num("grid")), ("10", 48.0));
        assert!(args("a.png b.svg --shape digit --digit-grid 64 --digit-grid-pick ordered --digit-grid-norm abs").is_ok());
        let err = |s: &str, want: &str| {
            let e = args(s).unwrap_err();
            assert!(e.contains(want), "{s}: {e}");
        };
        err("a.png b.svg --shape digit --digit-set 0a", "--digit-set");
        err("a.png b.svg --shape digit --digit-set \"\"", "--digit-set");
        err("a.png b.svg --shape digit --digit-grid 1", "--digit-grid は 0 か");
        err("a.png b.svg --shape digit --digit-grid 9.5", "--digit-grid は 0 か");
        err("a.png b.svg --shape digit --digit-grid-gap 0.2", "--digit-grid と一緒");
        err("a.png b.svg --style binary --digit-grid-hold 0.2", "--video と一緒");
        for (a, k) in [("-n 5", "-n"), ("-k 2", "-k"), ("--batch 2", "--batch"), ("--pow 3", "--pow"), ("--seed 2", "--seed"), ("--digit-tilt 0", "--digit-tilt"), ("--movie m.mp4", "--movie"), ("-e 10", "-e"), ("--region r.png", "--region")] {
            err(&format!("a.png b.svg --style binary {a}"), &format!("は {k} と一緒に使えません"));
        }
        err("a.mp4 b.svg --video c.mp4 --style binary --digit-grid-min 200", "--digit-grid-min が");
        err("a.png b.svg --shape digit --digit-set 01 --digit-order 012", "--digit-set にありません");
        err("a.png b.svg --shape digit --digit-set 01 --digit-order pi", "10 字全部");
        // 埋める文（GDR-IO-025）
        let o = args("a.png b.svg --shape digit --digit-message abc").unwrap();
        assert_eq!(o.digit_set.str("set"), "01");
        assert!(args("a.png b.svg --style binary --digit-message-file l.lrc").is_ok());
        assert!(args("a.mp4 b.svg --video c.mp4 --style binary --digit-message-file l.lrc --digit-message-offset -0.5").is_ok());
        err("a.png b.svg --shape digit --digit-message a --digit-message-file l.lrc", "一緒に使えません");
        err("a.png b.svg --shape digit --digit-message a --digit-order 01", "--digit-order は一緒に");
        err("a.png b.svg --shape digit --digit-message a --digit-set 012", "--digit-set は 01");
        err("a.png b.svg --shape digit --digit-message-file l.lrc --digit-message-offset 1", "--digit-message-offset は");
        err("a.mp4 b.svg --video c.mp4 --shape digit --digit-message a", "数字の格子");
        err("a.png b.svg --digit-message a", "--shape digit と一緒");
        err("a.png b.svg --style binary --digit-read x.svg", "それだけで使います");
        // 文字の格子（GDR-FIT-019）・テキスト（GDR-IO-026）
        let o = args("a.png b.svg --style aa").unwrap();
        assert_eq!((o.digit_set.str("chars").chars().count(), o.digit_set.num("grid"), o.digit_set.str("grid-pick")), (14, 60.0, "delta"));
        assert!(args("a.png b.svg --style binary --digit-chars ／＼").is_ok());
        assert!(args("a.png b.svg --style aa --digit-text t.txt --parts p.mp4").is_ok());
        assert!(args("a.png b.svg --style binary --digit-text t.txt").is_ok());
        err("a.png b.svg --style aa --digit-set 01", "作風 aa が --digit-chars を決めています");
        err("a.png b.svg --style aa --digit-order pi", "文字の格子");
        err("a.png b.svg --style aa --digit-message a", "文字の格子");
        let e = parse_args(["a.png", "b.svg", "--style", "aa", "--digit-chars", ""].map(String::from).into_iter()).unwrap_err();
        assert!(e.contains("1 字以上"), "{e}");
        // 文字の図形・random・文の順（GDR-FIT-020）
        assert!(args("a.png b.svg --shape digit --digit-chars ／＼").is_ok());
        assert!(args("a.png b.svg --shape digit --digit-chars ／＼ --digit-order random -n 1500 --parts p.mp4 --parts-ui stream").is_ok());
        assert!(args("a.png b.svg --shape digit --digit-order random --digit-set 01").is_ok());
        assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ -n 1500 --parts p.mp4").is_ok());
        assert!(args("a.png b.svg --shape digit --digit-order-file l.lrc").is_ok());
        err("a.png b.svg --shape digit --digit-chars ／＼ --digit-order pi", "free・random");
        err("a.png b.svg --shape digit --digit-chars ／＼ --digit-set 01", "文字の図形");
        err("a.png b.svg --shape digit --digit-grid 24 --digit-order random", "--digit-grid なし");
        err("a.png b.svg --style binary --digit-order random", "--digit-grid なし");
        err("a.png b.svg --shape digit --digit-order-text a --digit-order-file l.txt", "一緒に使えません");
        let e = parse_args(["a.png", "b.svg", "--shape", "digit", "--digit-order-text", ""].map(String::from).into_iter()).unwrap_err();
        assert!(e.contains("文が空"), "{e}");
        for a in ["--digit-order free", "--digit-set 01", "--digit-chars ab", "--digit-message x"] {
            err(&format!("a.png b.svg --shape digit --digit-order-text がんばれ {a}"), "文の順");
        }
        err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-grid 24", "--digit-grid・--digit-chars");
        err("a.png b.svg --style aa --digit-order-text がんばれ", "作風 aa");
        err("a.png b.svg --shape digit --digit-order-text がんばれ -n 1500 --parts p.mp4 --parts-hype --parts-hype-meter-digits on", "文の順");
        err("a.png b.svg --shape digit --digit-chars ab -n 1500 --parts p.mp4 --parts-hype --parts-hype-meter-digits on", "文字の図形");
        err("a.mp4 b.svg --video c.mp4 --shape digit --digit-order-text がんばれ", "文の順");
        // 読み方・補う図形（GDR-FIT-021）
        assert!(args("a.png b.svg --shape digit --digit-order-file x.bin --digit-order-file-as bytes --digit-order-file-max 4").is_ok());
        assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-fill ellipse,rect,triangle").is_ok());
        assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-fill repeat").is_ok());
        err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-file-as hex", "--digit-order-file と一緒");
        err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-file-max 4", "--digit-order-file と一緒");
        err("a.png b.svg --shape digit --digit-order-file x.bin --digit-order-file-as gzip", "--digit-order-file-as");
        // 数字の列のファイル（GDR-ANIM-040）: 読んで --digit-order の数字の列に移す
        let f = std::env::temp_dir().join(format!("kasane_digits_{}.txt", std::process::id()));
        std::fs::write(&f, "27182\n81828\n").unwrap();
        let fp = f.to_str().unwrap();
        let o = args(&format!("a.png b.svg --shape digit --digit-order-file {fp} --digit-order-file-as digits")).unwrap();
        assert_eq!(o.digit_set.str("order"), "2718281828");
        assert!(o.digit_set.is_given("order") && !o.digit_set.is_given("order-file") && !o.digit_set.is_given("order-file-as"));
        err(&format!("a.png b.svg --shape digit --digit-order-file {fp} --digit-order-file-as digits --digit-order pi"), "一緒に使えません");
        err(&format!("a.png b.svg --shape digit --digit-order-file {fp} --digit-order-file-as digits --digit-set 01"), "--digit-set");
        std::fs::write(&f, "2.718").unwrap();
        err(&format!("a.png b.svg --shape digit --digit-order-file {fp} --digit-order-file-as digits"), "数字でない字");
        std::fs::remove_file(&f).unwrap();
        err("a.png b.svg --shape digit --digit-order-file-as digits", "--digit-order-file と一緒");
        err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-fill digit", "digit は使えません");
        err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-fill circle", "--digit-order-fill");
        err("a.png b.svg --shape digit --digit-order pi --digit-order-fill ellipse", "文の順");
        // 顔文字で補う（GDR-FIT-022）
        assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-fill kaomoji --digit-order-fill-kaomoji-whole 10").is_ok());
        assert!(parse_args(["a.png", "b.svg", "--shape", "digit", "--digit-order-text", "がんばれ", "--digit-order-fill", "kaomoji", "--digit-order-fill-kaomoji", "(・∀・)　(´∀｀)"].map(String::from).into_iter()).is_ok());
        err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-fill-kaomoji (・∀・)", "kaomoji と一緒");
        err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-fill ellipse --digit-order-fill-kaomoji-whole 3", "kaomoji と一緒");
        err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-fill kaomoji,ellipse", "--digit-order-fill");
        let e = parse_args(["a.png", "b.svg", "--shape", "digit", "--digit-order-text", "a", "--digit-order-fill", "kaomoji", "--digit-order-fill-kaomoji", " 　"].map(String::from).into_iter()).unwrap_err();
        assert!(e.contains("一覧が空"), "{e}");
        err("a.mp4 b.svg --video c.mp4 --shape digit --digit-chars ab --digit-order random", "--digit-order");
        err("a.png b.svg --style aa --digit-chars ／／", "重なって");
        err("a.png b.svg --style aa --parts p.mp4 --parts-hype-meter-digits on", "文字の格子");
        err("a.png b.svg --shape digit --digit-text t.txt", "--digit-grid と一緒");
        err("a.png b.svg --shape digit --digit-text がんばれ", "--digit-order-text");
        assert!(args("a.mp4 b.svg --video c.mp4 --style aa --digit-text t.txt").is_ok());
        err("a.mp4 b.svg --video c.mp4 --style aa --digit-text c.mp4", "同じ名前");
        err("a.png b.svg --style aa --digit-text b.svg", "同じ名前");
        err("a.png b.svg --digit-chars ／", "--shape digit と一緒");
        // 部品箱の動画（GDR-ANIM-039）: 数字の格子は -n の上限で止めない（マスの数は割り付けの後で確かめる）
        assert!(args("a.png b.svg --style binary --digit-grid 48 --parts p.mp4 --parts-ui stream").is_ok());
        assert!(args("a.png b.svg --shape digit --digit-grid 24 --parts p.mp4 --parts-ui stream").is_ok());
        assert!(args("a.png b.svg --shape digit --digit-grid 24 -q max --parts p.mp4").is_ok());
        assert!(args("a.png b.svg --shape digit --parts p.mp4").unwrap_err().contains("6000 枚まで"));
    }

    #[test]
    fn video_grain_args() {
        let o = args("a.mp4 b.svg --video c.mp4").unwrap();
        assert_eq!(o.shapes, grain::DEFAULT_SHAPES);
        assert_eq!(args("a.mp4 b.svg --video c.mp4 -n 3000").unwrap().shapes, 3000);
        assert_eq!(args("a.mp4 b.svg --video c.mp4 --style mosaic").unwrap().shapes, 800);
        assert!(args("a.mp4 b.svg --video c.mp4 --video-grain 0:0.1,50%:1 --video-grain-steps 8 --video-renew 0").is_ok());
        let err = |s: &str, want: &str| {
            let e = args(s).unwrap_err();
            assert!(e.contains(want), "{s}: {e}");
        };
        err("a.mp4 b.svg", "--video か野火");
        err("a.png b.svg --video c.mp4", "入力は動画");
        err("a.mp4 b.svg --video-renew 0.5 --effect c.mp4 --effect-type wildfire", "--video と一緒に");
        err("a.mp4 b.svg --video c.mp4 --video-grain 0:2", "0〜1");
        err("a.mp4 b.svg --video c.mp4 --video-grain 5", "時刻:粒度");
        err("a.mp4 b.svg --video c.mp4 --colors 4", "--colors");
        err("a.mp4 b.svg --video c.mp4 --style poster", "--colors");
        assert_eq!(args("a.mp4 b.svg --video c.mp4 --style sketch").unwrap().shapes, 3000);
        assert_eq!(args("a.mp4 b.svg --video c.mp4 --style mono").unwrap().shapes, grain::DEFAULT_SHAPES);
        assert!(args("a.mp4 b.svg --video c.mp4 --palette ffffff,202020").is_ok());
        for st in ["woodcut", "icon", "comic", "stainedglass", "pixelart"] {
            err(&format!("a.mp4 b.svg --video c.mp4 --style {st}"), "--video と一緒には");
        }
        assert!(args("a.mp4 b.svg --video c.mp4 --style poster --palette ff0000,ffffff,000000").is_ok());
        err("a.mp4 b.svg --video c.mp4 --style pixelart --palette ff0000,ffffff", "格子");
        err("a.mp4 b.svg --video c.mp4 --style sketch --no-paper", "--no-paper");
        // 図形の数を持たない作風（1 枚の絵の既定のまま）は mono・sepia だけ（増えたら動画の既定が当たるか見直す。GDR-ANIM-038）
        let plain: Vec<&str> = STYLES.iter().filter(|st| st.n == PLAIN.n).map(|st| st.name).collect();
        assert_eq!(plain, ["mono", "sepia"]);
        err("a.mp4 b.svg --video c.mp4 --movie m.mp4", "--movie");
        err("a.mp4 b.svg --video c.mp4 --effect-video-start 1", "野火の動画の層");
        err("a.mp4 b.svg --video c.mp4 --aspect 9:16", "--aspect");
        err("a.mp4 b.svg --video c.mp4 --shape digit --digit-order pi", "--digit-order");
    }

    #[test]
    fn step_names() {
        assert_eq!(step_name("out.svg", 5), "out_5.svg");
        assert_eq!(step_name("a.svg.d/x.svg", 5), "a.svg.d/x_5.svg");
        assert_eq!(step_name("out", 5), "out_5");
        assert_eq!(layer_name("o/out.svg", "head"), "o/out_head.svg");
    }

    #[test]
    fn rgb_rounds() {
        assert_eq!(rgb([0.4, 0.5, 254.6]), "#0001ff");
        assert_eq!(rgb([255.0, 255.0, 255.0]), "#fff");
        assert_eq!(rgb([17.0, 34.0, 51.0]), "#123");
        assert_eq!(rgb([225.0, 195.0, 176.0]), "#e1c3b0");
        assert_eq!(num1(12.0), "12");
        assert_eq!(num1(-0.04), "0");
        assert_eq!(num1(3.25), format!("{:.1}", 3.25));
        assert_eq!(num1(-7.56), "-7.6");
        assert_eq!(num1(437.0), "437");
        let s = Shape { e: Geom::Ellipse(fit::Ellipse { x: 129.2, y: 75.8, rx: 104.9, ry: 437.0, a: 97.9f64.to_radians() }), color: [225.0, 195.0, 176.0], delta: 0.0 };
        assert_eq!(shape_svg_id(&s, "kd"), r##"<ellipse rx="104.9" ry="437" transform="translate(129.2 75.8) rotate(97.9)" fill="#e1c3b0"/>"##);
        let p = Shape { e: Geom::Tri([(1.0, 2.5), (3.0, 4.0), (5.0, 6.0)]), color: [17.0, 34.0, 51.0], delta: 0.0 };
        assert_eq!(shape_svg_id(&p, "kd"), r##"<polygon points="1,2.5 3,4 5,6" fill="#123"/>"##);
    }

    #[test]
    fn option_conflicts() {
        assert!(args("a b.svg --layers l.txt -n 5").unwrap_err().contains("層の設定"));
        assert!(args("a b.svg --layers l.txt --region r.txt").is_err());
        assert!(args("a b.svg --layers l.txt -e 10").unwrap_err().contains("-e"));
        assert!(args("a b.svg --preview p.html").unwrap_err().contains("--layers"));
        assert!(args("a b.svg --batch 0").is_err());
        assert!(args("a b.svg --shape 3").unwrap_err().contains("--shapes"));
        assert!(args("a b.svg --colors 4 --palette ff0000,00ff00").unwrap_err().contains("一緒"));
        assert!(args("a b.svg --colors 1").is_err());
        assert!(args("a b.svg --style nope").unwrap_err().contains("poster"));
        assert!(args("a b.svg --style poster --layers l.txt").unwrap_err().contains("--layers"));
        // スタイルは既定を決め、明示が勝つ
        let st = args("a b.svg --style poster").unwrap();
        assert_eq!((st.shapes, st.alpha, st.colors, st.min_r), (4500, 1.0, Some(6), Some(3.0)));
        let st = args("a b.svg --style poster -n 100 -a 0.5 --palette ff0000,0000ff").unwrap();
        assert_eq!((st.shapes, st.alpha, st.colors), (100, 0.5, None));
        assert_eq!(args("a b.svg --style placeholder").unwrap().size, Some(64.0));
        assert_eq!(args("a b.svg --style brush").unwrap().elong, 6.0);
        // 新しい作風（GDR-CLI-003）: 固定のパレットが入る。明示した色の数が勝つ
        assert_eq!(args("a b.svg --style sketch").unwrap().palette.map(|p| p.len()), Some(2));
        assert!(args("a b.svg --style sketch --colors 4").unwrap().palette.is_none());
        assert!(STYLES.iter().all(|st| STYLES.iter().filter(|t| t.name == st.name).count() == 1));
        // 地を透明に（GDR-IO-010）: 2 色の作風だけ・色の明示で止める
        assert_eq!(args("a b.svg --style blueprint --no-paper").unwrap().paper, Some(([31.0, 78.0, 140.0], [255.0, 255.0, 255.0])));
        assert!(args("a b.svg --no-paper").is_err());
        assert!(args("a b.svg --style poster --no-paper").is_err());
        assert!(args("a b.svg --style sketch --no-paper --colors 3").is_err());
        for st in ["stainedglass", "colorpencil", "neon", "pixelart"] {
            assert!(args(&format!("a b.svg --style {st} --no-paper")).is_err(), "{st}");
        }
        // 線画から始めるクイズ（GDR-ANIM-003）
        assert!(args("a b.svg --quiz q.mp4 --quiz-from lines").unwrap().quiz_lines);
        assert!(args("a b.svg --quiz-from lines").is_err());
        assert!(args("a b.svg --quiz q.mp4 --quiz-from dots").is_err());
        assert_eq!(args("a b.svg --quiz q.mp4 --quiz-from lines --quiz-color-len 1.5").unwrap().quiz_color_len, Some(1.5));
        assert!(args("a b.svg --quiz q.mp4 --quiz-color-len 1.5").is_err());
        assert!(args("a b.svg --quiz q.mp4 --quiz-from lines --quiz-color-len nan").is_err());
        assert!(args("a b.svg --quiz q.mp4 --quiz-from lines --quiz-color-len 4").is_err());
        // 部品箱の動画（GDR-ANIM-005・006）
        assert!(args("a b.svg --style mosaic --parts p.mp4").is_ok());
        assert!(args("a b.svg --parts p.mp4").unwrap_err().contains("6000 枚まで"));
        assert!(args("a b.svg --style mosaic -n 6000 --parts p.mp4").is_ok());
        assert!(args("a b.svg --style mosaic -n 6001 --parts p.mp4").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mov").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --layers l.txt").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-texts a,b,c").unwrap_err().contains("7"));
        // クイズの文言（GDR-IO-015）: 3 つ・空の席は空・前後の空白を削る・--quiz が要る
        assert_eq!(quiz_words(" 青い空 ,, 正解は？").unwrap(), ["青い空".to_string(), String::new(), "正解は？".to_string()]);
        assert!(quiz_words("a,b").unwrap_err().contains("今は 2 個"));
        assert!(quiz_words("a,b,c,d").is_err());
        assert!(args("a b.svg --quiz q.mp4 --quiz-texts a,,c").is_ok());
        assert!(args("a b.svg --quiz-texts a,b,c").unwrap_err().contains("--quiz と一緒"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-texts a,b,,,,c,d").is_ok());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-texts quiz --answer X").is_ok());
        assert!(args("a b.svg -n 2000 --parts-texts quiz").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-pause 0").unwrap().parts_pause == 0.0);
        assert!(args("a b.svg -n 2000 --answer X").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-avalanche").unwrap().parts_avalanche);
        assert!(args("a b.svg -n 2000 --parts-avalanche").is_err());
        // 雪崩にするか（GDR-ANIM-009）: 文言なし・自分の文言はいいえ、quiz ははい。指定が勝つ。順によらない
        let av = |s: &str| args(s).unwrap().parts_avalanche;
        assert!(!av("a b.svg -n 2000 --parts p.mp4"));
        assert!(av("a b.svg -n 2000 --parts p.mp4 --parts-texts quiz"));
        assert!(!av("a b.svg -n 2000 --parts p.mp4 --parts-texts a,b,c,d,e,f,g"));
        assert!(av("a b.svg -n 2000 --parts p.mp4 --parts-texts a,b,c,d,e,f,g --parts-avalanche"));
        assert!(!av("a b.svg -n 2000 --parts p.mp4 --parts-texts quiz --no-parts-avalanche"));
        assert!(!av("a b.svg -n 2000 --no-parts-avalanche --parts p.mp4 --parts-texts quiz"));
        assert!(!av("a b.svg -n 2000 --parts p.mp4 --no-parts-avalanche"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-avalanche --no-parts-avalanche").is_err());
        assert!(args("a b.svg -n 2000 --no-parts-avalanche").is_err());
        // 逆向きの型（GDR-ANIM-014）: 雪崩が既定・文言とは一緒に使えない・--parts が要る
        assert!(av("a b.svg -n 2000 --parts p.mp4 --parts-reverse"));
        assert!(!av("a b.svg -n 2000 --parts p.mp4 --parts-reverse --no-parts-avalanche"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-reverse --parts-texts quiz").is_err());
        assert!(args("a b.svg -n 2000 --parts-reverse").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-reverse --aspect 16:9").is_ok());
        // クイズの演出（GDR-ANIM-016）: 雪崩が既定・--parts が要る・逆向きとは誤り・--answer が通る・7 つの数はそのまま
        let pq = |s: &str| args(s).unwrap().parts_quiz;
        assert!(pq("a b.svg -n 2000 --parts p.mp4 --parts-quiz") && av("a b.svg -n 2000 --parts p.mp4 --parts-quiz"));
        assert!(pq("a b.svg -n 2000 --parts p.mp4 --parts-texts quiz"));
        assert!(pq("a b.svg -n 2000 --parts p.mp4 --parts-quiz --parts-texts quiz"));
        assert!(!pq("a b.svg -n 2000 --parts p.mp4 --parts-texts a,b,c,d,e,f,g"));
        assert!(!av("a b.svg -n 2000 --parts p.mp4 --parts-quiz --no-parts-avalanche"));
        assert!(args("a b.svg -n 2000 --parts-quiz").unwrap_err().contains("--parts と一緒"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-reverse --parts-quiz").unwrap_err().contains("全画面"));
        // はじけるのありなし（GDR-ANIM-022）: 既定はあり・両方は誤り・--parts が要る
        assert_eq!(args("a b.svg -n 2000 --parts p.mp4").unwrap().parts_burst, None);
        assert_eq!(args("a b.svg -n 2000 --parts p.mp4 --parts-quiz --no-parts-burst").unwrap().parts_burst, Some(false));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-reverse --no-parts-burst").is_ok());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-burst --no-parts-burst").is_err());
        assert!(args("a b.svg --no-parts-burst").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-quiz --answer X").is_ok());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-quiz --parts-texts a,b,c").unwrap_err().contains("7"));
        // 部品の出し方（--parts-ui box|stream。GDR-FIT-016 の追記）
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui stream").unwrap().parts_stream);
        assert!(!args("a b.svg -n 2000 --parts p.mp4 --parts-ui box").unwrap().parts_stream);
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui belt").unwrap_err().contains("box"));
        assert!(args("a b.svg -n 2000 --parts-ui stream").unwrap_err().contains("--parts と一緒"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui shot").unwrap().parts_shot);
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-shot-build 30").unwrap_err().contains("--parts-ui shot"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui shot --parts-hype").unwrap_err().contains("--parts-hype"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui shot --parts-stream-build 30").unwrap_err().contains("--parts-ui stream"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-stream-build 30").unwrap_err().contains("--parts-ui stream"));
        // 演出の台本（GDR-ANIM-040）
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui stream --parts-script pi-feynman --parts-script none").is_ok());
        // 開始時の下地（GDR-FIT-025）: 色の下地・効かないオプションは誤り
        assert!(args("a b.svg --ground #102030").is_ok());
        assert!(args("a b.svg -n 2000 --ground 102030 --parts p.mp4").is_ok());
        assert!(args("a b.svg --ground 102030 --layers l.txt").unwrap_err().contains("--layers"));
        assert!(args("a b.svg --ground 102030 --ground-fit cover").unwrap_err().contains("画像・動画"));
        assert!(args("a b.svg --ground 102030 --ground-at end").unwrap_err().contains("動画の下地"));
        assert!(args("a b.svg -n 2000 --ground 102030 --parts p.mp4 --ground-fade 3").unwrap_err().contains("--parts"));
        assert!(args("a b.svg --ground-fade-start 1").unwrap_err().contains("背景を消す"));
        assert!(args("a b.svg --ground 102030 --ground 203040").unwrap_err().contains("2 回"));
        // 画像・動画の下地の 2 つの形（フェードの形・残す形）と組み合わせ
        let ok = |x: &str| assert!(args(x).is_ok(), "{x}: {:?}", args(x).err());
        let ng = |x: &str, m: &str| {
            let e = args(x).unwrap_err();
            assert!(e.contains(m), "{x}: {e}");
        };
        ok("a b.svg --ground g.png --ground-fit contain");
        ok("a b.svg -n 2000 --ground g.png --parts p.mp4 --ground-fade-start 1 --ground-fade-curve linear");
        ok("a b.svg -n 2000 --ground g.png --parts p.mp4 --ground-fade 0 --ground-margin-fade 0");
        ok("a b.svg -n 2000 --ground g.mp4 --ground-at 3.5 --parts p.mp4 --parts-ui stream --ground-ui-in 1");
        ng("a b.svg --ground g.png --ground-fade 0", "--parts");
        ng("a b.svg -n 2000 --ground g.png --parts p.mp4 --ground-margin-fade 1", "--ground-fade 0");
        ng("a b.svg -n 2000 --ground g.png --parts p.mp4 --ground-fade 0 --ground-fade-start 1", "背景を消す");
        ng("a b.svg -n 2000 --ground g.png --parts p.mp4 --ground-ui-in 1", "ストリーム UI");
        ng("a b.svg -n 2000 --ground g.png --parts p.mp4 --parts-reverse", "--parts-reverse");
        ng("a b.svg --ground g.png -e 100", "-e");
        ng("a b.svg --ground g.png --shape digit --digit-grid 24", "格子");
        ok("a b.svg -n 2000 --ground g.png --parts p.mp4 -e 100");
        ng("a b.svg --ground g.png --ground-at end", "動画の下地");
        // オプションのファイル（GDR-CLI-006）
        let f = std::env::temp_dir().join(format!("kasane_args_{}.txt", std::process::id()));
        std::fs::write(&f, "\u{feff}# e の見本\n--shape digit   # 数字\n-n 600\n--parts-stream-mark-color \"#ff3b30\" #ffffff は語の頭の # なのでコメント\n--title \"何の絵？ ~/x\" ~/out.mp4 \"~/q\"\n").unwrap();
        let fp = f.to_str().unwrap().to_string();
        let (v, files) = expand_args(["a.png".to_string(), "--args".into(), fp.clone(), "b.svg".into()].into_iter()).unwrap();
        let home = std::env::var("HOME").unwrap();
        assert_eq!(v, ["a.png", "--shape", "digit", "-n", "600", "--parts-stream-mark-color", "#ff3b30", "--title", "何の絵？ ~/x", &format!("{home}/out.mp4"), "~/q", "b.svg"]);
        assert_eq!(files, [fp.clone()]);
        std::fs::write(&f, "--args x.txt\n").unwrap();
        assert!(expand_args(["--args".to_string(), fp.clone()].into_iter()).unwrap_err().contains("入れ子"));
        std::fs::write(&f, "--title \"x\n").unwrap();
        assert!(expand_args(["--args".to_string(), fp.clone()].into_iter()).unwrap_err().contains("1 行目"));
        // コマンドと同じ扱い: 同じ表のオプションを 2 回書けば誤り
        std::fs::write(&f, "--shape digit --digit-font HiraginoSans-W8\n").unwrap();
        let (code, msg) = run_args(["a.png".to_string(), "b.svg".into(), "--args".into(), fp.clone(), "--digit-font".into(), "X".into()].into_iter());
        assert!(code == 2 && msg.contains("2 回") && msg.contains("--args で読んだ"), "{msg}");
        std::fs::remove_file(&f).unwrap();
        assert!(args("a b.svg -n 2000 --parts-script pi-feynman").unwrap_err().contains("--parts と一緒"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui shot --parts-script pi-feynman").unwrap_err().contains("撃ち込む UI"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-script ./ない台本.txt").unwrap_err().contains("pi-feynman"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui stream --parts-stream-mark off").unwrap_err().contains("数字の図形"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui stream --parts-hype").unwrap_err().contains("--parts-hype"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-stream").is_err());
        // 刺激の演出（GDR-ANIM-028）: --parts が要る・--parts-hype-* は --parts-hype が要る・逆向きとは誤り・範囲・既定の値を書いても同じ設定
        let hy = |s: &str| args(s).map(|o| o.hype.then(|| hype::Hype::from(&o.hype_set)));
        assert!(hy("a b.svg -n 2000 --parts-hype").unwrap_err().contains("--parts と一緒"));
        assert!(hy("a b.svg -n 2000 --parts p.mp4 --parts-hype-pop 2").unwrap_err().contains("--parts-hype と一緒"));
        assert!(hy("a b.svg -n 2000 --parts p.mp4 --parts-reverse --parts-hype").unwrap_err().contains("--parts-reverse"));
        assert!(hy("a b.svg -n 2000 --parts p.mp4 --parts-hype --parts-hype-pop 9").is_err());
        assert!(hy("a b.svg -n 2000 --parts p.mp4 --parts-hype --parts-hype-rank a,b").is_err());
        assert!(hy("a b.svg -n 2000 --parts p.mp4 --parts-hype --parts-hype-nothing 1").unwrap_err().contains("知らない"));
        assert_eq!(hy("a b.svg -n 2000 --parts p.mp4").unwrap(), None);
        let d = hy("a b.svg -n 2000 --parts p.mp4 --parts-quiz --parts-hype").unwrap().unwrap();
        assert_eq!(hy("a b.svg -n 2000 --parts p.mp4 --parts-hype --parts-hype-shake 2.5").unwrap().unwrap().shake, 2.5);
        // 表の全部のオプションを既定の値で書くと、書かないのと同じ設定（表と既定がそろっていることの確かめ）
        let all: String = hype::SPECS
            .iter()
            .map(|x| {
                let v = match &x.ty {
                    opts::Ty::Num(_, _, d) => d.to_string(),
                    opts::Ty::NumOr(..) | opts::Ty::NumsOr(..) => unreachable!(),
                    opts::Ty::Choice(_, d) | opts::Ty::Text(d) | opts::Ty::Color(d) | opts::Ty::Colors(d) | opts::Ty::List(_, d) | opts::Ty::Nums(_, _, d) | opts::Ty::Words(_, d) | opts::Ty::ColorsAuto(d) => d.replace(' ', "\u{1}"),
                };
                format!(" {}{} {v}", hype::PREFIX, x.name)
            })
            .collect();
        let mut it = format!("a b.svg -n 2000 --parts p.mp4 --parts-quiz --parts-hype{all}").split_whitespace().map(|w| w.replace('\u{1}', " ")).collect::<Vec<_>>().into_iter();
        let o = parse_args(&mut it).unwrap();
        assert_eq!(hype::Hype::from(&o.hype_set), d);
        assert!(usage().contains("--parts-hype-confetti-wind"));
        // 合図の表（GDR-ANIM-029）: --parts が要る・書き先と書かないは一緒に使えない・逆向きでは使えない（--no-parts-cues は通る）
        assert!(args("a b.svg --parts-cues c.txt").unwrap_err().contains("--parts と一緒"));
        assert!(args("a b.svg --parts-cues-merge 0.2").unwrap_err().contains("--parts と一緒"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-cues c.txt --no-parts-cues").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-reverse --parts-cues-full 5").unwrap_err().contains("逆向き"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-reverse --no-parts-cues").is_ok());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-cues-big-to 7").is_err());
        let cc = |x: &str| parts::CueCfg::from(&args(&format!("a b.svg -n 2000 --parts p.mp4 {x}")).unwrap().cue_set);
        assert_eq!(cc(""), cc("--parts-cues-merge 0.08 --parts-cues-merge-av 0.1 --parts-cues-full 20 --parts-cues-big-to 2 --parts-cues-digits 2"));
        // 効果音（GDR-IO-018）: --parts が要る・*-* は --parts-se が要る・下げは曲が要る・逆向きとは使えない・書き方の誤り
        let ps = "a b.svg -n 2000 --parts p.mp4";
        assert!(args("a b.svg --parts-se land=a.wav").unwrap_err().contains("--parts と一緒"));
        assert!(args(&format!("{ps} --parts-se-volume 0.5")).unwrap_err().contains("--parts-se と一緒"));
        assert!(args(&format!("{ps} --parts-se land=a.wav --parts-se-duck 0.3")).unwrap_err().contains("--parts-music と一緒"));
        assert!(args(&format!("{ps} --parts-se land=a.wav --parts-music m.wav --parts-se-duck 0.3")).is_ok());
        assert!(args(&format!("{ps} --parts-se land=a.wav --parts-music m.wav --parts-se-duck boom=0.3")).is_err());
        assert!(args(&format!("{ps} --parts-reverse --parts-se land=a.wav")).unwrap_err().contains("逆向き"));
        assert!(args(&format!("{ps} --parts-se land=a.wav,land=b.wav")).is_err());
        assert!(args(&format!("{ps} --parts-se land=a.wav --parts-audio-rate 44100")).is_ok());
        let sc = |x: &str| audio::SeCfg::from(&args(&format!("{ps} --parts-se land=a.wav {x}")).unwrap().se_set).unwrap();
        assert_eq!(sc(""), sc("--parts-se-volume 1 --parts-se-land-min 0.4 --parts-se-voices 8 --parts-se-voice-fade 0.01 --parts-se-pick cycle --parts-se-seed 0 --parts-se-fade-out 0.3"));
        // ジングル（GDR-IO-019）: --parts が要る・*-* と extend はジングルが要る・extend-max は extend が要る・下げと戻さないは曲が要る・逆向きは open と end だけ
        let pj = "a b.svg -n 2000 --parts p.mp4";
        assert!(args("a b.svg --parts-jingle open=a.wav").unwrap_err().contains("--parts と一緒"));
        assert!(args(&format!("{pj} --parts-jingle-extend")).unwrap_err().contains("--parts-jingle と一緒"));
        assert!(args(&format!("{pj} --parts-jingle open=a.wav --parts-jingle-extend-max 5")).unwrap_err().contains("--parts-jingle-extend と一緒"));
        assert!(args(&format!("{pj} --parts-jingle open=a.wav --parts-jingle-duck 0.3")).unwrap_err().contains("--parts-music と一緒"));
        assert!(args(&format!("{pj} --parts-jingle open=a.wav --parts-music m.wav --parts-jingle-stop-music reveal --parts-jingle-duck reveal=0.3")).is_ok());
        assert!(args(&format!("{pj} --parts-jingle open=a.wav --parts-music m.wav --parts-jingle-stop-music middle")).is_err());
        assert!(args(&format!("{pj} --parts-reverse --parts-jingle open=a.wav,end=b.wav")).is_ok());
        assert!(args(&format!("{pj} --parts-reverse --parts-jingle reveal=a.wav")).unwrap_err().contains("reveal"));
        assert!(args(&format!("{pj} --parts-reverse --parts-jingle open=a.wav --parts-jingle-extend")).is_err());
        assert!(args(&format!("{pj} --parts-jingle open=a.wav --parts-audio-rate 44100")).is_ok());
        let jc = |x: &str| audio::JingleCfg::from(&args(&format!("{pj} --parts-jingle open=a.wav {x}")).unwrap().jingle_set).unwrap();
        assert_eq!(jc(""), jc("--parts-jingle-volume 1 --parts-jingle-switch-fade 0.1 --parts-jingle-fade-out 0.3 --parts-jingle-index 0 --parts-jingle-pick cycle --parts-jingle-seed 0"));
        assert_eq!((jc("").duck, jc("").attack, jc("").release), ([0.0; 5], [0.2; 5], [0.5; 5]));
        // はまる音を図形から作る（GDR-IO-020）: --parts-se-synth-* は synth が要る・high < 2 low は誤り・既定の値を書いても同じ
        let py = "a b.svg -n 2000 --parts p.mp4";
        assert!(args(&format!("{py} --parts-se land=a.wav --parts-se-synth-high 500")).unwrap_err().contains("synth"));
        assert!(args(&format!("{py} --parts-se big=synth --parts-se-synth-high 500 --parts-se-synth-key G")).is_ok());
        assert!(args(&format!("{py} --parts-se land=synth --parts-se-synth-low 400 --parts-se-synth-high 600")).is_err());
        assert!(args(&format!("{py} --parts-se land=synth --parts-se-synth-key H")).is_err());
        let yc = |x: &str| synth::SynthCfg::from(&args(&format!("{py} --parts-se land=synth {x}")).unwrap().synth_set).unwrap();
        assert_eq!(yc(""), yc("--parts-se-synth-ref-freq 330 --parts-se-synth-size-exp 0.5 --parts-se-synth-low 110 --parts-se-synth-high 660 --parts-se-synth-scale major-penta --parts-se-synth-key C --parts-se-synth-modes 6 --parts-se-synth-split 0.25 --parts-se-synth-aspect-max 4 --parts-se-synth-bright 1 --parts-se-synth-sat 1 --parts-se-synth-decay 0.5 --parts-se-synth-decay-size 0.3 --parts-se-synth-pan 0.7"));
        // まとめて書く語と音無し（GDR-IO-021）: 束のオプションはまとめた synth でも通る
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-se synth --parts-se-fanfare-key G --parts-se-drumroll-len 2 --parts-se-whoosh-pan 0.5 --parts-se-synth-high 500").is_ok());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-se synth,reveal=none --parts-se-fanfare-key G").unwrap_err().contains("reveal か finale"));
        // 完成形に重ねる文字（GDR-ANIM-030）
        assert!(args("a b.svg --parts-finale-cta").unwrap_err().contains("--parts と一緒"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-reverse --parts-finale-cta").unwrap_err().contains("逆向き"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-finale-text-pos top").unwrap_err().contains("一緒に"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-finale-text a --parts-finale-text-size 64,40").is_ok());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-finale-text a --parts-finale-text-size 64,400").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-finale-cta --parts-finale-text-weight w8,w7").is_err());
        let ft = args("a b.svg -n 2000 --parts p.mp4 --parts-finale-cta --parts-finale-text 追加 --parts-finale-text-size 64,40").unwrap();
        assert_eq!(finale_rows(&ft).len(), 3);
        // 箱の音（GDR-IO-021）: --parts-se-whoosh-* は box の synth が要る
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-se reveal=synth --parts-se-whoosh-len 0.3").unwrap_err().contains("box"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-se box=synth --parts-se-whoosh-pan 0.6").is_ok());
        // ドラムロール（GDR-IO-021）: --parts-se-drumroll-* は charge の synth が要る
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-se reveal=synth --parts-se-drumroll-len 2").unwrap_err().contains("charge"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-se charge=synth --parts-se-drumroll-len 2 --parts-se-drumroll-pitch 220").is_ok());
        // 答えのジャジャーン（GDR-IO-021）: --parts-se-fanfare-* は reveal か finale の synth が要る・既定の値を書いても同じ
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-se land=synth --parts-se-fanfare-len 2").unwrap_err().contains("reveal か finale"));
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-se reveal=synth --parts-se-fanfare-octave 0.5").is_err());
        let fc = |x: &str| synth::FanfareCfg::from(&args(&format!("a b.svg -n 2000 --parts p.mp4 --parts-se finale=synth {x}")).unwrap().fanfare_set).unwrap();
        assert_eq!(fc(""), fc("--parts-se-fanfare-key C --parts-se-fanfare-octave 0 --parts-se-fanfare-len 2.6 --parts-se-fanfare-tone 0.55 --parts-se-fanfare-crash 1 --parts-se-fanfare-kick 1 --parts-se-fanfare-blat 1 --parts-se-fanfare-end 1"));
        // 差し込む曲（GDR-IO-017）: --parts が要る・*-* は --parts-music が要る・ループの値はループが要る・抑えの組み合わせ
        let pm = "a b.svg -n 2000 --parts p.mp4";
        assert!(args("a b.svg --parts-music m.wav").unwrap_err().contains("--parts と一緒"));
        assert!(args(&format!("{pm} --parts-music-volume 0.5")).unwrap_err().contains("--parts-music と一緒"));
        assert!(args(&format!("{pm} --parts-music-loop")).unwrap_err().contains("--parts-music と一緒"));
        assert!(args(&format!("{pm} --parts-audio-limit 0.8")).unwrap_err().contains("どれかと一緒"));
        assert!(args(&format!("{pm} --parts-music m.wav --parts-music-loop-end 9")).unwrap_err().contains("--parts-music-loop と一緒"));
        assert!(args(&format!("{pm} --parts-music m.wav --parts-audio-limiter soft --parts-audio-release 0.3")).unwrap_err().contains("lookahead のときだけ"));
        assert!(args(&format!("{pm} --parts-music m.wav --parts-music-loop --parts-music-start 5 --parts-music-loop-end 4")).unwrap_err().contains("より後"));
        assert!(args(&format!("{pm} --parts-music m.wav --parts-music-volume 3")).is_err());
        assert!(args(&format!("{pm} --parts-music m.wav --parts-audio-rate 22050")).is_err());
        assert!(args(&format!("{pm} --parts-reverse --parts-music m.wav --parts-music-loop --parts-audio-limiter clip")).is_ok());
        // 既定の値を書いても、書かないのと同じ設定（fade-in は start で既定が変わる）
        let mu = |s: &str| { let o = args(&format!("{pm} --parts-music m.wav {s}")).unwrap(); (audio::music(&o.music_set, o.music_loop), audio::common(&o.audio_set)) };
        let d = mu("");
        assert_eq!(mu("--parts-music-start 0 --parts-music-volume 0.8 --parts-music-fade-in 0 --parts-music-fade-out 2 --parts-music-fade-curve sine --parts-music-delay 0 --parts-audio-rate 48000 --parts-audio-channels 2 --parts-audio-bitrate 192 --parts-audio-limiter lookahead --parts-audio-limit 0.9 --parts-audio-lookahead 0.005 --parts-audio-release 0.2"), d);
        assert_eq!((d.0.fade_in, mu("--parts-music-start 3").0.fade_in, mu("--parts-music-start 3 --parts-music-fade-in 1").0.fade_in), (0.0, 0.3, 1.0));
        let lp = mu("--parts-music-loop");
        assert!(lp.0.looped && lp.0.loop_end.is_none() && lp.0.xfade == 0.5 && lp.0.xfade_sine);
        assert_eq!(d.1, (audio::Fmt { rate: 48000, ch: 2 }, 192_000, audio::Limiter::Lookahead { limit: 0.9, look: 0.005, release: 0.2 }));
        assert!(usage().contains("--parts-music-loop-xfade-curve") && usage().contains("--parts-audio-release"));
        let hide = |s: &str| hides_last_text(&args(s).unwrap());
        assert!(hide("a b.svg -n 2000 --parts p.mp4 --parts-quiz --parts-texts a,b,c,d,e,f,g"));
        assert!(!hide("a b.svg -n 2000 --parts p.mp4 --parts-quiz --parts-texts a,b,c,d,e,f,"));
        assert!(!hide("a b.svg -n 2000 --parts p.mp4 --parts-quiz --parts-texts quiz"));
        assert!(!hide("a b.svg -n 2000 --parts p.mp4 --parts-texts a,b,c,d,e,f,g"));
        // エフェクト（GDR-ANIM-017）: .mp4・--effect が要る・種類・量と長さの範囲・--layers と --morph とは誤り・--aspect が効く
        assert!(args("a b.svg --effect e.mp4").is_ok());
        assert!(args("a b.svg --effect e.mov").is_err());
        assert!(args("a b.svg --effect-wind 90").unwrap_err().contains("--effect と一緒"));
        assert!(args("a b.svg --effect e.mp4 --effect-type hail").unwrap_err().contains("sakura"));
        // 族で使わない範囲・色は誤り。風・量は通す（GDR-ANIM-018）
        assert!(args("a b.svg --effect e.mp4 --effect-type snow --effect-region r.txt").unwrap_err().contains("snow は --effect-region"));
        assert!(args("a b.svg --effect e.mp4 --effect-type snow --effect-color ffffff").unwrap_err().contains("--effect-color"));
        assert!(args("a b.svg --effect e.mp4 --effect-type mirage --effect-color ffffff").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type confetti --effect-color ff0000,00ff00").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type stars --effect-region r.txt --effect-wind 90 --effect-dim 0.5").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-dim 1.5").is_err());
        assert!(args("a b.svg --effect-dim 0.5").is_err());
        // 竜巻の足元（GDR-ANIM-020）: 3 種類だけ・形・崩す族は範囲と色を使わない
        assert!(args("a b.svg --effect e.mp4 --effect-type tornado-away --effect-at 30,40.5").unwrap().effect_at == Some((30.0, 40.5)));
        // 黒い穴（GDR-ANIM-041）: 値は blackhole のときだけ・長さが足りなければ誤り
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-away --effect-at 30,40 --effect-hole-spin -0.2").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type tornado-away --effect-hole-spin 0.2").is_err());
        assert!(args("a b.svg --effect-hole-spin 0.2").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-build --effect-len 10 --effect-hole-fade 8").is_err());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type blackhole-away").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-away --effect-hole-color 112233 --effect-hole-order far").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-away --effect-hole-trail golden --effect-hole-trail-angle 30").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-away --effect-hole-trail-angle 30").is_err());
        // 動いて組み上げ直す（GDR-ANIM-043）: --effect-at は 2 回まで・move はこの種類だけ・既定の長さ 24 で通り、10 では足りない
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-at 10,20 --effect-at 50,20 --effect-hole-move 3").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-at 10,20 --effect-at 50,20 --effect-at 5,5").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-away --effect-at 10,20 --effect-at 50,20").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-away --effect-hole-move 3").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-len 11").is_err());
        // 重ねる流れ（GDR-ANIM-044）: 既定は 11.5 秒から・lag は overlap だけ・うねりと筋は blackhole-move だけ
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-len 12").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-lag 6 --effect-hole-snake-amp 0.2 --effect-hole-streak 0.8").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-lag 4").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-flow sequential --effect-hole-lag 6").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-away --effect-hole-streak 0.5").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-flow sequential --effect-len 14").is_err());
        // 2 枚目（GDR-ANIM-045）: blackhole-move だけ・to-shape と to-n は to と・--movie などとは使えない・digit は使えない
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-to c.png --effect-hole-to-shape triangle --effect-hole-to-n 500").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-away --effect-hole-to c.png").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-to-shape triangle").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-to c.png --movie m.mp4").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-to c.png --effect-hole-to-shape digit").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-to c.png --effect-hole-to-n 10.5").is_err());
        // 1 枚目の窓（GDR-ANIM-046）: to のときだけ・短すぎれば誤り
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-to c.png --effect-hole-suck 0.4").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-hole-suck 0.4").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type blackhole-move --effect-len 12 --effect-hole-to c.png --effect-hole-suck 0.2").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type tornado --effect-at 30,40").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type sakura --effect-at 30,40").unwrap_err().contains("--effect-at"));
        assert!(args("a b.svg --effect e.mp4 --effect-type tornado-build --effect-at 30").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type tornado-away --effect-region r.txt").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type tornado-away --effect-color ffffff").is_err());
        assert!(args("a b.svg --effect-at 1,2").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type sakura --effect-wind 45 --effect-amount 2 --effect-len 20 --effect-color f4c6d4").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-amount 6").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-len 9").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-color xyz").is_err());
        assert!(args("a b.svg --effect e.mp4 --layers l.txt").is_err());
        // 透明（GDR-ANIM-021）: .mov が要る・揺らす族と崩す族は誤り・--effect が要る
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type snow").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-alpha").is_err());
        assert!(args("a b.svg --effect e.mov").is_err());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type ripple").is_err());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type tornado-away").is_err());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type sand").is_ok());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type sand-away --effect-slide none").is_ok());
        assert!(args("a b.svg --effect-alpha").is_err());
        // そよぐ（GDR-ANIM-027）
        assert_eq!(args("a b.svg --effect e.mp4 --effect-type sway --effect-sway d8665e:speed=0.75 --effect-sway 2f8597,3f95a0:amp=1.2").unwrap().effect_sway.len(), 2);
        assert!(args("a b.svg --effect e.mp4 --effect-type sway --effect-color d8665e").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type sway").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type snow --effect-sway d8665e").is_err());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type sway --effect-color d8665e").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type sway --effect-color d8665e --effect-sway 2f8597").is_err());
        // 枚数（GDR-ANIM-025）
        assert_eq!(args("a b.svg --effect e.mp4 --effect-type leaves --effect-count 200").unwrap().effect_count, Some(200));
        assert!(args("a b.svg --effect e.mp4 --effect-type leaves --effect-count 0").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type leaves --effect-count 10001").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type snow --effect-count 100").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type leaves --effect-count 100 --effect-amount 2").is_err());
        // 砂の流れ（GDR-ANIM-023）
        assert_eq!(args("a b.svg --effect e.mp4 --effect-type sand --effect-slide none").unwrap().effect_slide, Some((0.0, 0.0)));
        assert_eq!(args("a b.svg --effect e.mp4 --effect-type sand --effect-slide 270").unwrap().effect_slide, Some((270.0, SLIDE_SPEED)));
        assert_eq!(args("a b.svg --effect e.mp4 --effect-type sand-away --effect-slide 45,0.2").unwrap().effect_slide, Some((45.0, 0.2)));
        assert!(args("a b.svg --effect e.mp4 --effect-type snow --effect-slide 180").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type petals --effect-slide 180").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type sand --effect-slide 180,0.8").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type sand --effect-slide left").is_err());
        // 野火（GDR-ANIM-031）: --effect-fire-* は野火と --effect と一緒に・範囲・整数・ground は wildfire-away・長さの組・透明・使わない指定
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire-away --effect-fire-ground 202020 --effect-fire-spots 5 --effect-at 10,20 --effect-color 3080ff").is_ok());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type wildfire").is_ok());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type wildfire-away").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-alpha --effect-type wildfire").is_err());
        assert!(args("a b.svg --effect-fire-burn 1").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type sand --effect-fire-burn 1").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-burn 4").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-spots 2.5").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-ground 202020").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-ground zz").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-len 10 --effect-fire-char 5").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-len 20 --effect-fire-char 5").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-slide none").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-region r.txt").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-burn 1 --effect-fire-burn 1").is_err());
        assert_eq!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-flame 1").unwrap().fire_set.num("flame"), 1.0);
        // 炎の色と動き（GDR-ANIM-033）
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-palette natural,blue --effect-fire-core-color auto,ffffff --effect-color ff0000,00ff00").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-palette red").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-deep-color autox").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-gust 2").is_err());
        // 動画の層（GDR-ANIM-036）: 入力の動画は野火だけ・--effect-video-* は動画の層が要る・音の値・透明と音
        assert!(args("a.mp4 b.svg --effect e.mp4 --effect-type wildfire").is_ok());
        assert!(args("a.MOV b.svg --effect e.mp4 --effect-type sand").unwrap_err().contains("野火"));
        assert!(args("a.mp4 b.svg").unwrap_err().contains("野火"));
        assert!(args("a.png b.svg --effect e.mp4 --effect-type wildfire --effect-video-start 3").unwrap_err().contains("動画の層"));
        assert!(args("a.png b.svg --effect e.mp4 --effect-type wildfire --effect-under u.mp4 --effect-video-start 3,0 --effect-video-from start").is_ok());
        assert!(args("a.mp4 b.svg --effect e.mp4 --effect-type wildfire --effect-video-audio loud").is_err());
        assert!(args("a.mp4 b.svg --effect e.mp4 --effect-type wildfire --effect-video-audio 2").unwrap_err().contains("層 2"));
        assert!(args("a.mp4 b.svg --effect e.mov --effect-alpha --effect-type wildfire --effect-video-audio 0").unwrap_err().contains("透明"));
        // 差し込む音と合図の表（GDR-IO-023・024）。作った音のオプションは消した
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-se burn=f.wav,ignite=m.wav@0.5 --effect-fire-se-follow 0.5 --effect-fire-cues on").is_ok());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type wildfire --effect-fire-se burn=f.wav").unwrap_err().contains("透明"));
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type wildfire --effect-fire-cues on").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-se smoke=f.wav").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type sand --effect-fire-se burn=f.wav").is_err());
        for gone in ["--effect-fire-sound synth", "--effect-fire-crackle 1", "--effect-fire-roar 1"] {
            assert!(args(&format!("a b.svg --effect e.mp4 --effect-type wildfire {gone}")).is_err(), "{gone}");
        }
        // 燃え方の型（GDR-ANIM-035）
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-style paper --effect-fire-burn 0.6").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-style cloth").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-scorch 2").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type sand --effect-fire-style paper").is_err());
        // 下に現れる絵（GDR-ANIM-031 の追記）
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-under u.png").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire-away --effect-under u.png").is_ok());
        assert!(args("a b.svg --effect-under u.png").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type sand --effect-under u.png").is_err());
        assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type wildfire --effect-under u.png").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire-away --effect-under u.png --effect-fire-ground 101010").is_err());
        // 燃え広がる時間（GDR-ANIM-031 の追記）
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-spread 25").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-spread 25 --effect-len 20").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-spread 55").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-spread 55 --effect-under a.png --effect-under b.png --effect-under c.png").is_err());
        // 段（GDR-ANIM-032）
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-under a.png --effect-under b.png --effect-fire-spread 25,15 --effect-fire-hold 1,2 --effect-at 1,2 --effect-at 3,4").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-under a.png --effect-fire-last burn").is_ok());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-last keep2").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-spread 25,2").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire-away --effect-under a.png --effect-fire-ground 101010").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire-away --effect-under a.png --effect-fire-ground 101010 --effect-fire-last burn").is_ok());
        assert!(args(&format!("a b.svg --effect e.mp4 --effect-type wildfire{}", " --effect-under a.png".repeat(9))).is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type sand --effect-at 1,2 --effect-at 3,4").is_err());
        assert!(args("a b.svg --effect e.mp4 --effect-type wildfire --effect-fire-spread 2").is_err());
        assert!(args("a b.svg --effect b.svg").is_err());
        assert!(args("a b.svg --effect e.mp4 --quiz e.mp4").is_err());
        assert!(args("a b.svg --effect e.mp4 --aspect 9:16").is_ok());
        // 題（GDR-ANIM-015）: --parts でも使える・逆向きとは誤り
        assert!(args("a b.svg -n 2000 --parts p.mp4 --title 上|下").is_ok());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-reverse --title 上").is_err());
        assert!(args("a b.svg --title 上").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --title |").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --title 上|中|下").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --quiz q.mp4 --parts-reverse --title 上").is_ok());
        // 部品箱の画面の比（GDR-ANIM-010）
        assert!(args("a b.svg -n 2000 --parts p.mp4 --aspect 16:9").is_ok());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --aspect 9:16").is_ok());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --aspect 1:1").is_err());
        assert!(args("a b.svg -n 2000 --parts p.mp4 --quiz q.mp4 --aspect 1:1").is_ok());
        assert_eq!(args("a b.svg").unwrap().elong, 1.0);
        assert!(args("a b.svg --quiz q.mov").unwrap_err().contains(".mp4"));
        assert!(args("a b.svg --aspect 9:16").unwrap_err().contains("動画"));
        assert!(args("a b.svg --movie m.mp4 --aspect 9:30").is_err());
        assert!(args("a b.svg --movie m.mp4 --aspect 9:x").is_err());
        assert_eq!(args("a b.svg --movie m.mp4 --aspect 4:5").unwrap().aspect, Some((4, 5)));
        assert!(args("a b.svg --camera c.mp4").unwrap_err().contains("--layers"));
        assert!(args("a b.svg --layers l.txt --preview-mode scroll").unwrap_err().contains("--preview"));
        assert!(args("a b.svg --layers l.txt --preview p.html --preview-mode wave").is_err());
        assert!(args("a b.svg --layers l.txt --preview p.html --preview-mode scroll").unwrap().scroll);
        assert!(args("a b.svg --layers l.txt --camera b.svg").is_err());
        assert!(args("a b.svg --layers l.txt --camera c.mp4 --aspect 9:16").is_ok());
        assert!(args("a b.svg --anim c.mp4").unwrap_err().contains("--layers"));
        assert!(args("a b.svg --layers l.txt --anim c.mov").is_err());
        assert!(args("a b.svg --layers l.txt --anim c.mp4 --camera c.mp4").is_err());
        assert!(args("a b.svg --layers l.txt --anim c.mp4 --aspect 1:1").is_ok());
        assert!(args("a b.svg --morph m.mp4").unwrap_err().contains("--to"));
        assert!(args("a b.svg --morph m.mp4 --to c.jpg --shape ellipse,triangle").unwrap_err().contains("種類"));
        assert!(args("a b.svg --morph m.mp4 --to c.jpg --movie v.mp4").is_err());
        assert!(args("a b.svg --morph m.mp4 --to c.jpg --aspect 9:16").is_ok());
        assert!(args("a b.svg --title x").unwrap_err().contains("--quiz"));
        assert!(args("a b.svg --quiz q.mp4 --movie q.mp4").unwrap_err().contains("同じ名前"));
        assert!(args("a b.svg --quiz q.mp4 --layers l.txt").unwrap_err().contains("--layers"));
        assert!(args("a b.svg --quiz q.mp4 --title これは --answer 答え --movie m.mp4").is_ok());
        assert!(args("a b.svg --shapes triangle").unwrap_err().contains("読めません"));
        assert!(args("a b.svg --shapez 3").unwrap_err().contains("--shape"));
        assert!(args("a b.svg --layers l.txt --shape mix").unwrap_err().contains("--shape"));
        assert_eq!(args("a b.svg --shape triangle,rect").unwrap().kinds.label(), "triangle,rect");
        assert!(args("a b.svg --layers l.txt --draft --preview p.html -s 300").is_ok());
    }

    #[test]
    fn transparent_input() {
        // 透明のある絵: 縮めるとき不透明だけを平均し、描く範囲は不透明、SVG は不透明の切り抜きで囲む（GDR-IO-008）
        let (w, h) = (8, 4);
        let px: Vec<[f64; 3]> = (0..w * h).map(|i| if i % w < 4 { [0.0; 3] } else { [200.0, 100.0, 50.0] }).collect();
        let op: Vec<bool> = (0..w * h).map(|i| i % w >= 3).collect();
        let src = bmp::Image { w, h, px, opaque: Some(op) };
        let work = shrink(&src, 4.0);
        // 評価の画素 (1, 0) は元の x 2〜3（2 は透明・黒、3 は不透明・黒）→ 黒。(2, 0) は元の 4〜5 → 色
        assert_eq!((work.w, work.h), (4, 2));
        assert_eq!(work.opaque, Some(vec![false, true, true, true, false, true, true, true]));
        let o = args("in.png out.svg -n 5").unwrap();
        let cm = Common { o: &o, size: 4.0, batch: 4, searches: 1, digit: None };
        let ly = Layer { name: String::new(), n: 5, region: None, holes: None, fill: Fill::Horizontal, grow: 0.0, depth: 0.0, kinds: Kinds::default(), colors: None, palette: None, mv: Default::default(), angle: 6.0, line: String::new() };
        let d = draw(&cm, &work, &ly, std::time::Instant::now()).unwrap();
        let s = svg(&cm, &work, &[(&ly, &d)]);
        assert!(s.contains(r#"<clipPath id="alpha">"#) && s.contains(r#"<g clip-path="url(#alpha)">"#));
        // 透明だけの縮め方: 不透明が 1 つもない評価の画素は全部の平均
        let src2 = bmp::Image { w: 2, h: 1, px: vec![[10.0; 3], [30.0; 3]], opaque: Some(vec![false, false]) };
        assert_eq!(shrink(&src2, 1.0).px, vec![20.0; 3]);
    }

    #[test]
    fn digit_glyphs_with_no_paper() {
        // 数字の図形と --no-paper: 図形は mask の中に移るが、字形は <defs> に書く（バグレポート svg_digit_no_paper_missing_glyph_defs）
        let src = bmp::Image { w: 40, h: 30, px: (0..1200).map(|i| [(i % 40 * 6) as f64, (i / 40 * 8) as f64, 90.0]).collect(), opaque: None };
        let o = args("in.png out.svg --shape digit --style sketch --no-paper -n 5 --seed 3").unwrap();
        let work = shrink(&src, 40.0);
        let mut t = String::new();
        for d in 0..10 {
            t += &format!("G {d}\nM 0 0\nL 100 0\nL 100 200\nL 0 200\nZ\n");
        }
        let g = crate::glyph::Glyphs::parse(&t, "test", 4).unwrap();
        let dg = std::sync::Arc::new(crate::digit::Digits::new(g, "free", 5).unwrap());
        let cm = Common { o: &o, size: 40.0, batch: 4, searches: 4, digit: Some(dg) };
        let ly = Layer { name: String::new(), n: 5, region: None, holes: None, fill: Fill::Horizontal, grow: 0.0, depth: 0.0, kinds: Kinds::parse("digit").unwrap(), colors: None, palette: None, mv: Default::default(), angle: 6.0, line: String::new() };
        let d = draw(&cm, &work, &ly, std::time::Instant::now()).unwrap();
        let s = svg(&cm, &work, &[(&ly, &d)]);
        assert!(s.contains(r#"<mask id="paper""#));
        let used: Vec<usize> = (0..10).filter(|d| s.contains(&format!("\"#kd{d}\""))).collect();
        assert!(!used.is_empty());
        for d in used {
            assert!(s.contains(&format!(r#"<path id="kd{d}""#)), "kd{d}");
        }
    }

    /// 小さな絵を描いて SVG を組む
    fn tiny_svg(layers: Option<&str>) -> String {
        let src = bmp::Image { w: 40, h: 30, px: (0..1200).map(|i| [(i % 40 * 6) as f64, (i / 40 * 8) as f64, 90.0]).collect(), opaque: None };
        let o = args("in/x&y.png out.svg -n 30 --seed 3").unwrap();
        let o = Opt { layers: layers.map(String::from), ..o };
        let work = shrink(&src, 40.0);
        let cm = Common { o: &o, size: 40.0, batch: 4, searches: 4, digit: None };
        let ls = match layers {
            None => vec![Layer { name: String::new(), n: 30, region: None, holes: None, fill: Fill::Horizontal, grow: 3.0, depth: 0.0, kinds: Kinds::default(), colors: None, palette: None, mv: Default::default(), angle: 6.0, line: String::new() }],
            Some(_) => layers::parse("bg n=20 shape=triangle,rect\nfg--x n=10 depth=1", std::path::Path::new("."), 30, 3.0).unwrap(),
        };
        let t0 = std::time::Instant::now();
        let ds: Vec<Drawn> = ls.iter().map(|l| draw(&cm, &work, l, t0).unwrap()).collect();
        let pairs: Vec<(&Layer, &Drawn)> = ls.iter().zip(&ds).collect();
        svg(&cm, &work, &pairs)
    }

    #[test]
    fn svg_is_well_formed() {
        let s = tiny_svg(None);
        assert!(s.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30" width="40" height="30">"#));
        // コメントを使わず、& は置き換え、ファイル名だけを書く
        assert!(!s.contains("<!--"));
        assert!(s.contains("input=x&amp;y.png"));
        assert!(!s.contains("in/"));
        // 背景は数値で書く（sips は % を単位なしの数として読み、100×100 しか塗らない）
        assert!(s.contains(r#"<rect width="40" height="30""#));
        let l = tiny_svg(Some("my.txt"));
        assert!(l.contains(r#"<g id="bg">"#) && l.contains(r#"<g id="fg--x">"#));
        assert!(l.contains("layer: fg--x n=10 depth=1"));
        assert!(l.contains("<polygon points="));
        // metadata の中に -- があっても、コメントではないので壊れない
        assert_eq!(l.matches("<svg").count(), 1);
    }
}
