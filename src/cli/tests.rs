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

/// 層だけの目標の絵 input=（GDR-LAYER-006）: 入力と同じ絵なら結果は同じ・違う絵ならその層だけが変わる・大きさの違いとないファイルは描く前に誤り
#[test]
fn layer_input_picture() {
    let d = std::env::temp_dir().join(format!("kasane_layer_input_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    // w×h の 1 色の地に、左半分だけ別の色（BMP・24 ビット）
    let bmp = |w: usize, h: usize, left: [u8; 3]| {
        let mut px = Vec::new();
        for _ in 0..h {
            for x in 0..w {
                px.extend(if x < w / 2 { left } else { [255u8; 3] });
            }
            px.resize(px.len().div_ceil(4) * 4, 0);
        }
        let mut b = b"BM".to_vec();
        for v in [54 + px.len() as u32, 0, 54, 40, w as u32, h as u32, 1 | 24 << 16, 0, px.len() as u32, 2835, 2835, 0, 0] {
            b.extend(v.to_le_bytes());
        }
        b.extend(&px);
        b
    };
    let put = |n: &str, b: Vec<u8>| std::fs::write(d.join(n), b).unwrap();
    put("in.bmp", bmp(16, 16, [0; 3]));
    put("same.bmp", bmp(16, 16, [0; 3]));
    put("red.bmp", bmp(16, 16, [0, 0, 200]));
    put("small.bmp", bmp(8, 16, [0; 3]));
    let p = |s: &str| d.join(s).to_string_lossy().into_owned();
    // 層ごとの SVG（a_bg.svg・a_fg.svg）の、設定の行を除いた中身
    let run = |key: &str| {
        put("l.txt", format!("bg n=12 {key}\nfg n=6 region=r.txt\n").into_bytes());
        put("r.txt", b"4 4 12 4 12 12 4 12\n".to_vec());
        let (code, e) = run_args(format!("{} {} --layers {} -s 64", p("in.bmp"), p("a.svg"), p("l.txt")).split_whitespace().map(String::from));
        let body = |n: &str| std::fs::read_to_string(p(n)).unwrap_or_default().split_once("</metadata>").map(|v| v.1.to_string()).unwrap_or_default();
        (code, e, body("a_bg.svg"), body("a_fg.svg"))
    };
    let (code, e, bg, fg) = run("");
    assert!(code == 0 && !bg.is_empty() && !fg.is_empty(), "{e}");
    let (code, e, bg2, fg2) = run("input=same.bmp");
    assert!(code == 0 && bg2 == bg && fg2 == fg, "{e}");
    let (code, e, bg3, fg3) = run("input=red.bmp");
    assert!(code == 0 && bg3 != bg && fg3 == fg, "{e}");
    let (code, e, ..) = run("input=small.bmp");
    assert!(code == 1 && e.contains("層 bg: input の絵は入力の絵と同じ大きさ（16×16）"), "{e}");
    let (code, e, ..) = run("input=nai.bmp");
    assert!(code == 1 && e.contains("層 bg の input"), "{e}");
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

/// 手書きのオプションの数の範囲: 誤りの文・境目・読めない値・誤りの順・既定（GDR-DEV-018）
#[test]
fn hand_numbers() {
    let q = "--quiz q.mp4 --quiz-from lines --quiz-color-len";
    let e = "--effect e.mp4 --effect-len";
    let (am, di, co) = ("--effect e.mp4 --effect-amount", "--effect e.mp4 --effect-dim", "--effect e.mp4 --effect-count");
    // 書き方・通る値（境目）・範囲の外の値・誤りの文
    let table: &[(&str, &[&str], &[&str], &str)] = &[
        ("-n", &["1", "1000000"], &["0", "1000001"], "--shapes は 1〜1000000 です"),
        ("-s", &["1", "8192"], &["0.5", "8193", "nan", "inf"], "--size は 1〜8192 の数です"),
        ("-k", &["1", "1024"], &["0", "1025"], "--searches は 1〜1024 です"),
        ("--batch", &["1", "1024"], &["0", "1025"], "--batch は 1〜1024 です"),
        ("-j", &["1", "1024"], &["0", "1025"], "--threads は 1〜1024 です"),
        ("--frame-threads", &["1", "1024"], &["0", "1025"], "--frame-threads は 1〜1024 です"),
        ("--colors", &["2", "64"], &["1", "65"], "--colors は 2〜64 です"),
        ("--parts p.mp4 -n 100 --parts-pause", &["0", "5"], &["-1", "5.1", "nan"], "--parts-pause は 0〜5（秒）です"),
        (q, &["0.5", "3"], &["0.4", "3.1", "nan"], "--quiz-color-len は 0.5〜3 です"),
        (am, &["0.1", "5"], &["0.05", "5.1", "nan"], "--effect-amount は 0.1〜5 です"),
        (di, &["0", "1"], &["-0.1", "1.1", "nan"], "--effect-dim は 0〜1 です"),
        (e, &["10", "60"], &["9", "61", "nan"], "--effect-len は 10〜60（秒）です"),
        ("-a", &["0.001", "1"], &["0", "1.1", "nan"], "--alpha は 0 より大きく 1 以下です"),
        ("--pow", &["0.1"], &["0", "nan", "inf"], "--pow は 0 より大きい数です"),
        ("--holes h.txt --grow", &["0"], &["-1", "nan", "inf"], "--grow は 0 以上の数です"),
    ];
    for (o, ok, ng, want) in table {
        for v in *ok {
            let r = args(&format!("a.png b.svg {o} {v}"));
            assert!(r.is_ok(), "{o} {v}: {:?}", r.err());
        }
        for v in *ng {
            assert_eq!(args(&format!("a.png b.svg {o} {v}")).unwrap_err(), *want, "{o} {v}");
        }
        let name = o.split(' ').next_back().unwrap();
        assert_eq!(args(&format!("a.png b.svg {o} x")).unwrap_err(), format!("{name} の値が読めません: x"));
    }
    for v in ["1", "10000"] {
        assert!(args(&format!("a.png b.svg {co} {v}")).is_ok());
    }
    for v in ["0", "10001", "x"] {
        assert_eq!(args(&format!("a.png b.svg {co} {v}")).unwrap_err(), format!("--effect-count は 1〜10000 の整数（画面の中に同時に出ている枚数の平均）です: {v}"));
    }
    // 誤りの順: 種類ごとの検査は範囲より先・読む時に見るものは書いた順
    let err = |s: &str| args(&format!("a.png b.svg {s}")).unwrap_err();
    assert!(err("--effect e.mp4 --effect-type wildfire --effect-len 5").starts_with("野火の広がる時間が足りません"));
    assert!(err("--effect-len 61").contains("--effect と一緒に"));
    assert_eq!(err("--colors 1 --effect-dim 3"), "--colors は 2〜64 です");
    // 既定
    let o = args("a.png b.svg").unwrap();
    assert_eq!((o.shapes, o.alpha, o.pow, o.grow, o.seed, o.parts_pause), (45000, 0.5, 12.0, 3.0, 0, 0.5));
}

/// 手書きのオプションの一覧（hand_name）が read_args の腕と同じか（足し忘れると 2 回の誤りが効かない）
#[test]
fn hand_names_match_arms() {
    let src = include_str!("args.rs");
    let body = &src[src.find("fn read_args(").unwrap()..];
    let body = &body[..body.find("s if o.hype_set.take").unwrap()];
    let arms: Vec<&str> = body.lines().map(str::trim).filter(|l| l.starts_with('"') && l.contains("=>")).collect();
    assert!(arms.len() >= 70, "腕が見つかりません（錨の fn read_args( を確かめる）: {}", arms.len());
    for line in arms {
        let head = &line[..line.find("=>").unwrap()];
        for name in head.split('|').map(|s| s.trim().trim_matches('"')).filter(|s| s.starts_with('-') && *s != "--digit-read") {
            assert!(hand_name(name).is_some(), "hand_name に {name} がありません");
        }
    }
}

/// 読み取りが受け付けるオプションは、どれも使い方に行の頭の見出しとして出る（説明の中に名前が出るだけでは足りない）
#[test]
fn usage_lists_every_option() {
    let o = args("a.png b.svg").unwrap();
    macro_rules! sets {
        ($($f:ident)*) => { [$((stringify!($f), &o.$f)),*] };
    }
    let sets = sets!(hype_set music_set audio_set cue_set synth_set fanfare_set drumroll_set whoosh_set finale_set se_set jingle_set fire_set hole_set
        video_set grain_set breathe_set movie_set song_set orbit_set toss_set digit_set stream_set order_set av_set shot_set ground_set);
    // 表の一覧は read_args の腕と同じ（表を足したら、ここと usage.rs にも足す）
    let read: Vec<&str> = include_str!("args.rs").lines().filter_map(|l| l.trim().strip_prefix("s if o.")?.split_once(".take(").map(|x| x.0)).collect();
    assert_eq!(read, sets.map(|s| s.0), "read_args の表の腕と、このテストの一覧が違います");
    // 見出し: 字下げの浅い行の、説明（空白 2 つ）の前の `--名前`
    let u = usage();
    let heads: Vec<&str> = u
        .lines()
        .filter(|l| l.len() - l.trim_start().len() <= 6)
        .flat_map(|l| l.trim_start().split("  ").next().unwrap().split_whitespace())
        .map(|w| w.trim_end_matches(','))
        .filter(|w| w.starts_with("--"))
        .collect();
    // 使い方から隠した機能（撃ち込む UI・blackhole-move）。--parts-burst は対の --no-parts-burst の行の説明にある
    let hidden = |n: &str| n.starts_with(parts::shot::PREFIX) || effect::hole::MOVE_KEYS.iter().any(|k| n == format!("--effect-hole-{k}")) || n == "--parts-burst";
    let names = HAND.iter().chain(&["--args", "--digit-read"]).map(|s| s.to_string()).chain(sets.iter().flat_map(|s| s.1.names()));
    let miss: Vec<String> = names.filter(|n| !hidden(n) && !heads.contains(&n.as_str())).collect();
    let twice: Vec<&str> = heads.iter().filter(|h| heads.iter().filter(|x| x == h).count() > 1).copied().collect();
    assert!(twice.is_empty(), "2 つの話題に出ています: {twice:?}");
    // 文の中で指す話題と、案内に出る名前が実在する
    for w in u.split("-h ").skip(1).map(|r| r.split(|c: char| !(c.is_ascii_lowercase() || c == '-')).next().unwrap()).filter(|w| !w.is_empty() && *w != "all") {
        assert!(TOPICS.iter().any(|t| t.name == w), "無い話題を指しています: -h {w}");
    }
    let g = guide();
    for w in g.split_whitespace().filter(|w| w.starts_with("--")) {
        assert!(heads.contains(&w), "案内に無いオプションがあります: {w}");
    }
    let wide = |l: &str| l.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum::<usize>();
    assert!(g.lines().count() <= 45 && g.lines().all(|l| wide(l) <= 100), "案内は 45 行・幅 100 桁まで（GDR-CLI-012）: {} 行・{:?} 桁", g.lines().count(), g.lines().map(wide).max());
    assert!(miss.is_empty(), "使い方（src/cli/usage.rs）に見出しがありません: {}", miss.join("・"));
}

/// 親が無くて効かない指定は知らせる。親があれば知らせない・既定と同じ値でも知らせる（GDR-CLI-010）
#[test]
fn unused_options_are_told() {
    let un = |s: &str| unused(&args(&format!("a.png b.svg {s}")).unwrap(), &[]);
    let told = |s: &str, want: &str| assert_eq!(un(s).as_deref(), Some(format!("使わない指定: {want}").as_str()), "{s}");
    told("--fill h", "--fill（--holes と一緒に使います）");
    told("--grow 3 --fill v", "--fill・--grow（--holes と一緒に使います）");
    told("--quiz-from shapes --preview-mode mouse", "--quiz-from（--quiz と一緒に使います）・--preview-mode（--preview と一緒に使います）");
    told("--parts-pause 0.5", "--parts-pause（--parts と一緒に使います）");
    for s in ["", "--holes h.txt --fill v --grow 5", "--quiz q.mp4 --quiz-from shapes", "-n 100 --parts p.mp4 --parts-pause 0.5", "--layers l.txt --preview p.html --preview-mode mouse"] {
        assert_eq!(un(s), None, "{s}");
    }
    assert!(args("a.png b.svg --quiz-from lines").is_err() && args("a.png b.svg --preview-mode scroll").is_err() && args("a.png b.svg --parts-pause 1").is_err());
    let ls = layers::parse("bg n=20 fill=v grow=5\nmid holes=h.txt fill=v\nfront n=3", std::path::Path::new("."), 10, 3.0).unwrap();
    let o = args("a.png b.svg --layers l.txt").unwrap();
    assert_eq!(unused(&o, &ls).as_deref(), Some("使わない指定: 層 bg の fill・grow（holes と一緒に使います）"));
}

/// 足した語は、前からの語と同じ値になり、使い方には足した語が出る（GDR-CLI-011）
#[test]
fn new_words_equal_old_words() {
    let toss = |v: &str| args(&format!("a.mp4 b.svg --toss t.mp4 --toss-to c.png --toss-video-audio {v}")).unwrap().toss_set;
    assert!(toss("off") == toss("none") && toss("off") != toss("on"));
    let e = args("a.mp4 b.svg --toss t.mp4 --toss-to c.png --toss-video-audio off --toss-video-volume 1").unwrap_err();
    assert!(e.contains("--toss-video-audio on と"), "{e}");
    let end = |v: &str| {
        let mut s = effect::video::defaults();
        s.take("--effect-video-end", &mut [v.to_string()].into_iter()).map(|_| s)
    };
    assert!(end("stop, loop").unwrap() == end("hold,loop").unwrap());
    assert!(end("off=none").is_err() && end("stop=hold").is_err() && end("rest").unwrap_err().contains("loop・stop を"));
    let u = usage();
    assert!(u.contains("--toss-video-audio off|on  ") && u.contains("（既定 off）") && u.contains("--effect-video-end loop|stop,…"));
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
    // 話題（GDR-CLI-012）: すぐ次の語だけを見る・知らない話題も終了コード 0・-h より前の誤りは今のまま
    for t in TOPICS {
        let (code, b) = run(&format!("-h {}", t.name));
        assert!(code == 0 && b.starts_with(&format!("■ {}（", t.name)) && u.contains(&format!("\n  {} ", t.name)), "{b}");
    }
    assert_eq!(run("--help all"), (0, usage()));
    assert_eq!(run("a.png b.svg -h --nai toss"), (0, u.clone()));
    assert_eq!(run("-h toss --nai").1, run("-h toss").1);
    let (code, b) = run("-h tos");
    assert!(code == 0 && b.contains("toss") && b.lines().count() == 2, "{b}");
    assert_eq!(run("--nai -h").0, 2);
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
    assert_eq!(o.kinds.only(), Some(Kind::Glyph));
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
    assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ --digit-grid 24").is_ok());
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-chars ab", "--digit-chars");
    err("a.png b.svg --style aa --digit-order-text がんばれ", "作風 aa");
    err("a.png b.svg --shape digit --digit-order-text がんばれ -n 1500 --parts p.mp4 --parts-hype --parts-hype-meter-digits on", "文の順");
    err("a.png b.svg --shape digit --digit-chars ab -n 1500 --parts p.mp4 --parts-hype --parts-hype-meter-digits on", "文字の図形");
    err("a.mp4 b.svg --video c.mp4 --shape digit --digit-order-text がんばれ", "文の順");
    // 文の字を置く時と文の字だけの縛り（GDR-FIT-026）
    assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at tail --digit-order-text-min 8 --digit-order-text-max 12 --digit-order-text-tilt 20").is_ok());
    assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at spread --digit-order-text-force off").is_ok());
    err("a.png b.svg --shape digit --digit-order-text-at tail", "文の順");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at tail --digit-order-fill repeat", "図形のとき");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at spread --digit-order-fill kaomoji", "図形のとき");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-min 6 --digit-order-text-max 5", "下限");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at sometime", "--digit-order-text-at");
    // 文のブロック（GDR-FIT-027）
    assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at block --digit-order-text-box 0.1,0.1,0.9,0.4 --digit-order-text-align left --digit-order-text-color ffffff").is_ok());
    assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at block --digit-order-space skip --digit-order-text-break flow --digit-order-text-min 6").is_ok());
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-box 0,0,1,1", "block と一緒に使います");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at block --digit-order-text-tilt 10", "使えません");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at block --digit-order-text-size 9 --digit-order-text-min 6", "一緒に使えません");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at block --digit-order-text-box 0.5,0,0.4,1", "左 < 右");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at block --digit-order-text-box 0,0,1", "4 つ");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at block --digit-order-text-color red", "contrast・fit・rrggbb");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-text-at block --digit-order-unit word", "unit char");
    err("a.png b.svg --shape digit --digit-order-file x.bin --digit-order-file-as hex --digit-order-text-at block", "text・lossy");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-space keep", "ブロック");
    // 文の順の格子（GDR-FIT-028）
    assert!(args("a.png b.svg --shape digit --digit-grid 40 --digit-order-text がんばれ --digit-order-sep ♪ --digit-order-space skip --digit-text t.txt").is_ok());
    assert!(args("a.png b.svg --style binary --digit-order-text がんばれ --digit-font HiraginoSans-W6").is_ok());
    assert!(args("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-fill repeat --digit-order-sep ♪").is_ok());
    err("a.png b.svg --shape digit --digit-grid 40 --digit-order-text がんばれ --digit-order-fill ellipse", "repeat だけ");
    err("a.png b.svg --shape digit --digit-grid 40 --digit-order-text がんばれ --digit-grid-pick ink", "文の順の格子");
    err("a.png b.svg --shape digit --digit-grid 40 --digit-order-text がんばれ --digit-order-unit word", "unit char");
    err("a.png b.svg --shape digit --digit-grid 40 --digit-order-text がんばれ --digit-order-text-at tail", "格子");
    err("a.png b.svg --shape digit --digit-order-text がんばれ --digit-order-sep ♪", "繰り返す");
    err("a.png b.svg --shape digit --digit-order-sep ♪", "文の順");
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
    err("a.mp4 b.svg", "--video・--toss か野火");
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
    // 部品が飛ぶ順（GDR-ANIM-056）: 雪崩（既定の雪崩を含む）かストリーム UI と。雪崩の時間は雪崩だけ。順によらず雪崩が決まってから見る
    let ok = |s: &str| args(s).is_ok();
    assert!(ok("a b.svg -n 2000 --parts p.mp4 --parts-avalanche --parts-order-pattern spiral --parts-order-at 50%,50%"));
    assert!(ok("a b.svg -n 2000 --parts-order-pattern ring --parts p.mp4 --parts-quiz"));
    assert!(ok("a b.svg -n 2000 --parts p.mp4 --parts-reverse --parts-order-pattern random"));
    assert!(ok("a b.svg -n 2000 --parts p.mp4 --parts-ui stream --parts-order-pattern ring --parts-order-at 30%,40%+70%,60%"));
    assert!(ok("a b.svg -n 2000 --parts p.mp4 --parts-avalanche --parts-avalanche-len 12 --parts-avalanche-next 0"));
    assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-order-pattern ring").unwrap_err().contains("雪崩"));
    assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-quiz --no-parts-avalanche --parts-order-pattern ring").is_err());
    assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui stream --parts-avalanche-len 9").unwrap_err().contains("雪崩"));
    assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-ui shot --parts-order-pattern ring").is_err());
    assert!(args("a b.svg -n 2000 --parts-order-pattern ring").is_err());
    assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-avalanche --parts-order-pattern bogus").is_err());
    assert!(args("a b.svg -n 2000 --parts p.mp4 --parts-avalanche --parts-order-turns 4").unwrap_err().contains("spiral"));
    // ストリーム UI の数字の図形で、列の順に意味があるときは並べ替えない
    assert!(args("a b.svg -n 2000 --shape digit --digit-order pi --parts p.mp4 --parts-ui stream --parts-order-pattern ring").unwrap_err().contains("列の順"));
    assert!(ok("a b.svg -n 2000 --shape digit --parts p.mp4 --parts-ui stream --parts-order-pattern ring"));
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
    assert_eq!(files, std::slice::from_ref(&fp));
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
                opts::Ty::Choice(_, d) | opts::Ty::Text(d) | opts::Ty::Color(d) | opts::Ty::Colors(d) | opts::Ty::List(_, d) | opts::Ty::Nums(_, _, d) | opts::Ty::NumsAuto(_, _, d) | opts::Ty::Words(_, d) | opts::Ty::ColorsAuto(d) => d.replace(' ', "\u{1}"),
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
    assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type mirage").is_err());
    // sway・motion は描く所の外を透明に（GDR-ANIM-057）
    assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type sway --effect-color d8665e").is_ok());
    assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type motion --effect-color d8665e").is_ok());
    assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type tornado-away").is_err());
    assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type sand").is_ok());
    assert!(args("a b.svg --effect e.mov --effect-alpha --effect-type sand-away --effect-slide none").is_ok());
    assert!(args("a b.svg --effect-alpha").is_err());
    // そよぐ（GDR-ANIM-027）
    assert_eq!(args("a b.svg --effect e.mp4 --effect-type sway --effect-sway d8665e:speed=0.75 --effect-sway 2f8597,3f95a0:amp=1.2").unwrap().effect_sway.len(), 2);
    assert!(args("a b.svg --effect e.mp4 --effect-type sway --effect-color d8665e").is_ok());
    assert!(args("a b.svg --effect e.mp4 --effect-type sway").is_err());
    assert!(args("a b.svg --effect e.mp4 --effect-type snow --effect-sway d8665e").is_err());
    assert!(args("a b.svg --effect e.mp4 --effect-type sway --effect-color d8665e --effect-sway 2f8597").is_err());
    // 色の動き（GDR-ANIM-047）と確かめの SVG（GDR-ANIM-048）
    let m = args("a b.svg --effect e.mp4 --effect-type motion --effect-motion d8665e:move=turn:tilt=60 --effect-motion 2f8597:move=swing:angle=20").unwrap();
    assert_eq!(m.effect_motion.len(), 2);
    assert!(args("a b.svg --effect e.mp4 --effect-type motion --effect-color d8665e").is_ok());
    assert!(args("a b.svg --effect e.mp4 --effect-type motion").unwrap_err().contains("--effect-motion"));
    assert!(args("a b.svg --effect e.mp4 --effect-type sway --effect-motion d8665e").is_err());
    assert!(args("a b.svg --effect e.mp4 --effect-type motion --effect-color d8665e --effect-motion 2f8597").is_err());
    assert!(args("a b.svg --effect e.mp4 --effect-type motion --effect-motion d8665e:angle=20").unwrap_err().contains("move=spin では使いません"));
    assert!(args("a b.svg --effect e.mp4 --effect-type motion --effect-color d8665e --effect-pick p.svg").is_ok());
    assert!(args("a b.svg --effect e.mp4 --effect-type sway --effect-color d8665e --effect-pick p.svg").is_ok());
    assert!(args("a b.svg --effect e.mp4 --effect-type snow --effect-pick p.svg").unwrap_err().contains("--effect-pick"));
    assert!(args("a b.svg --effect e.mp4 --effect-type motion --effect-color d8665e --effect-pick p.png").is_err());
    assert!(args("a b.svg --effect-type motion --effect-color d8665e --effect-pick p.svg").is_err());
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
    let ly = Layer { name: String::new(), n: 5, region: None, holes: None, input: None, fill: Fill::Horizontal, grow: 0.0, depth: 0.0, kinds: Kinds::default(), colors: None, palette: None, mv: Default::default(), angle: 6.0, film: Default::default(), line: String::new() };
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
    let ly = Layer { name: String::new(), n: 5, region: None, holes: None, input: None, fill: Fill::Horizontal, grow: 0.0, depth: 0.0, kinds: Kinds::parse("digit").unwrap(), colors: None, palette: None, mv: Default::default(), angle: 6.0, film: Default::default(), line: String::new() };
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
        None => vec![Layer { name: String::new(), n: 30, region: None, holes: None, input: None, fill: Fill::Horizontal, grow: 3.0, depth: 0.0, kinds: Kinds::default(), colors: None, palette: None, mv: Default::default(), angle: 6.0, film: Default::default(), line: String::new() }],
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

