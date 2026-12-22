//! 引数の検査（読む・書き出すファイルの一覧、字の図形・音・下地の一緒に使えないもの、`parse_args` から順に呼ぶ区間ごとの検査。GDR-DEV-012）。`src/cli.rs` から移した（GDR-DEV-007）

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
    let orbit_to = o.orbit_set.str("to").trim();
    if !orbit_to.is_empty() {
        v.push(File::new("--orbit-to", orbit_to));
    }
    if o.toss.is_some() {
        for p in o.toss_set.str("to").split(',').map(str::trim).filter(|p| !p.is_empty()) {
            v.push(File::new("--toss-to", p));
        }
    }
    let music = o.song_set.str("music").trim();
    if !music.is_empty() {
        v.push(File::new("--song-music", music));
    }
    one(&mut v, "--region", &o.region);
    one(&mut v, "--holes", &o.holes);
    one(&mut v, "--effect-region", &o.effect_region);
    one(&mut v, "--layers", &o.layers);
    one(&mut v, "--parts-music", &o.music);
    for u in &o.effect_under {
        v.push(File::new("--effect-under", u));
    }
    // 色の組だけの範囲（GDR-ANIM-027・047）
    for f in o.effect_sway.iter().flat_map(|g| &g.region) {
        v.push(File::new("--effect-sway の region", f));
    }
    for f in o.effect_motion.iter().flat_map(|g| &g.region) {
        v.push(File::new("--effect-motion の region", f));
    }
    for l in layers {
        one(&mut v, &format!("--layers の層 {} の region", l.name), &l.region);
        one(&mut v, &format!("--layers の層 {} の holes", l.name), &l.holes);
        one(&mut v, &format!("--layers の層 {} の input", l.name), &l.input);
        // 層の演出の範囲（層の動画のときだけ使う。GDR-ANIM-058）
        if o.movie.is_some() {
            one(&mut v, &format!("--layers の層 {} の effect-region", l.name), &l.film.region);
            for f in l.film.sway.iter().flat_map(|g| &g.region).chain(l.film.motion.iter().flat_map(|g| &g.region)) {
                v.push(File::new(format!("--layers の層 {} の effect-{} の region", l.name, l.film.effect.as_deref().unwrap_or("")), f));
            }
        }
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

/// 動画の出口の一覧（名前・書き先）。動画の出口を足したらここにも足す
fn videos(o: &Opt) -> [(&'static str, &Option<String>); 12] {
    [
        ("--movie", &o.movie),
        ("--quiz", &o.quiz),
        ("--camera", &o.camera),
        ("--anim", &o.anim),
        ("--morph", &o.morph),
        ("--parts", &o.parts),
        ("--effect", &o.effect),
        ("--video", &o.video_out),
        ("--orbit", &o.orbit),
        ("--toss", &o.toss),
        ("--song", &o.song),
        ("--breathe", &o.breathe),
    ]
}

/// 書き出すファイルの一覧（GDR-CLI-007）。kasane が名前を作って書くもの（部品箱の区切りの表・合図の表・層ごとの SVG）も入れる。
/// -e の途中の SVG（出力_N.svg）は出力と同じフォルダ・同じ拡張子なので入れない（出力の確かめで足りる）
pub(super) fn outputs(o: &Opt, layers: &[Layer]) -> Vec<iocheck::File> {
    use iocheck::File;
    let mut v = vec![File::new("出力", &o.output)];
    for (k, p) in videos(o).into_iter().chain([("--preview", &o.preview), ("--effect-pick", &o.effect_pick)]) {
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

/// 字の図形（GDR-FIT-016・018〜022・GDR-IO-025〜027）の引数の検査（`parse_args` から。誤りの文と返す順は変えない。GDR-DEV-006）
pub(super) fn check_digit(o: &mut Opt) -> Result<(), String> {
    if let Some(k) = o.digit_set.given()
        && o.kinds.only() != Some(Kind::Glyph)
    {
        return Err(format!("{k} は --shape digit と一緒に使います"));
    }
    if o.kinds.only() == Some(Kind::Glyph) {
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
        if unit == "image"
            && let Some(k) = ["font", "curve"].iter().find(|k| ds.is_given(k)) {
                return Err(format!("--digit-{k} は --digit-order-unit image と一緒に使えません（画像の部品はフォントを使わない）"));
            }
        if unit == "image" && !platform::AVAILABLE {
            return Err("画像の部品はこの OS では使えません".into());
        }
        // 文の字を置く時と文の字だけの縛り（GDR-FIT-026）
        text_at_check(ds, ot || of, grid)?;
        // 区切り（GDR-FIT-028）: 文を繰り返すときだけ
        if ds.is_given("order-sep") {
            if !(ot || of) {
                return Err("--digit-order-sep は文の順（--digit-order-text・--digit-order-file）と一緒に使います".into());
            }
            if !grid && ds.str("order-fill") != "repeat" {
                return Err("--digit-order-sep は文を繰り返すとき（--digit-grid か --digit-order-fill repeat）に使います".into());
            }
        }
        if ot || of {
            let by = o.style.map_or(String::new(), |st| format!("（作風 {} が決めています）", st.name));
            for k in ["order", "set", "chars", "message", "message-file", "message-offset"] {
                if ds.is_given(k) {
                    return Err(format!("--digit-{k} は文の順（--digit-order-text・--digit-order-file）と一緒に使えません"));
                }
            }
            if !ds.str("chars").is_empty() {
                return Err(format!("文の順（--digit-order-text・--digit-order-file）は --digit-chars と一緒に使えません{by}"));
            }
            // 文の順の格子（GDR-FIT-028）: 1 字ずつ・繰り返すだけ・選び方は使わない
            if grid {
                if unit != "char" {
                    return Err(format!("文の順の格子（--digit-grid）は --digit-order-unit char のときだけです（今は {unit}）"));
                }
                if ds.is_given("order-fill") && ds.str("order-fill") != "repeat" {
                    return Err(format!("文の順の格子（--digit-grid）の --digit-order-fill は repeat だけです（今は {}。格子は文を繰り返してマスを埋めます）", ds.str("order-fill")));
                }
                for k in ["grid-pick", "grid-norm"] {
                    if ds.is_given(k) {
                        return Err(format!("--digit-{k} は文の順の格子では使えません（マスの順に文の字を置きます）"));
                    }
                }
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
    if o.kinds.only() != Some(Kind::Glyph) || !["image", "mixed"].contains(&unit) {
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
/// 置いた文の字に掛かるオプション（`--digit-order-text-*`。GDR-FIT-026）の検査: 文の順のときだけ・格子では使えない・
/// tail・spread・block は図形で補うときだけ・上限は下限より小さくない
pub(super) fn text_at_check(ds: &opts::Set, text: bool, grid: bool) -> Result<(), String> {
    const KEYS: &[&str] = &["order-text-at", "order-text-force", "order-text-min", "order-text-max", "order-text-tilt", "order-space"];
    let Some(k) = KEYS.iter().chain(BLOCK_KEYS).find(|k| ds.is_given(k)) else { return Ok(()) };
    if !text {
        return Err(format!("--digit-{k} は文の順（--digit-order-text・--digit-order-file）と一緒に使います"));
    }
    if grid {
        if let Some(k) = KEYS.iter().chain(BLOCK_KEYS).find(|k| **k != "order-space" && ds.is_given(k)) {
            return Err(format!("--digit-{k} は数字の格子（--digit-grid）と一緒に使えません（格子はマスの順に置きます）"));
        }
        return Ok(());
    }
    let at = ds.str("order-text-at");
    if at != "head" && ["repeat", "kaomoji"].contains(&ds.str("order-fill")) {
        return Err(format!("--digit-order-text-at {at} は --digit-order-fill が図形のとき（ellipse・triangle・rect・mix）に使います（今は {}）", ds.str("order-fill")));
    }
    // 文のブロック（GDR-FIT-027）
    if let Some(k) = BLOCK_KEYS.iter().find(|k| ds.is_given(k))
        && at != "block"
    {
        return Err(format!("--digit-{k} は --digit-order-text-at block と一緒に使います"));
    }
    if at == "block" {
        for k in ["order-text-tilt", "order-text-force"] {
            if ds.is_given(k) {
                return Err(format!("--digit-{k} は --digit-order-text-at block と一緒に使えません（ブロックの字はまっすぐ・必ず置く）"));
            }
        }
        if ds.is_given("order-text-size") && let Some(k) = ["order-text-min", "order-text-max"].iter().find(|k| ds.is_given(k)) {
            return Err(format!("--digit-order-text-size と --digit-{k} は一緒に使えません（大きさを決めるか、範囲で決めるか）"));
        }
        if ds.str("order-unit") != "char" {
            return Err(format!("--digit-order-text-at block は --digit-order-unit char のときだけです（今は {}）", ds.str("order-unit")));
        }
        if ds.is_given("order-file") && !["text", "lossy"].contains(&ds.str("order-file-as")) {
            return Err(format!("--digit-order-text-at block は --digit-order-file-as text・lossy のときだけです（改行と空白を読むため。今は {}）", ds.str("order-file-as")));
        }
        let b = ds.nums("order-text-box");
        if b.len() != 4 || b[0] >= b[2] || b[1] >= b[3] {
            return Err(format!("--digit-order-text-box は 0〜1 の 4 つ（左,上,右,下。左 < 右・上 < 下）です: {}", ds.str("order-text-box")));
        }
        text_color(ds)?;
    } else if ds.str("order-space") == "keep" && !grid {
        return Err(format!("--digit-order-space keep は文のブロック（--digit-order-text-at block）と格子のときだけです（今は {at}。探して置く字は空白を置きません）"));
    }
    let min = if ds.is_given("order-text-min") { ds.num("order-text-min") } else { ds.num("min") };
    if ds.is_given("order-text-max") && ds.num("order-text-max") < (min * 10.0).ceil() / 10.0 {
        return Err(format!("--digit-order-text-max {} が文の字の下限 {min} より小さいです", ds.num("order-text-max")));
    }
    Ok(())
}

/// 文のブロックだけのオプション（GDR-FIT-027）
const BLOCK_KEYS: &[&str] = &["order-text-box", "order-text-size", "order-text-align", "order-text-valign", "order-text-gap", "order-text-leading", "order-text-break", "order-text-color", "order-text-contrast", "order-text-pivot"];

/// 文のブロックの字の色（`--digit-order-text-color contrast|fit|rrggbb`。GDR-FIT-027）
pub(super) fn text_color(ds: &opts::Set) -> Result<digit::TextColor, String> {
    match ds.str("order-text-color") {
        "contrast" => Ok(digit::TextColor::Contrast { k: ds.num("order-text-contrast"), pivot: ds.num("order-text-pivot") }),
        "fit" => Ok(digit::TextColor::Fit),
        c => opts::color(c).map(digit::TextColor::Rgb).ok_or_else(|| format!("--digit-order-text-color は contrast・fit・rrggbb です: {c}")),
    }
}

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

// ---- 引数を読んだ時の検査（`parse_args` から今の順に呼ぶ。名前だけで、ファイルシステムに触る検査は上の `check_audio` など `run` の頭。GDR-CLI-007・GDR-DEV-012）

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
    // --video は画面の比を選べない
    let vs: Vec<_> = videos(o).into_iter().filter(|v| v.0 != "--video").collect();
    if o.aspect.is_some() && vs.iter().all(|v| v.1.is_none()) {
        return Err(format!("--aspect は動画（{}）と一緒に使います", vs.iter().map(|v| v.0).collect::<Vec<_>>().join("・")));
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
    if (o.effect_type.is_some() || o.effect_region.is_some() || o.effect_color.is_some() || o.effect_wind.is_some() || o.effect_amount.is_some() || o.effect_len.is_some() || o.effect_dim.is_some() || o.effect_at.is_some() || o.effect_alpha || o.effect_slide.is_some() || o.effect_count.is_some() || !o.effect_sway.is_empty() || !o.effect_motion.is_empty() || o.effect_pick.is_some()) && o.effect.is_none() {
        return Err("--effect-type・--effect-region・--effect-color・--effect-wind・--effect-amount・--effect-len・--effect-dim・--effect-at・--effect-alpha・--effect-slide・--effect-count・--effect-sway・--effect-motion・--effect-pick は --effect と一緒に使います".into());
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
        // sway・motion は描く所の外を透明にする（GDR-ANIM-057）
        let warp_alpha = matches!(name, "sway" | "motion");
        if o.effect_alpha && (inf.family == effect::Family::Warp && !warp_alpha || inf.family == effect::Family::Sweep && !name.starts_with("sand") && !name.starts_with("wildfire")) {
            return Err(format!("{name} は写真ごと動かすので --effect-alpha は使えません（使えるのは散る・降る・光る族と sway・motion・砂・野火）"));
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
        // 色の動き（GDR-ANIM-047）と確かめの SVG（GDR-ANIM-048）
        if !o.effect_motion.is_empty() && name != "motion" {
            return Err(format!("{name} は --effect-motion を使いません（色の動きの組。motion）"));
        }
        if !o.effect_motion.is_empty() && o.effect_color.is_some() {
            return Err("--effect-motion と --effect-color は一緒に使えません（--effect-color は既定の値の 1 組の手軽な書き方）".into());
        }
        if name == "motion" && o.effect_motion.is_empty() && o.effect_color.is_none() {
            return Err("motion は --effect-motion 組（色,色[:move=spin|swing|orbit|turn|pulse|bob][:tol=]…）か --effect-color 色 で、動かす色を指定します".into());
        }
        if let Some(p) = &o.effect_pick {
            if !matches!(name, "sway" | "motion") {
                return Err(format!("{name} は --effect-pick を使いません（選ぶ図形を確かめる SVG。sway・motion）"));
            }
            if !p.to_ascii_lowercase().ends_with(".svg") {
                return Err(format!("--effect-pick は .svg のファイルです: {p}"));
            }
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

/// 検査: 部品が飛ぶ順（--parts-order-*）と雪崩の時間の値（--parts-avalanche-*）。雪崩にするかが決まった後（GDR-ANIM-056）
pub(super) fn check_order(o: &Opt) -> Result<(), String> {
    parts::pattern::check(&o.order_set, &o.av_set, o.parts_stream, o.parts.is_some() && o.parts_avalanche && !o.parts_stream && !o.parts_shot)?;
    // ストリーム UI の数字の図形で、列の順に意味があるときは並べ替えない（円周率や文が読めなくなる）
    if o.parts_stream
        && let Some(k) = o.order_set.given()
        && o.kinds.only() == Some(Kind::Glyph)
        && (!matches!(o.digit_set.str("order"), "free" | "random") || !o.digit_set.str("order-text").is_empty() || !o.digit_set.str("order-file").is_empty())
    {
        return Err(format!("{k} は、数字の図形の列の順に意味があるとき（--digit-order が free・random でない・--digit-order-text・--digit-order-file）は使えません（並べ替えると列が読めなくなる）"));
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
    check_movie(o)?;
    Ok(())
}

/// 検査と値を決める所: 動画の入力・`--video`（**図形の数の既定を入れる**）・動画の層
pub(super) fn check_video(o: &mut Opt) -> Result<(), String> {
    // 動画の層（GDR-ANIM-036）: 入力の動画は野火だけ・--effect-video-* は動画の層が要る
    let wild = o.effect.is_some() && o.effect_type.as_deref().is_some_and(|t| t.starts_with("wildfire"));
    if effect::video::is_video(&o.input) && !wild && o.video_out.is_none() && o.toss.is_none() {
        return Err(format!("動画の入力は --video・--toss か野火のエフェクトで使います（--video 出力.mp4 ／ --toss 出力.mp4 --toss-to 絵 ／ --effect 出力.mp4 --effect-type wildfire・wildfire-away）: {}", o.input));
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
    // 投げる動画の動画の絵は --toss-video-*（GDR-ANIM-060）
    let videos = (effect::video::is_video(&o.input) && o.toss.is_none()) as usize + o.effect_under.iter().filter(|u| effect::video::is_video(u)).count();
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

/// 制作の過程の動画（GDR-IO-003・GDR-IO-028）: 拡張子・`--movie-*`・一緒に使えないもの
pub(super) fn check_movie(o: &Opt) -> Result<(), String> {
    let ms = &o.movie_set;
    let Some(m) = &o.movie else {
        return match ms.given() {
            Some(g) => Err(format!("{g} は --movie と一緒に使います")),
            None => Ok(()),
        };
    };
    let alpha = movie_alpha(m);
    if !alpha && !m.to_ascii_lowercase().ends_with(".mp4") {
        return Err(format!("--movie は .mp4 か、透明付きの .mov のファイルです: {m}"));
    }
    if let Some(k) = crate::replay::LAYERED_KEYS.iter().find(|k| ms.is_given(k))
        && o.layers.is_none()
    {
        return Err(format!("--movie-{k} は層の動画（--layers と --movie）と一緒に使います"));
    }
    let paper = ms.str("paper");
    if paper != "auto" && opts::color(paper).is_none() {
        return Err(format!("--movie-paper は auto か rrggbb（16 進 6 桁）です: {paper}"));
    }
    if alpha {
        if ms.is_given("paper") {
            return Err("--movie-paper は .mp4 のときだけ使います（.mov では描く所の外は透明です）".into());
        }
        if ground::parse(&o.ground).is_pic() {
            return Err("透明付きの --movie（.mov）は、画像・動画の下地（--ground）と一緒に使えません（下地は透明になりません。色の下地は使えます）".into());
        }
    }
    Ok(())
}

/// `--movie` が透明付き（`.mov`）か
pub(super) fn movie_alpha(m: &str) -> bool {
    m.to_ascii_lowercase().ends_with(".mov")
}

/// 書いてあるのに、親のオプションが無くて効かない指定（知らせの 1 行。誤りにはしない。GDR-CLI-010）。
/// 既定と違う値の `--quiz-from`・`--preview-mode`・`--parts-pause` は、ここへ来る前に誤りになる
pub(super) fn unused(o: &Opt, ls: &[Layer]) -> Option<String> {
    let mut v = Vec::new();
    for (names, parent, on) in [
        (&["--fill", "--grow"][..], "--holes", o.holes.is_some()),
        (&["--quiz-from"], "--quiz", o.quiz.is_some()),
        (&["--preview-mode"], "--preview", o.preview.is_some()),
        (&["--parts-pause"], "--parts", o.parts.is_some()),
    ] {
        let w: Vec<&str> = names.iter().filter(|n| !on && o.written.contains(n)).copied().collect();
        if !w.is_empty() {
            v.push(format!("{}（{parent} と一緒に使います）", w.join("・")));
        }
    }
    for l in ls {
        let w = l.unused();
        if !w.is_empty() {
            v.push(format!("層 {} の {}（holes と一緒に使います）", l.name, w.join("・")));
        }
    }
    (!v.is_empty()).then(|| format!("使わない指定: {}", v.join("・")))
}
