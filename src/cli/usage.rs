//! 使い方の文（`-h` の短い案内・`-h 話題`・`-h all`。GDR-CLI-012）。表のオプションの行は `opts` の表から作る。
//! オプションを足したら、手書きのものはここの文に、表は話題の関数に足す（忘れるとテスト `usage_lists_every_option` が落ちる）

use super::*;

/// 案内の頭（既定の数は書かない）
const GUIDE: &str = "使い方: kasane 入力 出力.svg [オプション]
        例: kasane photo.jpg out.svg --style watercolor --movie out.mp4

よく使うオプション:
  -q 段階       精度（draft・low・normal・high・max）。まず -q draft で試す
  -n N          図形の数
  -s N          大きさ（長い辺の画素）
  --style 名前  作風（poster・lowpoly・watercolor・sketch・mosaic など）
  --shape 種類  図形の種類（ellipse・triangle・rect・digit）
  --seed N      乱数の種（同じ種なら同じ絵）
  --args FILE   オプションを書いたファイルを読む

作りたいもの（詳しくは kasane -h 話題）:
";
const GUIDE_END: &str = "
  kasane -h toss   その話題のオプションを全部（名前・範囲・既定）
  kasane -h all    全部の話題（kasane -h all | grep 語 で探せる）
  kasane --version 版";

fn basic_body() -> String {
    format!(
        "書き方: kasane 入力 出力.svg [オプション]
      kasane --digit-read 絵.svg  数字の図形の SVG に埋めた文（--digit-message）を読み戻して出す
      kasane --version   版を出す（-V）
      kasane --help [話題]  使い方を出す（-h。話題なしは短い案内・all は全部）

  -q, --quality 段階 精度（draft・low・normal・high・max。既定 normal）。-n と層の n には段階の倍率がかかる
  -n, --shapes N     探索する図形の数の上限（normal での数。既定 {SHAPES_DEFAULT}。重なりで捨てた分だけ、置く数は少し減る。
                     評価の RMSE が 0.4 以下で差がどこでも 8 階調以下になったら、そこで止める）
  -e, --every N      N 枚ごとに途中の SVG も書く（出力_N.svg）
  -s, --size N       評価と書き出しの大きさ（長い辺の画素。既定は入力の長い辺と {SIZE_DEFAULT} の小さいほう）
  -a, --alpha A      図形の不透明度（既定 {ALPHA_DEFAULT}）
      --seed N       乱数の種（既定 {SEED_DEFAULT}。同じ版・同じ環境・同じ設定なら -j によらず同じ結果）
  -k, --searches K   1 枚あたりの探索の数（既定は段階による。normal は {k}。多いほど良く、遅い）
      --batch M      1 回に同時に探す数（既定は段階による。normal は {batch}。重ならないものだけ置く）
      --pow P        図形の大きさの移り方（大きいほど早く細かくなる。既定 {POW_DEFAULT}）
      --draft        -q draft の別名（速く粗く試す）
  -j, --threads N    スレッドの数（既定 CPU の数。結果は変わらず、速さだけが変わる）
      --frame-threads N  動画のコマを描くスレッドの数（部品箱など。既定は -j。結果は変わらない）
      --frame-memory 大きさ  動画のコマを描く作業用の記憶の上限（512m・1g など。既定 1g。超えないようにスレッドを減らす）
      --args FILE    オプションを書いたファイル。中の語をその場所に差し込む（何回でも。コマンドのオプションと混ぜられる。# から行末はコメント）
      --shape 種類   図形の種類（ellipse・triangle・rect をカンマで並べる。mix は 3 種。digit は数字の形で単独。既定 ellipse）
      --colors N     絵から N 色（{COLORS}）を選び、図形の色をその中から選ぶ
      --palette 色   図形の色を指定の色から選ぶ（rrggbb をカンマで並べる。# は付けなくてよい）
      --style 名前   作風（poster・woodcut・lowpoly・mosaic・abstract・icon・brush・placeholder・
                     sketch・pencil・pointillism・watercolor・mono・sepia・blueprint・chalk・popart・comic・
                     stainedglass・colorpencil・neon・pixelart・binary）。明示したオプションが勝つ
                     （binary は 0/1 の画面: 数字の格子に 0 と 1 を並べ、色を絵に合わせる。地は黒）
      --no-paper     地を透明にして線だけ残す（sketch・pencil・blueprint・chalk の作風）

入力は BMP。ほかの形式（JPEG・PNG・HEIC など）は macOS・iOS の ImageIO で読む（向きを直し、色は sRGB に）。
",
        k = LEVELS[NORMAL].k, batch = LEVELS[NORMAL].batch
    )
}