/// 値が無いときの文（GDR-CLI-009）。腕の名前と文の名前が同じ 38 腕と、文が別の 3 腕を字まで固定する（GDR-DEV-012 の段 0）
#[test]
fn missing_value_messages() {
    const SAME: [&str; 38] = [
        "--anim", "--answer", "--camera", "--effect", "--effect-at", "--effect-color", "--effect-count", "--effect-motion", "--effect-pick", "--effect-region", "--effect-slide", "--effect-sway", "--effect-type",
        "--effect-under", "--fill", "--ground", "--holes", "--layers", "--morph", "--movie", "--palette", "--parts", "--parts-cues", "--parts-finale-text", "--parts-jingle",
        "--parts-music", "--parts-script", "--parts-se", "--parts-texts", "--parts-ui", "--preview", "--quiz", "--quiz-texts", "--region", "--style", "--title", "--to", "--video",
    ];
    for k in SAME {
        assert_eq!(args(&format!("a.png b.svg {k}")).unwrap_err(), format!("{k} に値がありません"));
    }
    let other = [
        ("-q", "-q に値がありません（draft・low・normal・high・max）"),
        ("--quality", "-q に値がありません（draft・low・normal・high・max）"),
        ("--aspect", "--aspect に値がありません（例 9:16）"),
        ("--shape", "--shape に値がありません（図形の数は -n / --shapes）"),
    ];
    for (k, e) in other {
        assert_eq!(args(&format!("a.png b.svg {k}")).unwrap_err(), e);
    }
}

