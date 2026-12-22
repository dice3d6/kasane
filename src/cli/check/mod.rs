//! 引数の検査。`parse_args` から順に呼ぶ区間ごとの検査（GDR-DEV-012）のうち、基本・画面の比・動画・書き出しの名前と、下地の検査・使わない指定の知らせはここ。
//! 読み書きのファイルの一覧は `files`、字の図形・部品箱・音・エフェクトの検査は `*_opts`（GDR-DEV-019）

use super::*;

mod files;
mod digit_opts;
mod parts_opts;
mod sound_opts;
mod effect_opts;
pub(super) use files::*;
pub(super) use digit_opts::*;
pub(super) use parts_opts::*;
pub(super) use sound_opts::*;
pub(super) use effect_opts::*;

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

// ---- 引数を読んだ時の検査（`parse_args` から今の順に呼ぶ。名前だけで、ファイルシステムに触る検査は `check_audio`（`sound_opts`）など `run` の頭。GDR-CLI-007・GDR-DEV-012）

/// 検査: 不透明度・数の上限（GDR-CLI-009）・層とプレビュー・`--no-paper`・カメラ・まばたき・モーフィング（`parse_args` から。引数を読んだ時の名前だけの検査）
pub(super) fn check_basics(o: &Opt) -> Result<(), String> {
    if !(o.alpha > 0.0 && o.alpha <= ALPHA_MAX) {
        return Err(format!("--alpha は 0 より大きく {ALPHA_MAX} 以下です"));
    }
    SHAPES.check(o.shapes)?;
    o.searches.map(|k| SEARCHES.check(k)).transpose()?;
    o.size.map(|s| SIZE.check(s)).transpose()?;
    o.batch.map(|b| BATCH.check(b)).transpose()?;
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
        if e == 0 || steps > STEPS_MAX {
            return Err(format!("-e は途中の SVG が {STEPS_MAX} 枚までになる数です（今は {steps} 枚）"));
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