fn layers_body() -> String {
    format!(
        "      --region FILE  描く範囲（多角形か白黒の絵。外は描かず、SVG でも切り抜く）
      --holes FILE   穴（多角形か白黒の絵。まわりの色で埋めてから描く。手前の層に隠れる所）
      --fill h|v|s   穴の埋め方（h：左右から混ぜる・既定 ／ v：下から写す ／ s：まわりからなめらかに）
      --grow N       穴を広げる幅（元の絵の画素。既定 {GROW_DEFAULT}）
      --layers FILE  層の設定ファイル。層を順に描き、1 つの SVG と層ごとの SVG を書く
      --preview FILE 層を重ねて動かして見る HTML を書く（--layers と一緒に使う）
      --preview-mode mouse|scroll  プレビューの動かし方（scroll はスクロールで動き、ページに貼れる形。層の SVG を img で読む）
      --camera FILE  層の奥行きで横に流れ、ゆっくり寄るカメラの動画（8 秒ほど。--layers と一緒に使う）
      --anim FILE    層の動き（層の設定の move=blink・nod）の動画（6 秒。--layers と一緒に使う）

多角形のファイルは 1 行に 1 つ、元の絵の座標で x y x y …
絵の範囲・穴は元の絵と同じ大きさで、明るい所（明るさが半分以上）が内側。
層の設定は 1 行に 1 層「名前 キー=値 …」（キー: n region holes input fill grow depth shape colors palette。input はその層だけの目標の絵）。上の行が奥。
"
    )
}

const GROUND: &str = "      --ground auto|rrggbb|画像|動画  図形を置き始める前の下地（既定 auto = 描く範囲の平均の色。値は --ground-*。下）
";

const MOVIE: &str = "      --movie FILE   制作の過程を動画（11 秒ほど）に書く。.mp4 か、描く所の外が透明な .mov（ProRes 4444）。値は --movie-*（下。macOS・iOS だけ）。
                    --layers と一緒なら、層を奥から順に描く 1 本の動画
      --morph FILE --to B  入力の絵から B の絵へ、図形が動いて変わる動画（6 秒。B も同じ設定で描く）
      --aspect 幅:高さ 動画の画面の比（例 9:16・1:1・4:5。余白はぼかした絵で埋める。既定は絵の形）
                    （--parts は 9:16（縦長。既定）か 16:9（横長 1280×720）だけ）
";

fn quiz_body() -> String {
    format!(
        "      --quiz FILE    クイズの演出の動画（21 秒ほど。題 → 図形が飛んできて収まる → 白黒から色へ鮮明に → ヒント → 正解は… → 写真へ）
      --quiz-from lines|shapes  クイズの始まり方（lines: 線画が描かれてから色が重なる ／ shapes: 既定）
      --quiz-color-len 倍率     線画のクイズの、色が付いていく区間の長さ（{QUIZ_COLOR_LEN}。既定 {QUIZ_COLOR_LEN_DEFAULT} = 6 秒）
      --title 文字   クイズの題（既定「これは何でしょう？」）。部品箱の動画では絵のまわりの余白に出す（「上の行|下の行」で 2 行）
      --answer 文字  クイズの答え（最後に写真に重ねる）
      --quiz-texts 文言,文言,文言  クイズの 3 つの席（ヒント 1・ヒント 2・正解は…）の文言（既定「ヒント 1,ヒント 2,正解は…」。空なら文字なしで止める）
（部品箱の動画のクイズは --parts-quiz。-h parts）
"
    )
}

fn video_text() -> String {
    format!(
        "      --video FILE   入力の動画（.mp4・.mov・.m4v）の各コマを図形で描いた MP4。図形の粒度が時刻で変わる（粗い → 細かい など。
                    値は --video-*。下）。--movie は 1 枚の絵の制作の過程、--video は動画そのものを描く。
                    図形の数の既定は {n}・評価の大きさの既定は {size}。SVG は最後のコマの図形
",
        n = grain::DEFAULT_SHAPES, size = grain::DEFAULT_SIZE
    )
}