/// 動画のコマを描く働き手の数のオプション（GDR-PERF-003）
#[test]
fn frame_options() {
    assert_eq!(memory_size("--frame-memory", "512m"), Ok(512 << 20));
    assert_eq!(memory_size("--frame-memory", "1G"), Ok(1 << 30));
    assert_eq!(memory_size("--frame-memory", "1.5g"), Ok(3 << 29));
    assert!(memory_size("--frame-memory", "100k").unwrap_err().contains("1m〜1t"));
    assert!(memory_size("--frame-memory", "1x").unwrap_err().contains("512m・1g"));
    let o = args("a.png b.svg --frame-threads 2 --frame-memory 64m").unwrap();
    assert_eq!((o.frame_threads, o.frame_memory), (Some(2), 64 << 20));
    let o = args("a.png b.svg -j 3").unwrap();
    assert_eq!(frame_cfg(&o).threads, 3);
    assert!(args("a.png b.svg --frame-threads 0").unwrap_err().contains("1〜1024"));
}

/// -V・--version は版を出して終了コード 0（GDR-DEV-017）
#[test]
fn version_option() {
    let run = |s: &str| run_args(s.split_whitespace().map(String::from));
    let want = format!("kasane {}", env!("CARGO_PKG_VERSION"));
    assert_eq!(run("--version"), (0, want.clone()));
    assert_eq!(run("-V"), (0, want));
}

