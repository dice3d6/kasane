//! 字の図形のオプションの検査（GDR-FIT-016）。`check` から分けた（GDR-DEV-019）

use super::*;

/// 字の図形（GDR-FIT-016・018〜022・GDR-IO-025〜027）の引数の検査（`parse_args` から。誤りの文と返す順は変えない。GDR-DEV-006）
pub(in crate::cli) fn check_digit(o: &mut Opt) -> Result<(), String> {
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

/// 置いた文の字に掛かるオプション（`--digit-order-text-*`。GDR-FIT-026）の検査: 文の順のときだけ・格子では使えない・
/// tail・spread・block は図形で補うときだけ・上限は下限より小さくない
pub(in crate::cli) fn text_at_check(ds: &opts::Set, text: bool, grid: bool) -> Result<(), String> {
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
pub(in crate::cli) fn text_color(ds: &opts::Set) -> Result<digit::TextColor, String> {
    match ds.str("order-text-color") {
        "contrast" => Ok(digit::TextColor::Contrast { k: ds.num("order-text-contrast"), pivot: ds.num("order-text-pivot") }),
        "fit" => Ok(digit::TextColor::Fit),
        c => opts::color(c).map(digit::TextColor::Rgb).ok_or_else(|| format!("--digit-order-text-color は contrast・fit・rrggbb です: {c}")),
    }
}

/// 数字の格子（GDR-FIT-018）の検査: 列の数・付けたオプションの組み合わせ
pub(in crate::cli) fn digit_grid_check(o: &Opt) -> Result<(), String> {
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