fn toss_text() -> String {
    format!(
        "      --toss FILE    投げる動画: 1 組の破片が飛んで、入力の絵になり、--toss-to の絵,絵…に順に着地する（動画も渡せて、着地した絵の中で動く。上から下・左から右・右から左・その場。
                    絵ごとの表示位置は --toss-at。値は --toss-*。下）。破片の数の既定は {n}・形は長方形（楕円も）。SVG は同じ破片で描いた入力の絵。
                    探索を使わないので -k・--batch・--pow・--style・--colors・--palette とは使えない
",
        n = toss::DEFAULT_SHAPES
    )
}

fn orbit_text() -> String {
    format!(
        "      --orbit FILE   彫刻の動画: 重ねた順に奥行きへ並べた図形の雲をカメラが回り込み、正面は入力・真裏は --orbit-to の絵になる
                    （--orbit-to 絵 が要る。値は --orbit-*。下）。図形の数の既定は {n}。SVG は入力の絵
",
        n = orbit::DEFAULT_SHAPES
    )
}

fn song_text() -> String {
    format!(
        "      --song FILE    曲が描く絵の動画: 曲の音の立ち上がりに合わせて図形が現れ（低い音で大きい図形・高い音で小さい図形）、曲の終わりに絵が完成する
                    （--song-music 曲 が要る。値は --song-*。下）。図形の数の既定は {n}。SVG は完成した絵
",
        n = song::DEFAULT_SHAPES
    )
}

fn breathe_text() -> String {
    format!(
        "      --breathe FILE  種だけを替えて描いた同じ絵を輪にして回し、止まった絵が息をするように揺れる動画（値は --breathe-*。下）。
                    図形の数の既定は {n}。SVG は輪の 0 枚目
",
        n = breathe::DEFAULT_SHAPES
    )
}

fn parts_text() -> String {
    format!(
        "      --parts FILE   部品箱から図形を運んで絵を完成させる動画（720×1280・75 秒ほど。図形 {max} 枚まで。3000 枚を超えると超極小の箱が加わる）
      --parts-texts 文言,…|quiz  部品箱の動画の文言（箱 1〜5・しめの間・完成形の 7 つ。quiz で基本の組とクイズの演出）
      --parts-quiz   部品箱の動画をクイズの演出に（雪崩が既定・完成形は文字なしで写真を画面いっぱいに）。
                    文言は --parts-texts で（付けなければ文字なし。自分の文言の 7 つ目は出さない）
      --parts-pause 秒  部品箱の動画で場面ごとに止める長さ（既定 {pause}）
      --parts-reverse  部品箱の動画を逆向きに: 写真 → 集まる → 雪崩で部品が箱へ戻る → キャンバス（文言なし。雪崩が既定）
      --parts-avalanche  部品箱の動画で、大の箱の後に残りの部品をまとめ、中・小・極小の 3 つの雪崩を重ねて運ぶ
                    （--parts-quiz・--parts-texts quiz のときは既定。--no-parts-avalanche で雪崩なし。飛ぶ順 --parts-order-*・時間 --parts-avalanche-* は -h parts-order）
      --no-parts-burst  部品箱の動画の終わりで図形をはじけさせず、その場で薄れて写真へ（時刻は同じ。--parts-burst ではじける。既定）
      --parts-script FILE|none  部品箱の動画の演出の台本（どの部品で何が起きるか。何回でも。none で文の源の隣の既定の台本を読まない）
（題は -h quiz の --title・刺激の演出は -h parts-hype・曲と効果音は -h parts-sound・ストリーム UI と飛ぶ順は -h parts-order）
",
        max = parts::MAX_SHAPES, pause = parts::PAUSE
    )
}

const HYPE: &str = "      --parts-hype   部品箱の動画に刺激の演出（ポップ・揺れ・溜め・メーター・札・正解前の集中線・閃光と紙吹雪。値は --parts-hype-*。下）
";