/// 描いてから動画にする出口（`--breathe`。GDR-ANIM-054）の引数
#[test]
fn show_args() {
    let err = |s: &str, want: &str| {
        let e = args(s).unwrap_err();
        assert!(e.contains(want), "{s}: {e}");
    };
    let o = args("a.png b.svg --breathe c.mp4").unwrap();
    assert_eq!((o.shapes, o.show_shapes, show(&o)), (2500, true, Some(("--breathe", "c.mp4", 2500))));
    // 図形の数は 書いた数 → 作風の数 → 動画の既定
    assert_eq!(args("a.png b.svg --breathe c.mp4 -n 300").unwrap().shapes, 300);
    assert_eq!(args("a.png b.svg --breathe c.mp4 --style poster").unwrap().shapes, 4500);
    let o = args("a.png b.svg --breathe c.mp4 --style mono").unwrap();
    assert_eq!((o.shapes, o.show_shapes), (2500, true));
    assert!(args("a.png b.svg --breathe c.mp4 --aspect 9:16 --region r.txt --holes h.txt --ground 000000 --colors 5").is_ok());
    err("a.png b.svg --breathe-count 4", "--breathe-count は --breathe と一緒に使います");
    err("a.png b.svg --breathe c.mov", "--breathe は .mp4");
    err("a.png b.svg --breathe c.mp4 --breathe-count 1", "--breathe-count は 2〜60");
    err("a.png b.svg --breathe c.mp4 --breathe-count 2.5", "整数");
    err("a.png b.svg --breathe c.mp4 --breathe-keep 1", "0〜0.95");
    for (a, k) in [
        ("--movie m.mp4", "--movie"),
        ("--quiz m.mp4", "--quiz"),
        ("--morph m.mp4 --to c.png", "--morph"),
        ("--parts m.mp4 -n 100", "--parts"),
        ("--effect m.mp4 --effect-type fire", "--effect"),
        ("--layers l.txt", "--layers"),
        ("-e 100", "-e"),
        ("--style sketch --no-paper", "--no-paper"),
        ("--shape digit", "--shape digit"),
        ("--style stainedglass", "縁の線"),
    ] {
        err(&format!("a.png b.svg --breathe c.mp4 {a}"), k);
    }
}

