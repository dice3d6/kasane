//! 引数の読み方（作風・精度の段階・数の上限・手書きのオプション `parse_args`）。`src/cli.rs` から移した（GDR-DEV-007）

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
/// -e の途中の SVG の枚数
pub(super) const LIMIT_STEPS: usize = 1000;

/// 何回でも書けるオプション（書いた順に足されていく。GDR-CLI-009）
pub(super) const REPEATABLE: &[&str] = &["--effect-under", "--effect-at", "--effect-sway", "--parts-finale-text", "--parts-script"];

/// 手書きのオプションの名前（短い別名・対の旗は 1 つの名前にそろえる）。表のオプション・位置の引数は None。
/// `--draft` と `-q` は別の名前（`--draft -q draft` は GDR-CLI-001 のまま通る）
pub(super) fn hand_name(a: &str) -> Option<&'static str> {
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

pub(super) fn num<T: std::str::FromStr>(k: &str, v: Option<String>) -> Result<T, String> {
    let v = text(k, v)?;
    v.parse().map_err(|_| format!("{k} の値が読めません: {v}"))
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
        given: Given::default(),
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
            "--draft" => set_quality(&mut o, "draft")?,
            "-q" | "--quality" => {
                let v = it.next().ok_or("-q に値がありません（draft・low・normal・high・max）")?;
                set_quality(&mut o, &v)?;
            }
            "--movie" => o.movie = Some(text(&a, it.next())?),
            "--video" => o.video_out = Some(text(&a, it.next())?),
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
            "--effect-color" => o.effect_color = Some(effect::parse_colors(&text(&a, it.next())?)?),
            "--effect-wind" => o.effect_wind = Some(num(&a, it.next())?),
            "--effect-amount" => o.effect_amount = Some(num(&a, it.next())?),
            "--effect-len" => o.effect_len = Some(num(&a, it.next())?),
            "--effect-dim" => o.effect_dim = Some(num(&a, it.next())?),
            "--effect-sway" => o.effect_sway.push(effect::sway_group(&text(&a, it.next())?)?),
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

/// 検査: 不透明度・数の上限（GDR-CLI-009）・層とプレビュー・`--no-paper`・カメラ・まばたき・モーフィング（`parse_args` から。引数を読んだ時の名前だけの検査）
pub(super) fn check_basics(o: &Opt) -> Result<(), String> {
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
    Ok(())
}

/// 検査: 画面の比（動画と一緒に・部品箱は 9:16 か 16:9。GDR-ANIM-010）
pub(super) fn check_aspect(o: &Opt) -> Result<(), String> {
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
    Ok(())
}

/// 検査: 刺激のメーターの印・ストリーム UI・一枚の UI・`--parts-ui`・演出の台本・メーターの数字
pub(super) fn check_parts_ui(o: &Opt) -> Result<(), String> {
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
        if o.kinds.only() != Some(Kind::Glyph) && ["look", "color", "mark", "mark-color"].iter().any(|k| o.stream_set.is_given(k)) {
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
    if o.hype_set.str("meter-digits") == "on" && o.kinds.only() != Some(Kind::Glyph) {
        return Err("--parts-hype-meter-digits on は --shape digit と一緒に使います".into());
    }
    Ok(())
}

/// 検査: エフェクト（GDR-ANIM-017 ほか。野火・黒い穴を含む）
pub(super) fn check_effect(o: &Opt) -> Result<(), String> {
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
            fp.plan(fire_stages(o, &fp), o.effect_len)?;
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
            if o.kinds.only() == Some(Kind::Glyph) {
                return Err("--effect-hole-to は --shape digit と一緒に使えません".into());
            }
            let ts = o.hole_set.str("to-shape").trim();
            if !ts.is_empty() {
                let k = Kinds::parse(ts).map_err(|e| format!("--effect-hole-to-shape: {e}"))?;
                if k.only() == Some(Kind::Glyph) {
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
    Ok(())
}

/// 検査: `--quiz-from`・`--parts` の拡張子と枚数・`--parts` と一緒に使うもの・刺激
pub(super) fn check_parts(o: &Opt) -> Result<(), String> {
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
        let grid = o.kinds.only() == Some(Kind::Glyph) && o.digit_set.num("grid") > 0.0;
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
    Ok(())
}

/// 検査: 部品箱の音（合図の表・曲・効果音・はまる音・ジャジャーン・完成形の文字・箱の音・ドラムロール・ジングル）。名前だけで、ファイルに触る `check_audio` は `run` の頭
pub(super) fn check_parts_sound(o: &Opt) -> Result<(), String> {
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
        finale::FinaleText::from(&finale_rows(o), &o.finale_set)?;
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
    Ok(())
}

/// 検査と値を決める所: 逆向きの型・**クイズの演出（`parts_quiz`）と雪崩（`parts_avalanche`）を決める**・文言の数・題・`--quiz-texts`・`--answer`・`--quiz` と `--movie` の拡張子
pub(super) fn settle_parts(o: &mut Opt) -> Result<(), String> {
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
    Ok(())
}

/// 検査と値を決める所: 動画の入力・`--video`（**図形の数の既定を入れる**）・動画の層
pub(super) fn check_video(o: &mut Opt) -> Result<(), String> {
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
            ("--digit-order", o.digit_set.str("order") != "free" && o.kinds.only() == Some(Kind::Glyph)),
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
        if !o.given.shapes && o.style.is_none_or(|st| st.n == PLAIN.n) {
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
    Ok(())
}

/// 検査: 途中の SVG の枚数・書き出しの拡張子と名前の字面の重なり（GDR-CLI-007）
pub(super) fn check_outputs(o: &Opt) -> Result<(), String> {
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
    iocheck::names(&inputs(o, &[]), &outputs(o, &[]))?;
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
    check_video(&mut o)?;
    check_outputs(&o)?;
    Ok(o)
}

/// `--quiz-texts` の値を 3 つの席に分ける（半角のカンマ区切り・前後の空白を削る。GDR-IO-015）
pub(super) fn quiz_words(v: &str) -> Result<[String; 3], String> {
    let w: Vec<String> = v.split(',').map(|x| x.trim().to_string()).collect();
    <[String; 3]>::try_from(w).map_err(|w| format!("--quiz-texts は 3 つの文言をカンマで並べます（ヒント 1・ヒント 2・正解は…。空なら文字なしで止める。今は {} 個）", w.len()))
}

/// エフェクトの動画を書く（GDR-ANIM-017）。種を選び、背景の写真を画面の長い辺 1920 までの大きさにして、写しを動かす
/// 砂で絵が流れる既定の速さ（絵の幅の割合毎秒。GDR-ANIM-023）
pub(super) const SLIDE_SPEED: f64 = 0.09;
