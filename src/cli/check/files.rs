//! 読む・書き出すファイルの一覧（GDR-CLI-007）。`check` から分けた（GDR-DEV-019）

use super::*;

/// 読むファイルの一覧（GDR-CLI-007）。組み込みの名前（台本の pi-feynman・音の synth など）は入れない。layers は読んだ層の設定
pub(in crate::cli) fn inputs(o: &Opt, layers: &[Layer]) -> Vec<iocheck::File> {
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
pub(super) fn videos(o: &Opt) -> [(&'static str, &Option<String>); 12] {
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
pub(in crate::cli) fn outputs(o: &Opt, layers: &[Layer]) -> Vec<iocheck::File> {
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

/// src の画像の部品（読むファイルの確かめに足す。GDR-CLI-007）: 行の番号付きの名前とパス。src を読めなければ空（誤りは読む所で出す）
pub(in crate::cli) fn src_images(o: &Opt) -> Vec<iocheck::File> {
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