fn effect_text() -> String {
    format!(
        "      --effect FILE  エフェクトの動画（MP4。画面の長い辺は 1920 まで。元の写真の上で図形の写しが動く）
      --effect-type 名前  種類（既定 sakura。散る: sakura 桜・petals 花びら・leaves 落ち葉・embers 火の粉・tornado 竜巻 ／
                    降る: snow 雪・rain 雨・confetti 紙吹雪・sakura-storm 桜吹雪・bubbles シャボン玉 ／
                    光る: fireflies 蛍・aurora オーロラ・rainbow 虹・meteor 流れ星・meteor-shower 流星群・
                    lightning 雷・sparkle 光の粒・stars 星空・moon 月・sun 太陽・butterflies 蝶 ／ 揺らす: mirage 蜃気楼・ripple 波紋・sway そよぐ・motion 色の動き ／
                    崩す（一度きり）: tornado-away 竜巻で崩れる・tornado-build 竜巻が組み上げる・sand 砂になって描いた絵へ・sand-away 砂になって消える・
                    wildfire 野火で描いた絵へ・wildfire-away 野火で燃え尽きる（値は -h effect-fire）・
                    blackhole-away 黒い穴に吸い込まれる・blackhole-build 黒い穴から組み上がる（値は -h effect-hole））
      --effect-region FILE  範囲（--region と同じ形）。散る: 写しにする図形を選ぶ範囲 ／ 光る・揺らす: 出る所（既定は種類ごと。空は絵の上半分など）
                    （降る族は使わない）
      --effect-color 色  色（rrggbb をカンマで）。散る: 写しにする図形の色（塗りの色との差 48 以内。既定は種類の色）／
                    光る: 光の色 ／ 紙吹雪・蝶: 紙と羽の色（既定は写真から取る）
      --effect-wind 度  風の向き（0 右へ・90 上へ・180 左へ・270 下へ。既定は種類ごと。sakura 180）
      --effect-amount 倍率  量（{EFFECT_AMOUNT}。既定 {amount}）
      --effect-count 枚数  量を「画面の中に同時に出ている枚数の平均」で（{EFFECT_COUNT}。sakura・petals・leaves。--effect-amount とは一緒に使えない）
      --effect-len 秒  長さ（{EFFECT_LEN}。既定 {len}。頭と終わりがつながる。崩す族は一度きり）。散り方は --seed で変わる。
                    野火の既定は、燃え継ぐ段の数 × {len}（--effect-fire-spread を書けば、その時間に合わせた長さ）
      --effect-dim 割合  背景を暗くする（{EFFECT_DIM}。既定 {dim}。光る族を明るい写真で見せるとき）
      --effect-alpha  エフェクトだけを透明付きの動画で（--effect は .mov。ProRes 4444。写真は入れない。編集ソフトで写真と重ねる。散る・降る・光る族と sway・motion・砂・野火。sway・motion は描く所の外が透明。砂・野火は崩れた所・燃え尽きた所が透明で、野火の重ね方は通常だけ）
      --effect-at X,Y  竜巻の足元・砂の崩れの始まり・野火の火の付く所・黒い穴の中心（元の絵の座標。tornado・tornado-away・tornado-build・sand・sand-away・wildfire・wildfire-away・
                    blackhole-away・blackhole-build。既定は種類ごと。竜巻は下の端の真ん中・砂と黒い穴は真ん中・野火は横 0.5・縦 0.9。
      --effect-slide 向き[,速さ]|none  砂で絵が流れる向き（度。0 右へ・90 上へ・180 左へ・270 下へ）と速さ（絵の幅の割合毎秒。0〜0.5。既定 180,{SLIDE_SPEED}。
                    none で流れない。sand・sand-away・sakura・petals・leaves（花びらの組はループがつながるよう速さを丸める）。砂の粒は、--effect-wind を付けなければ流れの向きへ飛ぶ）
      --effect-sway 組  sway でそよがせる色の組（何回でも）。組 = 色,色,…[:tol=許す差][:amp=強さ][:speed=速さ][:near=近くの範囲][:region=ファイル+ファイル…]
                    （既定 tol=48・amp=1・speed=1・near=0.022。region はその組だけの範囲で --region と同じ形（いくつでも。region= の繰り返しでもよい。どれかの中なら選ぶ）。
                    --effect-region は全部の組の範囲。--effect-color 色 だけでも 1 組になる）
      --effect-motion 組  motion で動かす色の組（何回でも）。組 = 色,色,…[:move=型][:キー=値]…。型は spin 自転・swing 首振り・orbit ぐるぐる・
                    turn まとめて回る・pulse 脈打つ・bob 弾む。キーは下。--effect-color 色 だけなら move=spin の 1 組。GDR-ANIM-047）
      --effect-pick FILE.svg  sway・motion で選ぶ図形を確かめる SVG だけを書く（選んだ図形は元の色・ほかは薄い灰色・box は枠。動画は書かない。GDR-ANIM-048）
",
        amount = effect::AMOUNT_DEFAULT, len = effect::LEN_DEFAULT, dim = effect::DIM_DEFAULT
    )
}