/// 彫刻 `--orbit`（GDR-ANIM-052）の引数
#[test]
fn orbit_args() {
    let err = |s: &str, want: &str| {
        let e = args(&format!("a.png b.svg {s}")).unwrap_err();
        assert!(e.contains(want), "{s}: {e}");
    };
    let k = "--orbit c.mp4 --orbit-to d.png";
    let o = args(&format!("a.png b.svg {k}")).unwrap();
    assert_eq!((o.shapes, show(&o).unwrap().0), (15000, "--orbit"));
    assert!(args(&format!("a.png b.svg {k} --aspect 9:16 --shape triangle --orbit-to-shape rect --orbit-to-n 500 --colors 4")).is_ok());
    err("--orbit c.mp4", "--orbit-to 絵");
    err("--orbit-to d.png", "--orbit-to は --orbit と一緒に使います");
    err(&format!("{k} --breathe e.mp4"), "--orbit と --breathe は一緒に使えません");
    err(&format!("{k} --region r.txt"), "--region");
    err(&format!("{k} --holes r.txt"), "--holes");
    err(&format!("{k} --ground 000000"), "--ground");
    err(&format!("{k} --movie m.mp4"), "--movie");
    err(&format!("{k} --orbit-to-shape digit"), "digit は使えません");
    err(&format!("{k} --orbit-to-n 10.5"), "整数");
    err(&format!("{k} --orbit-camera 1"), "より大きく");
    err(&format!("{k} --orbit-flip 1,2"), "3 つ");
    err("--orbit d.mp4 --orbit-to d.mp4", "d.mp4");
}

