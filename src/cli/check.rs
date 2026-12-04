//! 引数の検査（読む・書き出すファイルの一覧、字の図形・音・下地の一緒に使えないもの）。`src/cli.rs` から移した（GDR-DEV-007）

use super::*;

/// 読むファイルの一覧（GDR-CLI-007）。組み込みの名前（台本の pi-feynman・音の synth など）は入れない。layers は読んだ層の設定
pub(super) fn inputs(o: &Opt, layers: &[Layer]) -> Vec<iocheck::File> {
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
pub(super) fn outputs(o: &Opt, layers: &[Layer]) -> Vec<iocheck::File> {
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

/// 音（曲・効果音）を、描き始める前に確かめる（読めるか・使う所が曲の中か・書き手が音の設定で書けるか。GDR-IO-017・018）
pub(super) fn check_audio(o: &Opt) -> Result<(), String> {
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

/// 開始時の下地（GDR-FIT-025）の組み合わせ。形は「画像・動画の下地で、部品箱の動画があり --ground-fade が 0 でなければフェードの形・
/// それ以外は残す形」。効かないオプションを付けたら誤り（直し方を添える）
pub(super) fn check_ground(o: &Opt) -> Result<(), String> {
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

pub(super) fn check_digit(o: &mut Opt) -> Result<(), String> {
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

/// src の画像の部品（読むファイルの確かめに足す。GDR-CLI-007）: 行の番号付きの名前とパス。src を読めなければ空（誤りは読む所で出す）
pub(super) fn src_images(o: &Opt) -> Vec<iocheck::File> {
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

/// 数字の格子（GDR-FIT-018）の検査: 列の数・付けたオプションの組み合わせ
pub(super) fn digit_grid_check(o: &Opt) -> Result<(), String> {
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
        ("-n", o.given.shapes),
        ("-k", o.given.searches),
        ("--batch", o.given.batch),
        ("--pow", o.given.pow),
        ("--seed", o.given.seed),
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