const FIRE: &str = "      --effect-under FILE  野火で下に現れる絵（描いた絵・焼け野原の代わり。写真の縦横比に真ん中で切り抜く。--effect-alpha とは使えない）。
                    何回でも書け、書いた順に 写真 → 1 枚目 → 2 枚目 … と燃え継ぐ（8 枚まで。最後の絵は残す。燃やすなら --effect-fire-last burn）。
                    段ごとの火の付く所は --effect-at を段の数だけ（書かなければ 下の真ん中 → 左下 → 右下 を回す）
";

/// 使い方の話題 1 つ（GDR-CLI-012）。名前と分け方は後から変えてよい（版の約束の外）。どのオプションも 1 つの話題にだけ置く
pub(super) struct Topic {
    pub name: &'static str,
    /// 案内に出す 1 行（既定の数は書かない。詳しい側とずれないように）
    pub about: &'static str,
    body: fn() -> String,
}

/// 話題の一覧（案内・`-h 話題`・`-h all` をここから作る）
pub(super) const TOPICS: &[Topic] = &[
    Topic { name: "basic", about: "基本: 精度・図形の数と種類・色・作風・スレッド・オプションのファイル", body: basic_body },
    Topic { name: "layers", about: "範囲・穴・層に分ける・視差のプレビュー・カメラ  --layers FILE", body: layers_body },
    Topic { name: "ground", about: "図形を置き始める前の下地  --ground 色か画像か動画", body: ground_body },
    Topic { name: "movie", about: "制作の過程の動画・モーフィング・画面の比  --movie FILE", body: movie_body },
    Topic { name: "quiz", about: "「これは何でしょう？」のクイズの動画  --quiz FILE", body: quiz_body },
    Topic { name: "video", about: "動画を図形で描き直す  --video FILE", body: video_body },
    Topic { name: "toss", about: "1 組の破片が飛んで次々と別の絵になる動画  --toss FILE --toss-to 絵,絵", body: toss_body },
    Topic { name: "orbit", about: "回り込むと別の絵になる彫刻の動画  --orbit FILE --orbit-to 絵", body: orbit_body },
    Topic { name: "song", about: "曲に合わせて絵が現れる動画  --song FILE --song-music 曲", body: song_body },
    Topic { name: "breathe", about: "止まった絵が息をするように揺れる動画  --breathe FILE", body: breathe_body },
    Topic { name: "parts", about: "部品箱から図形を運んで絵を完成させる動画  --parts FILE", body: parts_body },
    Topic { name: "parts-hype", about: "└ 刺激の演出（揺れ・溜め・紙吹雪など）", body: hype_body },
    Topic { name: "parts-sound", about: "└ 曲・効果音・ジングル", body: sound_body },
    Topic { name: "parts-order", about: "└ ストリーム UI・飛ぶ順・雪崩の時間", body: order_body },
    Topic { name: "effect", about: "桜・雪・雨・星空・そよぐ などの動画  --effect FILE --effect-type 種類", body: effect_body },
    Topic { name: "effect-fire", about: "└ 野火（燃えて次の絵や動画が現れる）", body: fire_body },
    Topic { name: "effect-hole", about: "└ 黒い穴（吸い込む・組み上げる）", body: hole_body },
    Topic { name: "digit", about: "数字・文字・顔文字・画像の部品で描く  --shape digit", body: digit_body },
];

/// `-h` を読んだ印（`read_args` の誤りの代わり）。後ろに話題（無ければ空）が続く
pub(super) const HELP_ASKED: &str = "\u{1}help ";

/// `-h`・`-h 話題`・`-h all` の文（GDR-CLI-012）。知らない話題は標準エラーに知らせ、話題の名前を並べる（終了コードは 0 のまま）
pub(super) fn help(topic: &str) -> String {
    if topic.is_empty() {
        return guide();
    }
    if topic == "all" {
        return usage();
    }
    if let Some(t) = TOPICS.iter().find(|t| t.name == topic) {
        return section(t);
    }
    eprintln!("話題 {topic} はありません");
    format!("話題: {}・all\n案内は kasane -h", TOPICS.iter().map(|t| t.name).collect::<Vec<_>>().join("・"))
}

