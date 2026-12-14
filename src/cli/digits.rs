//! 字の図形の組み立て（GDR-DEV-006 の「組み立て」: 並び・src の区切り・画像の部品・顔文字の並べ方）。`src/cli.rs` から移した（GDR-DEV-007）

use super::*;

/// 知らせに出す --digit-order の値。長い数字の列は頭の 20 桁と桁の数だけにする（e の 2500 桁などで知らせが埋まらないように）
pub(super) fn order_label(ord: &str) -> String {
    const HEAD: usize = 20;
    let n = ord.chars().count();
    if n <= HEAD + 4 {
        return ord.to_string();
    }
    let head: String = ord.chars().take(HEAD).collect();
    format!("{head}…（{n} 桁）")
}

/// 行の頭の記号（`--digit-order-prefix-*`。GDR-FIT-023）: どれも空白・制御文字でない 1 字で、互いに違う字
pub(super) fn prefixes(ds: &opts::Set) -> Result<textsrc::Prefix, String> {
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
pub(super) fn order_units(o: &Opt, n: usize, curve: usize) -> Result<glyph::TextOrder, String> {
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
pub(super) fn image_path(o: &Opt, path: &str) -> Result<String, String> {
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
pub(super) fn image_shape(ds: &opts::Set, path: &str) -> Result<(Vec<Vec<(f64, f64)>>, f64), String> {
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

/// 数字の列のファイル（`--digit-order-file-as digits`。GDR-ANIM-040）: 読んだ列を --digit-order の数字の列に移し、
/// 文の順のオプション（--digit-order-file・-as・-max）は付けなかったことにする（以後は数字の列と同じ道）
pub(super) fn digits_file(o: &mut Opt) -> Result<(), String> {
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
pub(super) fn digit_setup(o: &Opt, lv: &Level, work: &Work) -> Result<Option<std::sync::Arc<digit::Digits>>, String> {
    Ok(if o.kinds.only() == Some(Kind::Glyph) {
        let ds = &o.digit_set;
        // 文字の格子（GDR-FIT-019）は --digit-chars の字・字の枠の位置のまま
        let chars = (!ds.str("chars").is_empty()).then(|| glyph::parse_chars(ds.str("chars"))).transpose()?;
        let curve = ds.num("curve").round() as usize;
        // 文の順（GDR-FIT-020）: 字の組と並びは文から
        let text_order = ds.is_given("order-text") || ds.is_given("order-file");
        let mut oseq = None;
        let mut kao: Option<usize> = None;
        let mut wholes = Vec::new();
        let mut src_text = String::new();
        let g = match (text_order, &chars) {
            (true, _) => {
                // 文の順の格子（GDR-FIT-028）: 文はマスの数の上の限りまで読む（字が --digit-min より小さい格子は誤りなので、これより多くならない）
                let grid_on = ds.num("grid") > 0.0;
                let n0 = if grid_on {
                    let min = (ds.num("min") * 10.0).ceil() / 10.0;
                    ds.num("grid") as usize * ((work.h as f64 / (2.0 * min * (1.0 + ds.num("grid-gap")))).floor() as usize).max(1)
                } else {
                    (o.shapes * lv.num / lv.den).max(1)
                };
                let block = ds.str("order-text-at") == "block";
                let blanks = block || grid_on && ds.str("order-space") != "skip";
                // 繰り返すときは区切りの字も字形の表に（GDR-FIT-028）
                let repeat = grid_on || ds.str("order-fill") == "repeat";
                let (mut to, text) = order_glyphs(o, n0, curve, blanks, if repeat { ds.str("order-sep") } else { "" })?;
                src_text = text;
                // 顔文字で補う（GDR-FIT-022）: 字形の表に顔文字の字と丸ごとの顔文字を足し、並びを図形の数まで延ばす
                if ds.str("order-fill") == "kaomoji" && to.seq.len() < n0 {
                    let msg_len = to.seq.len();
                    to = kaomoji_order(o, to, n0, curve)?;
                    kao = Some(msg_len);
                }
                oseq = Some(if grid_on { grid_seq(ds, &to, &src_text)? } else { to.seq });
                wholes = to.wholes;
                to.glyphs
            }
            (false, Some(c)) => glyph::Glyphs::load_chars(ds.str("font"), curve, c, ds.num("grid") > 0.0)?,
            (false, None) => glyph::Glyphs::load(ds.str("font"), curve)?,
        };
        // 格子でない文字の図形は空白を置かない
        let set: Vec<u8> = match &chars {
            // 空白の字（文のブロック・格子の空きのマス）は置く字に数えない（格子のマスの幅を決めない。GDR-FIT-028）
            _ if text_order => (0..g.g.len() as u8).filter(|&i| !glyph::is_space(g.chars[i as usize])).collect(),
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
                // 格子は繰り返すだけ（GDR-FIT-028）
                _ if ds.num("grid") > 0.0 => order::Tail::Repeat,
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
                (order::Tail::Shapes(k), None) => match order::At::parse(ds.str("order-text-at")) {
                    order::At::Head => say!("文の順の文 {len} {u}を置いた後、残りの {} 枚は {} で補います", n - len, k.label()),
                    order::At::Tail => say!("{} で補う {} 枚の後に、文の順の文 {len} {u}を置きます", k.label(), n - len),
                    order::At::Spread => say!("文の順の文 {len} {u}を、{} で補う {} 枚の間に散らして置きます", k.label(), n - len),
                    order::At::Block => say!("{} で補う {} 枚の後に、文の順の文 {len} {u}を枠の中に並べます", k.label(), n - len),
                },
                // 顔文字で補い文が短ければ、並びは顔文字の分まで延びている（kao がある）
                (order::Tail::Kaomoji { .. }, None) => unreachable!("顔文字で補う並びは延ばしてある"),
            }
            // tail・spread の字の大きさはほぼ下限で決まり、既定（--digit-min）では小さく絵に溶ける（GDR-FIT-026 の完了の C-1）
            if matches!(tail, order::Tail::Shapes(_)) && len < n && matches!(ds.str("order-text-at"), "tail" | "spread") && !ds.is_given("order-text-min") {
                say!("文の字の大きさは --digit-order-text-min（今は {}）でほぼ決まります。大きく見せるなら上げてください（例 14）", ds.num("min"));
            }
            dg.order.rule = order::Rule::Text { len, tail };
            dg.order.seq = seq;
            // 文の字を置く時（GDR-FIT-026）: 補う図形がなければ head と同じ
            let at = order::At::parse(ds.str("order-text-at"));
            if at == order::At::Block {
                block_setup(o, &mut dg, &src_text, work, n)?;
            } else if at != order::At::Head && dg.order.fill().is_none() {
                say!("文の順の文が図形の数以上なので、--digit-order-text-at {} は効きません（頭から置きます）", at.label());
            } else {
                dg.order.at = at;
            }
            dg.force = match ds.str("order-text-force") {
                "on" => true,
                "off" => false,
                _ => matches!(dg.order.at, order::At::Tail | order::At::Spread),
            };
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
pub(super) fn fill_kinds(s: &str) -> Result<Kinds, String> {
    let k = Kinds::parse(s).map_err(|e| format!("--digit-order-fill: {e}"))?;
    if k.as_slice().contains(&Kind::Glyph) {
        return Err("--digit-order-fill は ellipse・triangle・rect・mix（カンマで並べる）か repeat です（digit は使えません）".into());
    }
    Ok(k)
}

/// 顔文字で補う並び（GDR-FIT-022）: 文の字の後に、一覧から乱数で選んだ顔文字を図形の数 n まで並べる。
/// 頭の --digit-order-fill-kaomoji-whole 枚は丸ごとの字形 1 枚ずつ、その後は顔文字の字を 1 字ずつ
pub(super) fn kaomoji_order(o: &Opt, to: glyph::TextOrder, n: usize, curve: usize) -> Result<glyph::TextOrder, String> {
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

/// 返すのは字形と並びと、読んだ文（空白・改行を保つ。文のブロック・文の順の格子の並べ方に使う。区切ったときは空）。
/// 空白の字を表に足す（blanks。GDR-FIT-027・028）ときは、空白・改行のある文を読む
/// 繰り返すときの区切り sep（GDR-FIT-028）は、置く字を字形の表に入れるため読んだ文の後ろにつないで読む（読んだ文には入れない）
pub(super) fn order_glyphs(o: &Opt, n: usize, curve: usize, blanks: bool, sep: &str) -> Result<(glyph::TextOrder, String), String> {
    let ds = &o.digit_set;
    let font = ds.str("font");
    if ds.str("order-unit") != "char" {
        return Ok((order_units(o, n, curve)?, String::new()));
    }
    let sep_chars: String = sep.chars().filter(|&c| glyph::is_text_char(c)).collect();
    let load = |t: &str| {
        let t = if sep_chars.is_empty() { t.to_string() } else { format!("{t}\n{sep_chars}") };
        if blanks { glyph::Glyphs::load_text_blanks(font, curve, &t) } else { glyph::Glyphs::load_text(font, curve, &t) }
    };
    let src: String;
    let mut to = if ds.is_given("order-text") {
        src = ds.str("order-text").to_string();
        load(&src)?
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
            let to = load(&t)?;
            src = t;
            to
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
                let to = load(&ft.text)?;
                if to.seq.len() >= n || stop || to.cut {
                    src = ft.text;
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
    Ok((to, src))
}

/// 文のブロック（GDR-FIT-027）: 読んだ文を字・空白・改行に分け、枠の中に並べて、文の字の位置と大きさを決める。
/// 枠に入らない字は並びから外し、並びの文の字の数を置く字の数にする。置く字が図形の数以上なら誤り
pub(super) fn block_setup(o: &Opt, dg: &mut digit::Digits, text: &str, work: &Work, n: usize) -> Result<(), String> {
    let ds = &o.digit_set;
    let keep_space = ds.str("order-space") != "skip";
    let keep_break = ds.str("order-text-break") == "keep";
    let blank = |c: char| dg.glyphs.chars.iter().position(|&x| x == c).map(|i| dg.glyphs.g[i].hw);
    let half = blank(' ').unwrap_or(0.25);
    let mut items = Vec::new();
    let mut k = 0;
    for t in textsrc::tokens(text) {
        if k >= dg.order.seq.len() {
            break;
        }
        match t {
            textsrc::Tok::Char(c) => {
                let d = dg.order.seq[k];
                if dg.glyphs.chars[d as usize] == c {
                    items.push(textblock::Item::Glyph(dg.glyphs.g[d as usize].hw));
                    k += 1;
                }
            }
            textsrc::Tok::Space(c) if keep_space => items.push(textblock::Item::Space(blank(c).unwrap_or(half))),
            textsrc::Tok::Break(m) if keep_break => items.push(textblock::Item::Break(m)),
            textsrc::Tok::Break(_) if keep_space => items.push(textblock::Item::Space(half)),
            _ => {}
        }
    }
    let b = ds.nums("order-text-box");
    let (w, h) = (work.w as f64, work.h as f64);
    let align = match ds.str("order-text-align") {
        "left" => textblock::Align::Left,
        "right" => textblock::Align::Right,
        _ => textblock::Align::Center,
    };
    let valign = match ds.str("order-text-valign") {
        "top" => textblock::VAlign::Top,
        "bottom" => textblock::VAlign::Bottom,
        _ => textblock::VAlign::Middle,
    };
    let cfg = textblock::Cfg {
        frame: [b[0] * w, b[1] * h, b[2] * w, b[3] * h],
        gap: ds.num("order-text-gap"),
        leading: ds.num("order-text-leading"),
        align,
        valign,
        size: ds.is_given("order-text-size").then(|| ds.num("order-text-size")),
        min: text_min(ds),
        max: if ds.is_given("order-text-max") { (ds.num("order-text-max") * 10.0).floor() / 10.0 } else { f64::INFINITY },
    };
    let laid = textblock::layout(&items, &cfg);
    if laid.place.is_empty() {
        return Err(format!("文のブロックの枠に字が 1 つも入りません（字の大きさ {}。--digit-order-text-box を広げるか、-min・-size を小さくしてください）", laid.s));
    }
    if laid.place.len() >= n {
        return Err(format!("文のブロックの字 {} 字が図形の数 {n} 以上です（絵を描く図形がありません。-n を増やしてください）", laid.place.len()));
    }
    if laid.dropped > 0 {
        say!("文のブロックの枠に入らない字 {} 字は置きません（字の大きさ {}）", laid.dropped, laid.s);
    }
    let len = laid.place.len();
    dg.order.seq.truncate(len);
    if let order::Rule::Text { tail, .. } = &dg.order.rule {
        dg.order.rule = order::Rule::Text { len, tail: tail.clone() };
    }
    dg.order.at = order::At::Block;
    dg.block = Some(digit::Block { place: laid.place.iter().map(|&(x, y)| (x, y, laid.s)).collect(), color: text_color(ds)? });
    say!("文のブロック: {len} 字・字の大きさ {}・{} 行", laid.s, laid.place.iter().map(|p| p.1.to_bits()).collect::<std::collections::BTreeSet<_>>().len());
    Ok(())
}

/// 文の順の格子の並び（GDR-FIT-028）: 読んだ文の字をマスの順に、空白・改行の続きは空きのマス 1 つ（`--digit-order-space keep`）、
/// 繰り返しの間に区切り `--digit-order-sep`（空白は空きのマス・ほかは置く字）。字の種類で切った文（255 種）は、置ける字の数で止める
pub(super) fn grid_seq(ds: &opts::Set, to: &glyph::TextOrder, text: &str) -> Result<Vec<u8>, String> {
    let keep = ds.str("order-space") != "skip";
    let g = &to.glyphs;
    let idx = |c: char| g.chars.iter().position(|&x| x == c && !glyph::is_space(x)).map(|i| i as u8);
    let blank = |c: char| g.chars.iter().position(|&x| x == c).or_else(|| g.chars.iter().position(|&x| glyph::is_space(x))).map(|i| i as u8);
    let mut seq: Vec<u8> = Vec::new();
    let mut n_glyph = 0;
    for t in textsrc::tokens(text) {
        if n_glyph >= to.seq.len() {
            break;
        }
        match t {
            textsrc::Tok::Char(c) => {
                if let Some(d) = idx(c) {
                    seq.push(d);
                    n_glyph += 1;
                }
            }
            textsrc::Tok::Space(c) if keep => seq.extend(blank(c)),
            textsrc::Tok::Break(_) if keep => seq.extend(blank(' ')),
            _ => {}
        }
    }
    // 区切り: 空白の続きは空きのマス 1 つ
    let mut prev_blank = false;
    for c in ds.str("order-sep").chars() {
        if c.is_whitespace() {
            if keep && !prev_blank {
                seq.extend(blank(c));
                prev_blank = true;
            }
        } else if let Some(d) = idx(c) {
            seq.push(d);
            prev_blank = false;
        }
    }
    if !seq.iter().any(|&d| !glyph::is_space(g.chars[d as usize])) {
        return Err("文の順の格子に置く字がありません".into());
    }
    Ok(seq)
}

#[cfg(test)]
mod grid_seq_tests {
    use super::*;

    /// 文の順の格子の並び（GDR-FIT-028）: 空白・改行の続きは空きのマス 1 つ・区切りの空白は 1 つ・区切りの字は置く字・skip は詰める
    #[test]
    fn grid_seq_blanks_and_sep() {
        let g = glyph::Glyph { contours: Vec::new(), hw: 0.5 };
        let chars = vec!['あ', 'い', '♪', ' ', '\u{3000}'];
        let glyphs = glyph::Glyphs { g: vec![g; 5], font: "F".into(), curve: 1, chars, cell: true, wide: true };
        let to = glyph::TextOrder { glyphs, seq: vec![0, 1, 2], skipped: Vec::new(), cut: false, whole: Vec::new(), wholes: Vec::new() };
        let mut ds = digit::defaults();
        assert_eq!(grid_seq(&ds, &to, "あ  い\n\nあ").unwrap(), vec![0, 3, 1, 3, 0, 4]);
        ds.force("order-sep", "　♪　　").unwrap();
        assert_eq!(grid_seq(&ds, &to, "あい").unwrap(), vec![0, 1, 4, 2, 4]);
        ds.force("order-space", "skip").unwrap();
        assert_eq!(grid_seq(&ds, &to, "あ い").unwrap(), vec![0, 1, 2]);
    }
}