/// 投げる動画 `--toss`（GDR-ANIM-059）の引数
#[test]
fn toss_args() {
    let err = |s: &str, want: &str| {
        let e = args(&format!("a.png b.svg {s}")).unwrap_err();
        assert!(e.contains(want), "{s}: {e}");
    };
    let k = "--toss c.mp4 --toss-to d.png,e.png";
    let o = args(&format!("a.png b.svg {k}")).unwrap();
    assert_eq!((o.shapes, show(&o).unwrap().0, o.alpha, o.kinds.label()), (60000, "--toss", 0.94, "rect".into()));
    let o = args(&format!("a.png b.svg {k} --shape ellipse -a 0.8 -n 500 --aspect 16:9 --seed 3 --toss-dir left,up")).unwrap();
    assert_eq!((o.shapes, o.alpha, o.kinds.label()), (500, 0.8, "ellipse".into()));
    err("--toss c.mp4", "--toss-to 絵");
    err("--toss-to d.png", "--toss-to は --toss と一緒に使います");
    err("--toss c.mov --toss-to d.png", ".mp4");
    err(&format!("{k} --orbit e.mp4 --orbit-to f.png"), "一緒に使えません");
    for x in ["--region r.txt", "--holes r.txt", "--ground 000000", "--style brush", "--colors 4", "--palette ff0000,00ff00", "-k 3", "--batch 2", "--pow 2", "--movie m.mp4", "--layers l.txt", "-e 10"] {
        err(&format!("{k} {x}"), "一緒に使えません");
    }
    for x in ["triangle", "ellipse,rect"] {
        err(&format!("{k} --shape {x}"), "どちらか 1 つ");
    }
    err(&format!("{k} --shape digit"), "使えません");
    err("--toss e.mp4 --toss-to d.png,e.mp4", "e.mp4");
    // 動画の絵（GDR-ANIM-060）
    for x in ["a.mov b.svg --toss c.mp4 --toss-to d.png", "a.png b.svg --toss c.mp4 --toss-to d.m4v,e.png --toss-video-end loop"] {
        assert!(args(x).is_ok(), "{x}");
    }
    err(&format!("{k} --toss-video-from fly"), "動画の絵（");
    err("--toss c.mp4 --toss-to d.mp4 --toss-side one", "動画の絵と一緒に使えません");
    let e = args("a.mp4 b.svg --toss c.mp4 --toss-to d.png --effect-video-start 1").unwrap_err();
    assert!(e.contains("--effect-video-start は動画の層"), "{e}");
}

