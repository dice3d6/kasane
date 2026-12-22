//! 引数の読み方（作風・精度の段階・数の上限・手書きのオプションを読む `read_args`・作風の既定 `apply_style`・それと検査を順に呼ぶ `parse_args`。検査の関数は `check.rs`。GDR-DEV-012）。`src/cli.rs` から移した（GDR-DEV-007）

use super::*;

/// 作風の組の、足した値の既定（使わない）
pub(super) const PLAIN: Style = Style { name: "", kinds: "ellipse", n: 45000, alpha: 0.5, colors: None, batch: None, size: None, pow: None, min_r: None, elong: None, prep: &[], palette: None, base: None, cap: None, circle: false, stroke: None, grid: None, digit: &[] };
pub(super) const WHITE: [u8; 3] = [255, 255, 255];
pub(super) const INK: [u8; 3] = [32, 32, 32];
pub(super) const BLUE: [u8; 3] = [31, 78, 140];
pub(super) const BOARD: [u8; 3] = [47, 74, 58];
pub(super) const CHALK: [u8; 3] = [238, 238, 230];

pub(super) const STYLES: [Style; 24] = [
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
pub(super) const PALETTE_MIN_R: f64 = 3.0;

pub(super) const LEVELS: [Level; 5] = [
    Level { name: "draft", size: Some(220.0), num: 1, den: 20, k: 4, batch: 4 },
    Level { name: "low", size: None, num: 1, den: 4, k: 1, batch: 16 },
    Level { name: "normal", size: None, num: 1, den: 1, k: 4, batch: 16 },
    Level { name: "high", size: None, num: 2, den: 1, k: 4, batch: 16 },
    Level { name: "max", size: None, num: 3, den: 1, k: 8, batch: 16 },
];
pub(super) const NORMAL: usize = 2;

/// 段階を決める。--draft と違う段階を一緒に指定したら止める
pub(super) fn set_quality(o: &mut Opt, v: &str) -> Result<(), String> {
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
pub(super) const LIMIT_SHAPES: usize = 1_000_000;
pub(super) const LIMIT_SIZE: f64 = 8192.0;
pub(super) const LIMIT_SEARCHES: usize = 1024;
pub(super) const LIMIT_BATCH: usize = 1024;
pub(super) const LIMIT_THREADS: usize = 1024;

/// `--version` を頼まれた印（parse_args の誤りの代わりに返し、run_args が版を出して終了コード 0 にする。GDR-DEV-017）
pub(super) const VERSION_ASKED: &str = "\u{1}version";
/// -e の途中の SVG の枚数
pub(super) const LIMIT_STEPS: usize = 1000;

/// 何回でも書けるオプション（書いた順に足されていく。GDR-CLI-009）
pub(super) const REPEATABLE: &[&str] = &["--effect-under", "--effect-at", "--effect-sway", "--effect-motion", "--parts-finale-text", "--parts-script"];

/// 手書きのオプションの長い名前
pub(super) const HAND: &[&str] = &[
    "--alpha", "--anim", "--answer", "--aspect", "--batch", "--breathe", "--camera", "--colors", "--draft", "--effect", "--effect-alpha", "--effect-amount", "--effect-at", "--effect-color",
    "--effect-count", "--effect-dim", "--effect-len", "--effect-motion", "--effect-pick", "--effect-region", "--effect-slide", "--effect-sway", "--effect-type", "--effect-under", "--effect-wind", "--every", "--fill", "--frame-memory", "--frame-threads",
    "--ground", "--grow", "--help", "--holes", "--layers", "--morph", "--movie", "--no-paper", "--no-parts-cues", "--orbit", "--palette", "--parts", "--parts-avalanche", "--parts-burst", "--parts-cues",
    "--parts-finale-cta", "--parts-finale-text", "--parts-hype", "--parts-jingle", "--parts-jingle-extend", "--parts-music", "--parts-music-loop", "--parts-pause", "--parts-quiz",
    "--parts-reverse", "--parts-script", "--parts-se", "--parts-texts", "--parts-ui", "--pow", "--preview", "--preview-mode", "--quality", "--quiz", "--quiz-color-len",
    "--quiz-from", "--quiz-texts", "--region", "--searches", "--seed", "--shape", "--shapes", "--size", "--song", "--style", "--threads", "--title", "--to", "--toss", "--version", "--video",
];

/// 手書きのオプションの名前（短い別名・対の旗は 1 つの名前にそろえる）。表のオプション・位置の引数は None。
/// `--draft` と `-q` は別の名前（`--draft -q draft` は GDR-CLI-001 のまま通る）
pub(super) fn hand_name(a: &str) -> Option<&'static str> {
    const ALIAS: &[(&str, &str)] = &[
        ("-n", "--shapes"), ("-e", "--every"), ("-s", "--size"), ("-a", "--alpha"), ("-k", "--searches"), ("-q", "--quality"), ("-j", "--threads"), ("-h", "--help"), ("-V", "--version"),
        ("--no-parts-avalanche", "--parts-avalanche"), ("--no-parts-burst", "--parts-burst"),
    ];
    let a = ALIAS.iter().find(|(s, _)| *s == a).map_or(a, |(_, l)| l);
    HAND.iter().find(|&&h| h == a).copied()
}

pub(super) fn num<T: std::str::FromStr>(k: &str, v: Option<String>) -> Result<T, String> {
    let v = text(k, v)?;
    v.parse().map_err(|_| format!("{k} の値が読めません: {v}"))
}

/// 記憶の大きさ（`512m`・`1g`・`800k`。単位は 1024 倍ずつ。単位なしはバイト）。1 MB〜1 TB（GDR-PERF-003）
pub(super) fn memory_size(k: &str, v: &str) -> Result<u64, String> {
    let t = v.trim().to_ascii_lowercase();
    let (num, unit) = match t.char_indices().find(|(_, c)| c.is_ascii_alphabetic()) {
        Some((i, _)) => (&t[..i], &t[i..]),
        None => (&t[..], ""),
    };
    let mul: u64 = match unit {
        "" | "b" => 1,
        "k" | "kb" => 1 << 10,
        "m" | "mb" => 1 << 20,
        "g" | "gb" => 1 << 30,
        "t" | "tb" => 1 << 40,
        _ => return Err(format!("{k} は 512m・1g のように書きます: {v}")),
    };
    let x: f64 = num.trim().parse().map_err(|_| format!("{k} は 512m・1g のように書きます: {v}"))?;
    let b = x * mul as f64;
    if !(b >= (1u64 << 20) as f64 && b <= (1u64 << 40) as f64) {
        return Err(format!("{k} は 1m〜1t です: {v}"));
    }
    Ok(b as u64)
}

/// 値の要るオプションの値（無いときの文は `num` と同じ）
pub(super) fn text(k: &str, v: Option<String>) -> Result<String, String> {
    v.ok_or(format!("{k} に値がありません"))
}

/// 引数を読む（手書きのオプションの腕・表のオプション・位置の引数）。入力と出力も入れる
pub(super) fn read_args(args: impl Iterator<Item = String>) -> Result<Opt, String> {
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
        frame_threads: None,
        frame_memory: 1 << 30,
        quality: NORMAL,
        quality_set: None,
        movie: None,
        video_out: None,
        grain_set: grain::defaults(),
        breathe: None,
        breathe_set: breathe::defaults(),
        movie_set: crate::replay::defaults(),
        orbit: None,
        orbit_set: orbit::defaults(),
        toss: None,
        toss_set: toss::defaults(),
        song: None,
        song_set: song::defaults(),
        show_shapes: false,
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
        order_set: parts::pattern::defaults(),
        av_set: parts::pattern::av_defaults(),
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
        effect_motion: Vec::new(),
        effect_pick: None,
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
        given: Given::default(),
        layers: None,
        preview: None,
        per_layer: false,
        args_files: Vec::new(),
        written: Vec::new(),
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
            "-h" | "--help" => {
                // すぐ次の語が話題（無いか `-` で始まれば案内）。その後ろは読まない（GDR-CLI-012）
                let topic = it.next().filter(|w| !w.starts_with('-')).unwrap_or_default();
                return Err(format!("{HELP_ASKED}{topic}"));
            }
            "-V" | "--version" => return Err(VERSION_ASKED.into()),
            "-n" | "--shapes" => {
                o.shapes = num(&a, it.next())?;
                o.given.shapes = true;
                o.per_layer = true;
            }
            "-e" | "--every" => o.every = Some(num(&a, it.next())?),
            "-s" | "--size" => o.size = Some(num(&a, it.next())?),
            "-a" | "--alpha" => {
                o.alpha = num(&a, it.next())?;
                o.given.alpha = true;
            }
            "--seed" => {
                o.seed = num(&a, it.next())?;
                o.given.seed = true;
            }
            "-k" | "--searches" => {
                o.searches = Some(num(&a, it.next())?);
                o.given.searches = true;
            }
            "--batch" => {
                o.batch = Some(num(&a, it.next())?);
                o.given.batch = true;
            }
            "--pow" => {
                o.pow = num(&a, it.next())?;
                o.given.pow = true;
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
                o.palette = Some(palette::parse(&text(&a, it.next())?)?);
                o.per_layer = true;
            }
            "--style" => {
                let v = text(&a, it.next())?;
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
            "--frame-threads" => {
                let n: usize = num(&a, it.next())?;
                if !(1..=LIMIT_THREADS).contains(&n) {
                    return Err(format!("--frame-threads は 1〜{LIMIT_THREADS} です"));
                }
                o.frame_threads = Some(n);
            }
            "--frame-memory" => o.frame_memory = memory_size(&a, &text(&a, it.next())?)?,
            "--draft" => set_quality(&mut o, "draft")?,
            "-q" | "--quality" => {
                let v = it.next().ok_or("-q に値がありません（draft・low・normal・high・max）")?;
                set_quality(&mut o, &v)?;
            }
            "--movie" => o.movie = Some(text(&a, it.next())?),
            "--video" => o.video_out = Some(text(&a, it.next())?),
            "--breathe" => o.breathe = Some(text(&a, it.next())?),
            "--orbit" => o.orbit = Some(text(&a, it.next())?),
            "--toss" => o.toss = Some(text(&a, it.next())?),
            "--song" => o.song = Some(text(&a, it.next())?),
            "--digit-read" => return Err("--digit-read はそれだけで使います（kasane --digit-read 絵.svg）".into()),
            "--quiz" => o.quiz = Some(text(&a, it.next())?),
            "--parts" => o.parts = Some(text(&a, it.next())?),
            "--parts-reverse" => o.parts_reverse = true,
            "--parts-ui" => {
                let v = text(&a, it.next())?;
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
            "--ground" => o.ground = text(&a, it.next())?,
            "--parts-script" => o.parts_script.push(text(&a, it.next())?),
            "--parts-hype" => o.hype = true,
            "--parts-music" => o.music = Some(text(&a, it.next())?),
            "--parts-music-loop" => o.music_loop = true,
            "--parts-cues" => o.cues = Some(text(&a, it.next())?),
            "--no-parts-cues" => o.no_cues = true,
            "--parts-se" => o.se = Some(audio::parse_se(&text(&a, it.next())?)?),
            "--parts-jingle" => o.jingle = Some(audio::parse_jingle(&text(&a, it.next())?)?),
            "--parts-jingle-extend" => o.jingle_extend = true,
            "--parts-finale-text" => o.finale_texts.push(text(&a, it.next())?),
            "--parts-finale-cta" => o.finale_cta = true,
            "--effect-alpha" => o.effect_alpha = true,
            "--effect" => o.effect = Some(text(&a, it.next())?),
            "--effect-type" => o.effect_type = Some(text(&a, it.next())?),
            "--effect-region" => o.effect_region = Some(text(&a, it.next())?),
            "--effect-color" => o.effect_color = Some(effect::parse_colors(&text(&a, it.next())?, "--effect-color ")?),
            "--effect-wind" => o.effect_wind = Some(num(&a, it.next())?),
            "--effect-amount" => o.effect_amount = Some(num(&a, it.next())?),
            "--effect-len" => o.effect_len = Some(num(&a, it.next())?),
            "--effect-dim" => o.effect_dim = Some(num(&a, it.next())?),
            "--effect-sway" => o.effect_sway.push(effect::sway_group(&text(&a, it.next())?)?),
            "--effect-motion" => o.effect_motion.push(effect::motion_group(&text(&a, it.next())?)?),
            "--effect-pick" => o.effect_pick = Some(text(&a, it.next())?),
            "--effect-count" => {
                let v = text(&a, it.next())?;
                o.effect_count = Some(v.trim().parse::<usize>().ok().filter(|n| (1..=10000).contains(n)).ok_or(format!("--effect-count は 1〜10000 の整数（画面の中に同時に出ている枚数の平均）です: {v}"))?);
            }
            "--effect-slide" => {
                let v = text(&a, it.next())?;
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
                let v = text(&a, it.next())?;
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
            "--parts-texts" => o.parts_texts = Some(text(&a, it.next())?),
            "--quiz-texts" => o.quiz_words = Some(quiz_words(&text(&a, it.next())?)?),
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
            "--camera" => o.camera = Some(text(&a, it.next())?),
            "--anim" => o.anim = Some(text(&a, it.next())?),
            "--no-paper" => o.no_paper = true,
            "--morph" => o.morph = Some(text(&a, it.next())?),
            "--to" => o.to = Some(text(&a, it.next())?),
            "--effect-under" => o.effect_under.push(text(&a, it.next())?),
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
            "--title" => o.title = Some(text(&a, it.next())?),
            "--answer" => o.answer = Some(text(&a, it.next())?),
            "--region" => {
                o.region = Some(text(&a, it.next())?);
                o.per_layer = true;
            }
            "--holes" => {
                o.holes = Some(text(&a, it.next())?);
                o.per_layer = true;
            }
            "--fill" => {
                let v = text(&a, it.next())?;
                o.fill = Fill::parse(&v).ok_or_else(|| format!("--fill は h・v・s です: {v}"))?;
                o.per_layer = true;
            }
            "--grow" => {
                o.grow = num(&a, it.next())?;
                o.per_layer = true;
            }
            "--shape" => {
                o.given.kinds = true;
                o.kinds = Kinds::parse(&it.next().ok_or("--shape に値がありません（図形の数は -n / --shapes）")?)
                    .map_err(|e| format!("--shape: {e}（図形の数は -n / --shapes）"))?;
                o.per_layer = true;
            }
            "--layers" => o.layers = Some(text(&a, it.next())?),
            "--preview" => o.preview = Some(text(&a, it.next())?),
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
            s if o.breathe_set.take(s, &mut it)? => {}
            s if o.movie_set.take(s, &mut it)? => {}
            s if o.song_set.take(s, &mut it)? => {}
            s if o.orbit_set.take(s, &mut it)? => {}
            s if o.toss_set.take(s, &mut it)? => {}
            s if o.digit_set.take(s, &mut it)? => {}
            s if o.stream_set.take(s, &mut it)? => {}
            s if o.order_set.take(s, &mut it)? => {}
            s if o.av_set.take(s, &mut it)? => {}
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
    o.written = seen.into_iter().map(|(n, _)| n).collect();
    o.output = pos.pop().unwrap();
    o.input = pos.pop().unwrap();
    Ok(o)
}

/// 色の数とパレットの重なり・作風の既定（明示 > 作風 > 段階。GDR-CLI-002）
pub(super) fn apply_style(o: &mut Opt) -> Result<(), String> {
    if o.colors.is_some() && o.palette.is_some() {
        return Err("--colors と --palette は一緒に使えません".into());
    }
    if let Some(st) = o.style {
        if o.layers.is_some() {
            return Err("--style は 1 枚で描くときだけ使えます（--layers と一緒には使えません）".into());
        }
        // スタイルは、明示していないオプションの既定を決める（明示 > スタイル > 段階。GDR-CLI-002）
        if !o.given.shapes {
            o.shapes = st.n;
        }
        if !o.given.alpha {
            o.alpha = st.alpha;
        }
        if !o.given.kinds {
            o.kinds = Kinds::parse(st.kinds)?;
        }
        if !o.given.pow && let Some(p) = st.pow {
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
            let two = st.palette.map(palette::parse).transpose()?.filter(|p| p.len() == 2);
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
    Ok(())
}

/// 引数を読み、作風の既定を入れ、検査する。検査は最初の誤りで止まるので、呼ぶ順を変えると出る誤りが変わる（GDR-DEV-012）
pub(super) fn parse_args(args: impl Iterator<Item = String>) -> Result<Opt, String> {
    let mut o = read_args(args)?;
    apply_style(&mut o)?;
    check_basics(&o)?;
    check_aspect(&o)?;
    // 数字の図形（GDR-FIT-016）
    check_digit(&mut o)?;
    // 開始時の下地（GDR-FIT-025）
    check_ground(&o)?;
    check_parts_ui(&o)?;
    check_effect(&o)?;
    check_parts(&o)?;
    check_parts_sound(&o)?;
    settle_parts(&mut o)?;
    check_order(&o)?;
    check_video(&mut o)?;
    // 絵を描いてから動画にする出口（GDR-ANIM-052〜054）
    check_shows(&mut o)?;
    check_outputs(&o)?;
    Ok(o)
}

/// `--quiz-texts` の値を 3 つの席に分ける（半角のカンマ区切り・前後の空白を削る。GDR-IO-015）
pub(super) fn quiz_words(v: &str) -> Result<[String; 3], String> {
    let w: Vec<String> = v.split(',').map(|x| x.trim().to_string()).collect();
    <[String; 3]>::try_from(w).map_err(|w| format!("--quiz-texts は 3 つの文言をカンマで並べます（ヒント 1・ヒント 2・正解は…。空なら文字なしで止める。今は {} 個）", w.len()))
}

/// 砂で絵が流れる既定の速さ（絵の幅の割合毎秒。GDR-ANIM-023）
pub(super) const SLIDE_SPEED: f64 = 0.09;