/// 短い案内（45 行・幅 100 桁まで。テストで見る）
pub(super) fn guide() -> String {
    let mut s = String::from(GUIDE);
    for t in TOPICS {
        let _ = writeln!(s, "  {:<13}{}", t.name, t.about);
    }
    s + GUIDE_END
}

/// 全部の話題（版の約束の物差し。GDR-DEV-017）
pub(super) fn usage() -> String {
    TOPICS.iter().map(section).collect::<Vec<_>>().join("\n\n")
}

fn section(t: &Topic) -> String {
    format!("■ {}（{}）\n{}", t.name, t.about.trim_start_matches("└ ").split("  ").next().unwrap_or(""), (t.body)().trim_end())
}

/// 表のオプションの行
fn table(prefix: &'static str, specs: &'static [opts::Spec]) -> String {
    opts::Set::new(prefix, specs).usage()
}

fn ground_body() -> String {
    format!("{GROUND}\n画像か動画を書いたときの値（GDR-FIT-025）:\n{}", ground::defaults().usage())
}

fn movie_body() -> String {
    format!("{MOVIE}\n制作の過程の動画（--movie と一緒に。GDR-IO-028）:\n{}", replay::defaults().usage())
}

fn video_body() -> String {
    let text = video_text();
    format!("{text}\n動画を図形で描き、図形の粒度を時刻で変える（--video と一緒に。各コマはその時刻の粒度で描き上げた絵。図形はコマをまたいで引き継ぐ。GDR-ANIM-037・GDR-FIT-017）:\n{}", grain::defaults().usage())
}

fn toss_body() -> String {
    let text = toss_text();
    format!("{text}\n投げる動画（--toss と一緒に。GDR-ANIM-059・GDR-FIT-029）:\n{}", toss::defaults().usage())
}

fn orbit_body() -> String {
    let text = orbit_text();
    format!("{text}\n彫刻（--orbit と一緒に。GDR-ANIM-052・055）:\n{}", orbit::defaults().usage())
}

fn song_body() -> String {
    let text = song_text();
    format!("{text}\n曲が描く絵（--song と一緒に。GDR-ANIM-053）:\n{}", song::defaults().usage())
}

fn breathe_body() -> String {
    let text = breathe_text();
    format!("{text}\n息をする静止画（--breathe と一緒に。GDR-ANIM-054）:\n{}", breathe::defaults().usage())
}

fn parts_body() -> String {
    let text = parts_text();
    let (cu, fi) = (table(parts::CUE_PREFIX, parts::CUE_SPECS), table(finale::PREFIX, finale::SPECS));
    format!(
        "{text}
部品の出し方（--parts と一緒に）:
      --parts-ui box|stream  box は箱 UI（既定。箱から部品を運ぶ）・stream はストリーム UI（箱を使わず、右から流れる列の部品が左の端から絵へはまる。数字の図形なら数字の列が数字の図形に変わる。値は -h parts-order）

完成形（写真）に重ねる文字（何段でも。段は順に出る。段ごとの値はカンマで。GDR-ANIM-030）:
      --parts-finale-text 文字  1 段（何回でも書ける。| でも段を分ける）
      --parts-finale-cta  既定の文言 2 段（「詳細は説明欄に ↓」・「チャンネル登録・高評価もよろしくね」）
{fi}
合図の表（{{名前}}.cues.txt。時刻・種類 land big box charge reveal finale・強さ。GDR-ANIM-029）:
      --parts-cues ファイル  書き先（既定は動画の名前.cues.txt）
      --no-parts-cues  書かない
{cu}"
    )
}

fn hype_body() -> String {
    format!("{HYPE}\n刺激の演出の値（--parts-hype と一緒に。倍率は 0 でなし・1 で既定。秒はコマに丸める。番号は 1 特大 … 6 超極小）:\n{}", hype::defaults().usage())
}