/// 曲が描く絵 `--song`（GDR-ANIM-053）の引数
#[test]
fn song_args() {
    let err = |s: &str, want: &str| {
        let e = args(&format!("a.png b.svg {s}")).unwrap_err();
        assert!(e.contains(want), "{s}: {e}");
    };
    let k = "--song c.mp4 --song-music d.wav";
    let o = args(&format!("a.png b.svg {k}")).unwrap();
    assert_eq!((o.shapes, show(&o).unwrap().0), (10000, "--song"));
    assert!(args(&format!("a.png b.svg {k} --aspect 9:16 --region r.txt --ground 000000 --shape rect --song-len 30")).is_ok());
    err("--song c.mp4", "--song-music 曲");
    err("--song-music d.wav", "--song-music は --song と一緒に使います");
    err(&format!("{k} --breathe e.mp4"), "--song と --breathe は一緒に使えません");
    err(&format!("{k} --parts p.mp4 -n 100"), "--parts");
    err(&format!("{k} --song-split 100"), "2 つ");
    err(&format!("{k} --song-len 0.5"), "1〜600");
    err("--song d.mp4 --song-music d.mp4", "d.mp4");
}

/// 種を途中から替えても、境目までの図形は同じ（色を絵から選ぶときも。GDR-ANIM-054）
#[test]
fn reseed_keeps_the_first_shapes() {
    let run = |s: &str, at: usize, threads: usize| {
        let mut o = args(&format!("a.png b.svg --breathe c.mp4 -n 40 -s 24 --batch 4 {s}")).unwrap();
        o.threads = threads;
        let (w, h) = (24, 18);
        let px: Vec<f64> = (0..w * h).flat_map(|i| [(i % w * 6) as f64, (i / w * 8) as f64, rng::hash01(9, (i % w / 3) as u64, (i / w / 3) as u64) * 255.0]).collect();
        let work = Work { ow: w, oh: h, w, h, k: 1.0, px, opaque: None, orig: None, hi: None };
        let cm = Common { o: &o, size: 24.0, batch: 4, searches: 1, digit: None };
        let ly = Layer { name: String::new(), n: 40, region: None, holes: None, input: None, fill: o.fill, grow: 0.0, depth: 0.0, kinds: o.kinds, colors: o.colors, palette: None, mv: Default::default(), angle: 6.0, film: Default::default(), line: String::new() };
        let t0 = std::time::Instant::now();
        let a = draw(&cm, &work, &ly, t0).unwrap();
        let mk = |i| draw_with(&cm, &work, &ly, t0, &Extra { reseed: Some((at, breathe::seed_of(0, i))), keep: true, quiet: true, ..Extra::default() }).unwrap();
        (a.shapes, mk(1), mk(2))
    };
    for s in ["", "--colors 4"] {
        let (a, b, c) = run(s, 20, 1);
        let shapes = |x: &str| x.split_inclusive("/>").map(String::from).collect::<Vec<_>>();
        let (a, bs, cs) = (shapes(&a), shapes(&b.shapes), shapes(&c.shapes));
        let same = |x: &[String], y: &[String]| x.iter().zip(y).take_while(|(p, q)| p == q).count();
        // 重なりで捨てる分があるので、20 個の番号で置いた数は 20 以下
        let (x, y, z) = (same(&a, &bs), same(&a, &cs), same(&bs, &cs));
        assert!(x >= 3 && x < a.len() && y >= 3 && y < a.len() && z >= 3 && z < bs.len(), "{s}: {x} {y} {z} / {}", a.len());
        assert_eq!(b.placed.len(), b.count);
        // スレッドの数によらない
        assert_eq!(run(s, 20, 3).1.shapes, b.shapes);
        // 境目が 0 なら頭から替わる
        assert_ne!(shapes(&run(s, 0, 1).1.shapes)[0], a[0], "{s}");
    }
}

/// 制作の過程の動画の拡張子と `--movie-*`（GDR-IO-028）
#[test]
fn movie_mov_and_values() {
    let err = |s: &str, want: &str| {
        let e = args(s).unwrap_err();
        assert!(e.contains(want), "{s}: {e}");
    };
    assert!(args("a.png b.svg --movie m.mov").is_ok());
    assert!(args("a.png b.svg --movie m.MOV --movie-base fade --movie-paint 4 --movie-hold 0 --movie-pow 1").is_ok());
    assert!(args("a.png b.svg --movie m.mp4 --movie-paper 336699").is_ok());
    assert!(args("a.png b.svg --movie m.mov --ground 336699").is_ok());
    err("a.png b.svg --movie m.avi", ".mp4 か、透明付きの .mov");
    err("a.png b.svg --movie-pow 2", "--movie-pow は --movie と一緒に");
    err("a.png b.svg --movie m.mp4 --movie-gap 1", "--movie-gap は層の動画");
    err("a.png b.svg --movie m.mp4 --movie-effect-start end", "--movie-effect-start は層の動画");
    err("a.png b.svg --movie m.mp4 --movie-paper zz", "auto か rrggbb");
    err("a.png b.svg --movie m.mov --movie-paper ffffff", ".mp4 のときだけ");
    err("a.png b.svg --movie m.mov --ground c.png", "画像・動画の下地");
    err("a.png b.svg --movie m.mp4 --movie-paint 0.5", "--movie-paint は 1〜120");
    err("a.png b.svg --movie m.mp4 --movie-base soft", "--movie-base は auto・flat・fade");
    // 層の動画（GDR-ANIM-058）: --layers と一緒なら gap・effect-* を使える
    assert!(args("a.png b.svg --layers l.txt --movie m.mp4 --movie-gap 1 --movie-effect-start end --movie-effect-fade 0").is_ok());
    assert!(args("a.png b.svg --layers l.txt --movie m.mov").is_ok());
}