fn sound_body() -> String {
    let music = table(audio::MUSIC_PREFIX, audio::MUSIC_SPECS) + &table(audio::AUDIO_PREFIX, audio::AUDIO_SPECS);
    let (se, ji) = (table(audio::SE_PREFIX, audio::SE_SPECS), table(audio::JINGLE_PREFIX, audio::JINGLE_SPECS));
    let (sy, ff) = (table(synth::PREFIX, synth::SPECS), table(synth::FANFARE_PREFIX, synth::FANFARE_SPECS));
    let (dr, wh) = (table(synth::DRUMROLL_PREFIX, synth::DRUMROLL_SPECS), table(synth::WHOOSH_PREFIX, synth::WHOOSH_SPECS));
    format!(
        "部品箱の動画に差し込む曲（MP4 に AAC で入れる。GDR-IO-017）:
      --parts-music ファイル  曲（MP3・M4A・WAV・AIFF など OS が読める音。曲の条件は使う人の責任）
      --parts-music-loop  使う区間が動画より短いとき繰り返す
{music}
効果音（合図の表の行の時刻に鳴らす。GDR-IO-018）:
      --parts-se 種類=ファイル[@倍率]+ファイル…,…  種類は land はまる・big 大物・box 箱・charge 溜め・reveal 答え・finale 完成形。+ で並べると選び方で替わる。big を書かなければ land の音。
                    ファイルの代わりに synth で kasane が作る音・none で音無し。=のない synth は 5 種類（finale 以外）をまとめて synth に（書いた種類が勝つ）
{se}
はまる音を図形から作る（--parts-se の land・big に synth と書く。叩いた膜の固有振動の比を形から・基音を大きさから・音色と響きを色から・左右を位置から。GDR-IO-020）:
{sy}
答えのジャジャーン（--parts-se の reveal・finale に synth と書く。金管の和音・シンバル・キック・締めのティンパニ。GDR-IO-021）:
{ff}
ドラムロール（--parts-se の charge に synth と書く。答えの瞬間に鳴り終わる。GDR-IO-021）:
{dr}
箱の音（--parts-se の box に synth と書く。風が通る音。GDR-IO-021）:
{wh}
ジングル（場面で 1 回鳴らす短い曲。鳴っている間は曲を止める。GDR-IO-019）:
      --parts-jingle 場所=ファイル[@倍率]+ファイル…,…  場所は open 頭・charge 溜め・reveal 答え・finale 完成形・end 終わり（end は鳴り終わりを動画の終わりに合わせる）。+ で並べると動画ごとに替わる（--parts-jingle-index）
      --parts-jingle-extend  最後のジングルが鳴り終わるまで完成形を延ばす
{ji}"
    )
}

fn order_body() -> String {
    format!(
        "ストリーム UI の値（--parts-ui stream と一緒に）:
{}
部品が飛ぶ順（雪崩・ストリーム UI と一緒に。順の値を図形ごとに求めて、雪崩は段ごとに・ストリーム UI は全部を 1 つの順（--parts-order-group size で大きさの段ごと）で飛ばす。完成形は SVG と同じ。GDR-ANIM-056）:
{}
雪崩の時間（雪崩と一緒に。既定は今の雪崩）:
{}",
        parts::stream::defaults().usage(),
        parts::pattern::defaults().usage(),
        parts::pattern::av_defaults().usage()
    )
}

fn effect_body() -> String {
    let text = effect_text();
    format!("描いた図形と元の写真から作るループの動画（GDR-ANIM-017）:\n{text}\n色の動きの組のキー（--effect-motion 色,…:キー=値:…。その型で使わないキーは誤り。GDR-ANIM-047）:\n{}", effect::motion::keys_help())
}

fn fire_body() -> String {
    format!(
        "{FIRE}
野火（--effect-type wildfire・wildfire-away と一緒に。秒の値で長さが足りなければ誤り。GDR-ANIM-031）:
{}
野火の動画の層（入力・--effect-under に動画 .mp4・.mov・.m4v を書いたとき。層 0 が入力・層 k が k 番目の --effect-under。層ごとの値はカンマで。GDR-ANIM-036）:
{}",
        effect::fire::defaults().usage(),
        effect::video::defaults().usage()
    )
}

fn hole_body() -> String {
    format!(
        "黒い穴（--effect-type blackhole-away・blackhole-build と一緒に。穴の中心は --effect-at・既定は絵の真ん中。秒の値で長さが足りなければ誤り。GDR-ANIM-041）:\n{}",
        effect::hole::defaults().usage_without(effect::hole::MOVE_KEYS)
    )
}

fn digit_body() -> String {
    format!("数字の図形（--shape digit と一緒に。GDR-FIT-016）:\n{}", digit::defaults().usage())
}
