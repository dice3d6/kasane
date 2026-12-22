//! 描く流れ（評価の大きさに縮める・`run`・層ごとに描く `draw`）。`src/cli.rs` から移した（GDR-DEV-007）

use super::*;

/// クイズの演出で、自分の文言の 7 つ目（完成形の席）が空でなく、出さないことになるか（GDR-ANIM-016）
pub(super) fn hides_last_text(o: &Opt) -> bool {
    o.parts_quiz && o.parts_texts.as_deref().is_some_and(|t| t != "quiz" && t.rsplit(',').next().is_some_and(|x| !x.trim().is_empty()))
}

/// 絵を評価の大きさに縮める（面積平均。計算は `raster::shrink`。GDR-DEV-015）
/// 動画のコマを描く働き手の数の指定（--frame-threads・--frame-memory。GDR-PERF-003）
pub(super) fn frame_cfg(o: &Opt) -> movie::FrameCfg {
    movie::FrameCfg { threads: o.frame_threads.unwrap_or(o.threads), memory: o.frame_memory }
}

pub(super) fn shrink(src: &bmp::Image, size: f64) -> Work {
    let (w, h, k, px, opaque) = raster::shrink(src, size);
    Work { ow: src.w, oh: src.h, w, h, k, px, opaque, orig: None, hi: None }
}

/// 完成形に重ねる文字の段（既定の文言の後に、書いた順。GDR-ANIM-030）
pub(super) fn finale_rows(o: &Opt) -> Vec<String> {
    let mut v: Vec<String> = if o.finale_cta { finale::CTA.iter().map(|s| s.to_string()).collect() } else { Vec::new() };
    v.extend(o.finale_texts.iter().cloned());
    v
}

pub(super) fn run(o: &Opt) -> Result<(), String> {
    // 層の設定（描く前に読む。層の名前と、層の中の範囲・穴のファイルを確かめに使う）
    let ls: Vec<Layer> = match &o.layers {
        None => vec![Layer {
            name: String::new(),
            n: o.shapes,
            region: o.region.clone(),
            holes: o.holes.clone(),
            input: None,
            fill: o.fill,
            grow: o.grow,
            depth: 0.0,
            kinds: o.kinds,
            colors: o.colors,
            palette: o.palette.clone(),
            mv: Default::default(),
            angle: 6.0,
            film: Default::default(),
            line: String::new(),
        }],
        Some(f) => {
            let text = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
            let base = std::path::Path::new(f).parent().unwrap_or(std::path::Path::new("."));
            let ls = layers::parse(&text, base, o.shapes, o.grow).map_err(|e| format!("{f}: {e}"))?;
            if ls.iter().any(|l| l.kinds.as_slice().contains(&Kind::Glyph)) {
                return Err(format!("{f}: 数字の図形（shape = digit）は層の設定では使えません"));
            }
            ls
        }
    };
    // 読むファイル・書き出すファイルを描く前に確かめる（GDR-CLI-007）
    let named: Vec<Layer> = ls.iter().filter(|l| o.layers.is_some() && !l.name.is_empty()).cloned().collect();
    let mut ins = inputs(o, &named);
    ins.extend(src_images(o));
    iocheck::files(&ins, &outputs(o, &named))?;
    // 図形の数: 層の設定の n にも上限・精度の段階で 0 枚になって 1 枚に繰り上げるときは知らせる（GDR-CLI-009）
    {
        let lv = &LEVELS[o.quality];
        for ly in &ls {
            let at = if ly.name.is_empty() { String::new() } else { format!("層 {} の ", ly.name) };
            if ly.n > LIMIT_SHAPES {
                return Err(format!("{at}図形の数 {} が上限 {LIMIT_SHAPES} を超えます", ly.n));
            }
            if ly.n * lv.num / lv.den == 0 && o.digit_set.num("grid") == 0.0 {
                say!("{at}図形の数 {} は精度の段階 {} で 0 枚になるので、1 枚で描きます", ly.n, lv.name);
            }
        }
    }
    check_audio(o)?;
    // 曲が描く絵の曲は、読めない・使う所が曲の外という誤りを描く前に出すため、先に読む（GDR-ANIM-053）
    let song = song_read(o)?;
    // 動画の入力は、--effect-video-start の最初の値の秒のコマで描く（GDR-ANIM-036）
    // --video は --video-start の秒のコマ（大きさを決める。GDR-ANIM-037）
    // --toss は --toss-video-start の最初の値（GDR-ANIM-060）。動画の誤りは先に全部出す
    if o.toss.is_some() {
        toss_movies(o)?;
    }
    let start0 = if o.video_out.is_some() { o.grain_set.num("start") } else if o.toss.is_some() { o.toss_set.nums("video-start")[0] } else { o.video_set.nums("start")[0] };
    let mut src = if effect::video::is_video(&o.input) { video_poster(&o.input, start0)? } else { bmp::load(&o.input)? };
    if src.opaque.is_some() {
        if o.morph.is_some() || o.orbit.is_some() || o.toss.is_some() {
            let k = if o.morph.is_some() { "--morph" } else if o.orbit.is_some() { "--orbit" } else { "--toss" };
            say!("入力に透明な所がありますが、{k} では透明を見ずに描きます");
            src.opaque = None;
        } else if src.opaque.as_ref().is_some_and(|op| !op.contains(&true)) {
            return Err("入力の絵に不透明な画素がありません（全部が透明です）".into());
        } else {
            say!("入力に透明な所があるので、不透明な所だけを描き、SVG の透明な所は透明のままにします");
        }
    }
    // 部品が飛ぶ順の範囲の形（全部が絵の外など）は、絵の大きさが分かった所で描く前に確かめる（GDR-ANIM-056）
    if o.order_set.given().is_some() {
        parts::OrderCfg::from(&o.order_set, src.w, src.h, src.w, src.h)?;
    }
    let lv = &LEVELS[o.quality];
    // 竜巻の足元は絵の中（描く前に確かめる。GDR-ANIM-020）
    // 野火の下の絵があるか（描く前に確かめる。GDR-ANIM-032）
    for u in &o.effect_under {
        if !std::path::Path::new(u).is_file() {
            return Err(format!("--effect-under の絵がありません: {u}"));
        }
    }
    // 動画の層: 読めるか・start が長さより前か（描く前に確かめる。GDR-ANIM-036）
    let starts = o.video_set.nums("start");
    let mut has_audio = Vec::new();
    for (k, path) in std::iter::once(&o.input).chain(&o.effect_under).enumerate() {
        if !effect::video::is_video(path) || o.toss.is_some() {
            has_audio.push(false);
            continue;
        }
        let info = platform::video_info(path)?;
        let st = starts[k.min(starts.len() - 1)];
        if st + 1.0 / 30.0 > info.dur {
            return Err(format!("--effect-video-start の層 {k} の {st} 秒が、動画の長さ {:.2} 秒より前ではありません: {path}", info.dur));
        }
        has_audio.push(info.audio);
    }
    match o.video_set.str("audio") {
        "none" => {}
        "follow" if !has_audio.contains(&true) => return Err("--effect-video-audio follow: 音のある動画の層がありません".into()),
        "follow" => {}
        a => {
            let k: usize = a.parse().unwrap_or(0);
            if !has_audio.get(k).copied().unwrap_or(false) {
                return Err(format!("--effect-video-audio {k}: 層 {k} は音のある動画ではありません"));
            }
        }
    }
    for &(x, y) in &o.effect_ats {
        if !(0.0..=src.w as f64).contains(&x) || !(0.0..=src.h as f64).contains(&y) {
            return Err(format!("--effect-at は絵の中（0〜{}, 0〜{}）です: {x},{y}", src.w, src.h));
        }
    }
    if o.movie.is_some() || o.quiz.is_some() || o.camera.is_some() || o.anim.is_some() || o.morph.is_some() || o.effect.is_some() || show(o).is_some() {
        movie::check_tool()?;
    }
    let long = (src.w.max(src.h) as f64).min(if o.video_out.is_some() { grain::DEFAULT_SIZE } else { 800.0 });
    let size = o.size.unwrap_or(lv.size.unwrap_or(long));
    let batch = o.batch.unwrap_or(lv.batch);
    let searches = o.searches.unwrap_or(lv.k);
    let mut work = shrink(&src, size);
    if let Some(st) = o.style
        && !st.prep.is_empty()
    {
        // 下ごしらえ（GDR-FIT-013）: 透明な所は先にまわりの不透明な色で埋め、加工の前の絵を残す
        if let Some(op) = &work.opaque {
            let hole: Vec<bool> = op.iter().map(|v| !v).collect();
            mask::fill_holes(&mut work.px, &hole, &vec![true; work.w * work.h], work.w, work.h, Fill::Smooth, [255.0; 3]);
        }
        work.orig = Some(work.px.clone());
        prep::apply(&mut work.px, work.w, work.h, st.prep);
    }
    // 組み上がる 2 枚目（GDR-ANIM-045）: 1 枚目を描く前に読み、評価の大きさに切り抜く（読めなければ描く前に誤り）
    let hole_to = o.hole_set.str("to").trim().to_string();
    let hole_b: Option<Vec<f64>> = if o.effect.is_some() && !hole_to.is_empty() { Some(raster::fit_to(&bmp::load(&hole_to)?, work.w, work.h)) } else { None };
    // 部品箱の全画面の完成形は、入力が評価の大きさより大きければ元の解像度から作る（不透明な絵だけ。GDR-ANIM-013）
    // エフェクトの背景も同じ（GDR-ANIM-017）
    if (o.parts.is_some() && o.parts_quiz || o.effect.is_some()) && src.opaque.is_none() && src.w > work.w {
        // src はこの後使わないので、写さずに移す（レビュー B-1）
        work.hi = Some((src.w, src.h, std::mem::take(&mut src.px).into_flattened()));
    }
    // 数字の図形（GDR-FIT-016）: 字形をフォントから取り、並びの縛りがあれば 1 ラウンドに 1 枚
    let digit = digit_setup(o, lv, &work)?;
    // 並びの縛りがあれば 1 ラウンドに 1 枚。図形で補うときは、文の字の間だけ 1 枚ずつ（GDR-FIT-021）
    let batch = match digit.as_deref() {
        Some(d) if !d.order.is_free() && d.order.fill().is_some() => {
            if batch > 1 {
                say!("文の順の字の間は 1 ラウンドに 1 枚ずつ、補う図形は {batch} 枚ずつ探します");
            }
            batch
        }
        Some(d) if !d.order.is_free() => {
            // 格子は探さないので知らせない
            if batch > 1 && o.digit_set.num("grid") == 0.0 {
                let ord = if d.order.is_text() { "text（文の順）".to_string() } else { order_label(o.digit_set.str("order")) };
                say!("--digit-order {ord} なので、1 ラウンドに 1 枚だけ探します（--batch 1）");
            }
            1
        }
        _ => batch,
    };
    let cm = Common { o, size, batch, searches, digit };
    let scale = |n: usize| (n * lv.num / lv.den).max(1);
    if let Some(mp4) = &o.video_out {
        return run_grain(&cm, &work, mp4, scale(o.shapes));
    }
    if let Some(mp4) = &o.toss {
        return run_toss(&cm, &work, mp4, &Layer { n: scale(ls[0].n), ..ls[0].clone() });
    }

    // 層だけの目標の絵（GDR-LAYER-006）: 描く前に全部読み、大きさの違いで長い探索を無駄にしない
    let own: Vec<Option<Work>> = ls.iter().map(|l| l.input.as_deref().map(|f| layer_input(f, &l.name, &work, size)).transpose()).collect::<Result<_, _>>()?;
    if o.show_shapes && let Some((k, _, n)) = show(o) {
        say!("図形の数は {k} の既定の {n} です（-n で変えられます）");
    }
    let started = std::time::Instant::now();
    // 描いてから動画にする出口は、置いた図形と描き終えた絵を使う（GDR-ANIM-054）
    // 彫刻は 2 枚目を先に描き、その透けた絵を下地にして 1 枚目を探す（GDR-ANIM-052）
    let back = if o.orbit.is_some() { Some(orbit_back(&cm, &work, &Layer { n: scale(ls[0].n), ..ls[0].clone() }, started)?) } else { None };
    let extra = Extra { keep: show(o).is_some(), under: back.as_ref().map(|b| (&b.under[..], b.meta.clone())), ..Extra::default() };
    let mut drawn = Vec::new();
    for (ly, own) in ls.iter().zip(&own) {
        let ly = Layer { n: scale(ly.n), ..ly.clone() };
        let d = draw_with(&cm, own.as_ref().unwrap_or(&work), &ly, started, &extra)?;
        let label = if d.name.is_empty() { String::new() } else { format!("層 {}: ", d.name) };
        let mix = if cm.digit.as_ref().is_some_and(|d| d.order.fill().is_some()) {
            format!("。字 {}・楕円 {}・三角形 {}・長方形 {}", d.by_kind[3], d.by_kind[0], d.by_kind[1], d.by_kind[2])
        } else if ly.kinds.only().is_some() {
            String::new()
        } else {
            format!("。楕円 {}・三角形 {}・長方形 {}", d.by_kind[0], d.by_kind[1], d.by_kind[2])
        };
        say!(
            "{label}図形 {}（重なりで捨てた {}{mix}）。評価の中の RMSE {:.3} / PSNR {:.2}（{:.1} 秒）",
            d.count,
            d.discarded,
            d.rmse,
            psnr(d.rmse),
            started.elapsed().as_secs_f64()
        );
        drawn.push((ly, d));
    }

    if o.layers.is_none() {
        let (ly, d) = &drawn[0];
        write_file(&o.output, &svg(&cm, &work, &[(ly, d)]))?;
        say!("→ {}（描いた結果の画質は scripts/quality.sh で測る）", o.output);
        if let (Some(mp4), Some(b)) = (&o.orbit, &back) {
            write_orbit(&cm, &work, d, b, mp4)?;
        }
        if let (Some(mp4), Some(s)) = (&o.song, &song) {
            write_song(&cm, &work, d, s, mp4)?;
        }
        if let Some(mp4) = &o.breathe {
            write_breathe(&cm, &work, ly, d, mp4, started)?;
        }
        if let (Some(mp4), Some(to)) = (&o.morph, &o.to) {
            // モーフィング: B を A と同じ大きさ・設定で描き、図形どうしを補間する（GDR-ANIM-002）
            let mut wb = Work { px: raster::fit_to(&bmp::load(to)?, work.w, work.h), ow: work.ow, oh: work.oh, w: work.w, h: work.h, k: work.k, opaque: None, orig: None, hi: None };
            if let Some(st) = o.style {
                prep::apply(&mut wb.px, wb.w, wb.h, st.prep);
            }
            let db = draw(&cm, &wb, ly, started)?;
            say!("変わった先 {to}: 図形 {}（重なりで捨てた {}）", db.count, db.discarded);
            let scr = movie::Screen::new(work.w, work.h, o.aspect);
            let t = Target { w: work.w, h: work.h, px: Vec::new(), mask: vec![true; work.w * work.h], params: Params { alpha: o.alpha, ..Params::default() }, palette: Vec::new(), digit: None };
            morph::write(&t, &d.placed, &db.placed, (d.avg, db.avg), &scr, o.threads, movie::open(mp4)).map_err(|e| format!("モーフィング: {e}"))?;
            say!("→ {mp4}（モーフィングの動画）");
        }
        if let (Some(mp4), Some(raw)) = (&o.effect, &hole_b) {
            // 2 枚目を同じ大きさ・設定で描く（種類と数は --effect-hole-to-shape・to-n で替えられる）
            let mut wb = Work { px: raw.clone(), ow: work.ow, oh: work.oh, w: work.w, h: work.h, k: work.k, opaque: None, orig: None, hi: None };
            if let Some(st) = o.style
                && !st.prep.is_empty()
            {
                wb.orig = Some(wb.px.clone());
                prep::apply(&mut wb.px, wb.w, wb.h, st.prep);
            }
            let mut lb = (*ly).clone();
            let ts = o.hole_set.str("to-shape").trim();
            if !ts.is_empty() {
                lb.kinds = Kinds::parse(ts)?;
            }
            let tn = o.hole_set.num("to-n");
            if !tn.is_nan() {
                lb.n = tn as usize;
            }
            let db = draw(&cm, &wb, &lb, started)?;
            say!("組み上がる絵 {hole_to}: 図形 {}（重なりで捨てた {}）", db.count, db.discarded);
            let t = Target { w: work.w, h: work.h, px: Vec::new(), mask: vec![true; work.w * work.h], params: Params { alpha: o.alpha, ..Params::default() }, palette: Vec::new(), digit: None };
            let pb = wb.orig.clone().unwrap_or_else(|| wb.px.clone());
            write_effect(o, mp4, &work, &d.placed, &t, d.avg, Some((&db.placed, &pb, db.avg)))?;
        }
        if let (Some(res), Some(mp4)) = (&d.movie, &o.movie) {
            res.clone()?;
            let cfg = movie_single(o);
            if cfg.alpha {
                let scr = movie::Screen::new(work.w, work.h, o.aspect);
                say!("→ {mp4}（制作の過程の動画。透明・ProRes 4444。{}。絵は左上 ({}, {}) に {}×{}・{}×{}）", base_name(cfg.base), scr.ox, scr.oy, scr.w, scr.h, scr.fw, scr.fh);
                if work.opaque.is_none() && o.region.is_none() && o.aspect.is_none() {
                    say!("  入力に透明な所も範囲もないので、描く所は全部が不透明です");
                }
            } else {
                say!("→ {mp4}（制作の過程の動画{}）", if cfg.base == replay::Base::Fade { "。地は fade" } else { "" });
            }
        }
        if let (Some(res), Some(mp4)) = (&d.quiz, &o.quiz) {
            res.clone()?;
            say!("→ {mp4}（クイズの動画）");
        }
        return Ok(());
    }
    let all: Vec<(&Layer, &Drawn)> = drawn.iter().map(|(l, d)| (l, d)).collect();
    write_file(&o.output, &svg(&cm, &work, &all))?;
    let mut parts = Vec::new();
    for (ly, d) in &drawn {
        let one = svg(&cm, &work, &[(ly, d)]);
        write_file(&layer_name(&o.output, &d.name), &one)?;
        parts.push((d.depth, one));
    }
    say!("→ {}（層ごとの SVG は {}）", o.output, layer_name(&o.output, "名前"));
    if let Some(path) = &o.movie {
        write_film(o, &work, &drawn, path)?;
    }
    if let Some(mp4) = &o.camera {
        // カメラの動画: 層を奥から手前へ重ね、奥行きで横に流れ、全体がゆっくり寄る（GDR-IO-007）
        let scr = movie::Screen::new(work.w, work.h, o.aspect);
        if drawn.iter().all(|(l, _)| l.depth == 0.0) {
            say!("どの層も depth が 0 なので、カメラは寄るだけになります");
        }
        let imgs: Vec<camera::LayerImg> = drawn
            .iter()
            .map(|(l, d)| {
                let (c, m) = d.canvas.as_ref().unwrap();
                camera::prepare(c, m, work.w, work.h, l.depth)
            })
            .collect();
        camera::write(&imgs, work.w, work.h, &scr, &frame_cfg(o), movie::open(mp4)).map_err(|e| format!("カメラ: {e}"))?;
        say!("→ {mp4}（カメラの動画）");
    }
    if let Some(mp4) = &o.anim {
        // 層の動きの動画: まばたき・うなずき（GDR-ANIM-001）
        let scr = movie::Screen::new(work.w, work.h, o.aspect);
        if drawn.iter().all(|(l, _)| l.mv == anim::Move::None) {
            say!("どの層にも move がないので、動きません（層の設定に move=blink・move=nod を書く）");
        }
        let imgs: Vec<camera::LayerImg> = drawn
            .iter()
            .map(|(l, d)| {
                let (c, m) = d.canvas.as_ref().unwrap();
                camera::prepare(c, m, work.w, work.h, l.depth)
            })
            .collect();
        let moves: Vec<(anim::Move, f64)> = drawn.iter().map(|(l, _)| (l.mv, l.angle)).collect();
        anim::write(&imgs, &moves, work.w, work.h, &scr, &frame_cfg(o), movie::open(mp4)).map_err(|e| format!("動き: {e}"))?;
        say!("→ {mp4}（動きの動画）");
    }
    if let Some(p) = &o.preview && o.scroll {
        let srcs: Vec<(f64, String)> = drawn.iter().map(|(_, d)| (d.depth, rel_path(p, &layer_name(&o.output, &d.name)))).collect();
        write_file(p, &layers::preview_scroll(&srcs, work.ow, work.oh))?;
        say!("→ {p}（スクロールで動く見本のページ。「ここから写す」〜「ここまで」を貼り、層の SVG を同じ場所に置く）");
    } else if let Some(p) = &o.preview {
        write_file(p, &layers::preview(&parts, work.ow, work.oh))?;
        say!("→ {p}（ブラウザで開き、マウスを動かす）");
    }
    Ok(())
}

/// 演出の台本の行（`--parts-script` を書いた順につなぐ。書かなければ None = 既定の台本と近道に任せる。GDR-ANIM-040）
pub(super) fn script_lines(o: &Opt) -> Result<Option<Vec<scenario::Line>>, String> {
    if o.parts_script.is_empty() {
        return Ok(None);
    }
    let mut v = Vec::new();
    for sp in &o.parts_script {
        v.extend(scenario::load(sp)?);
    }
    Ok(Some(v))
}

/// 層だけの目標の絵を読み、評価の大きさにする（GDR-LAYER-006）。範囲と穴の座標が合うよう、入力の絵と同じ大きさでなければ止める。
/// 透明な所は、入力の絵と同じく描かない
fn layer_input(f: &str, name: &str, work: &Work, size: f64) -> Result<Work, String> {
    let im = bmp::load(f)?;
    if (im.w, im.h) != (work.ow, work.oh) {
        return Err(format!("層 {name}: input の絵は入力の絵と同じ大きさ（{}×{}）にしてください（今は {}×{}）: {f}", work.ow, work.oh, im.w, im.h));
    }
    if im.opaque.as_ref().is_some_and(|o| !o.contains(&true)) {
        return Err(format!("層 {name}: input の絵に不透明な画素がありません（全部が透明です）: {f}"));
    }
    Ok(shrink(&im, size))
}

/// 層を 1 つ描く
pub(super) fn draw(cm: &Common, work: &Work, ly: &Layer, started: std::time::Instant) -> Result<Drawn, String> {
    draw_with(cm, work, ly, started, &Extra::default())
}

/// 層を 1 つ描く（足し前 x の分だけ `draw` と違う）
pub(super) fn draw_with(cm: &Common, work: &Work, ly: &Layer, started: std::time::Instant, x: &Extra) -> Result<Drawn, String> {
    let (w, h, k) = (work.w, work.h, work.k);
    let read = |p: &Option<String>| p.as_deref().map(|f| Area::read(f, work.ow, work.oh)).transpose();
    let (region, holes) = (read(&ly.region)?, read(&ly.holes)?);
    // 範囲と穴は元の絵の座標。評価の画素の中心で判定する
    let at = |i: usize| (((i % w) as f64 + 0.5) / k, ((i / w) as f64 + 0.5) / k);
    // 範囲 かつ 不透明（GDR-IO-008）
    let m: Vec<bool> = (0..w * h).map(|i| region.as_ref().is_none_or(|a| a.contains(at(i).0, at(i).1)) && work.opaque.as_ref().is_none_or(|o| o[i])).collect();
    let hole0: Vec<bool> = (0..w * h).map(|i| holes.as_ref().is_some_and(|a| a.contains(at(i).0, at(i).1))).collect();
    let hole = mask::dilate(&hole0, w, h, (ly.grow * k).round() as i64);

    // 下地の色は、範囲の中で穴を除いた平均
    let (mut avg, mut cnt) = ([0.0; 3], 0.0);
    for i in 0..w * h {
        if m[i] && !hole[i] {
            for c in 0..3 {
                avg[c] += work.px[i * 3 + c];
            }
            cnt += 1.0;
        }
    }
    if cnt == 0.0 {
        return Err(format!("{}描く範囲に画素がありません（範囲と穴を確かめてください）", if ly.name.is_empty() { String::new() } else { format!("層 {}: ", ly.name) }));
    }
    avg = avg.map(|v| v / cnt);
    let mut px = work.px.clone();
    mask::fill_holes(&mut px, &hole, &m, w, h, ly.fill, avg);
    // 広げた帯（穴の外）は元の色に戻す。広げるのは、埋める色を輪郭の線から取らないためで、帯そのものは手前の層に隠れない
    for i in 0..w * h {
        if hole[i] && !hole0[i] {
            px[i * 3..i * 3 + 3].copy_from_slice(&work.px[i * 3..i * 3 + 3]);
        }
    }

    let clip = match &region {
        None => String::new(),
        Some(Area::Polys(ps)) => ps
            .iter()
            .map(|p| format!(r#"<polygon points="{}"/>"#, p.iter().map(|(x, y)| format!("{},{}", num1(x * k), num1(y * k))).collect::<Vec<_>>().join(" ")))
            .collect(),
        Some(Area::Bits { .. }) => format!(r#"<path d="{}"/>"#, mask::runs_path(&m, w, h)),
    };

    let o = cm.o;
    // 開始時の下地の絵（GDR-FIT-025）: 読めない画像・動画で長い探索を無駄にしないよう、探索の前に読む
    let gpic = ground::load(&ground::parse(&o.ground), o.ground_set.str("at"))?;
    let mut d_palette = String::new();
    // パレット（GDR-FIT-007）: 指定の色か、穴を埋めた後の絵の描いてよい画素から選んだ色。下地もパレットの色
    let pal: Vec<[f64; 3]> = match (&ly.palette, ly.colors) {
        (Some(p), _) => p.clone(),
        (None, Some(n)) => {
            let p = palette::kmeans(&px, &m, w, h, n, o.seed);
            if p.len() < n && !x.quiet {
                say!("絵の色が少ないので、パレットは {} 色です", p.len());
            }
            p
        }
        _ => Vec::new(),
    };
    if !pal.is_empty() {
        avg = palette::nearest(&pal, &avg);
    }
    // 作風の下地の色（GDR-FIT-013。白い紙など）
    if let Some(b) = o.style.and_then(|st| st.base) {
        avg = b.map(|v| v as f64);
    }
    // 開始時の下地の色（GDR-FIT-025）: パレット・作風の下地の色より優先する（パレットに入っていなくてよい）
    if let ground::Src::Color(c) = ground::parse(&o.ground) {
        avg = c;
    }
    if let Some(c) = x.base {
        avg = c;
    }
    if !pal.is_empty() && !x.quiet {
        say!("{}パレット: {}", if ly.name.is_empty() { String::new() } else { format!("層 {}: ", ly.name) }, palette::label(&pal));
    }
    if !pal.is_empty() {
        d_palette = palette::label(&pal);
    }
    let min_r = o.min_r.unwrap_or(if pal.is_empty() { fit::MIN_R } else { PALETTE_MIN_R });
    let min_h = if o.min_r.is_none() && pal.is_empty() { fit::MIN_H } else { 2.0 * min_r };
    let (cap, circle) = o.style.map(|st| (st.cap.map(|c| c * cm.size).unwrap_or(f64::INFINITY), st.circle)).unwrap_or((f64::INFINITY, false));
    let grid = o.style.and_then(|st| st.grid).map_or(0.0, |c| prep::cell(w, h, c) as f64);
    let t = Target { w, h, px, mask: m, params: Params { alpha: o.alpha, kinds: ly.kinds, min_r, min_h, elong: o.elong, cap, circle, grid, digit_min: (o.digit_set.num("min") * 10.0).ceil() / 10.0, tilt: o.digit_set.num("tilt").to_radians(), text_min: text_min(&o.digit_set), text_max: if o.digit_set.is_given("order-text-max") { (o.digit_set.num("order-text-max") * 10.0).floor() / 10.0 } else { f64::INFINITY }, text_tilt: o.digit_set.num(if o.digit_set.is_given("order-text-tilt") { "order-text-tilt" } else { "tilt" }).to_radians(), ..Params::default() }, palette: pal, digit: cm.digit.clone() };
    let mut cur: Vec<f64> = (0..w * h * 3).map(|i| avg[i % 3]).collect();
    // 透明のある絵: 動画のコマでは透明を表せないので、透明な所は白にする（図形は不透明な所だけに置く。GDR-IO-008）
    if let Some(op) = &work.opaque {
        for i in (0..w * h).filter(|&i| !op[i]) {
            cur[i * 3..i * 3 + 3].copy_from_slice(&[255.0; 3]);
        }
    }
    // 下地を残す形（GDR-FIT-025）: 探索の始めの絵を、画面に合わせた下地の描く場所の部分にする（透明な所・範囲の外も下地のまま）
    let mut d_ground = None;
    if let Some(pic) = gpic.as_ref().filter(|_| !ground_fades(o)) {
        let ((sw, sh), r) = ground_frame(o, w, h);
        let scr = ground::place(pic, sw, sh, ground::Fit::parse(o.ground_set.str("fit")));
        cur = ground::over(&ground::crop(&scr, sw, sh, r, w, h), avg);
        let bytes: Vec<u8> = cur.iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect();
        let name = std::path::Path::new(&o.ground).file_name().map_or(o.ground.clone(), |f| f.to_string_lossy().into_owned());
        let mut meta = format!(" ground={name}");
        if matches!(ground::parse(&o.ground), ground::Src::Video(_)) {
            write!(meta, " ground-at={}", o.ground_set.str("at")).unwrap();
        }
        write!(meta, " ground-fit={} ground-screen={sw}x{sh} ground-rect={},{},{},{}", o.ground_set.str("fit"), num1(r.0), num1(r.1), num1(r.2), num1(r.3)).unwrap();
        if !x.quiet {
            say!("下地: {} の{}（{sw}×{sh} に {}）を残し、その上に描きます（SVG・--movie・--quiz にも入ります）", o.ground, if matches!(ground::parse(&o.ground), ground::Src::Video(_)) { "コマ" } else { "絵" }, o.ground_set.str("fit"));
        }
        d_ground = Some((ground::base64(&ground::bmp(&bytes, w, h)), meta));
    }
    if let Some((px, meta)) = &x.under {
        cur.copy_from_slice(px);
        let bytes: Vec<u8> = cur.iter().map(|v| *v as u8).collect();
        d_ground = Some((ground::base64(&ground::bmp(&bytes, w, h)), meta.clone()));
    }
    let plan = Plan { shapes: ly.n, searches: cm.searches, threads: o.threads, seed: o.seed, max_r0: cm.size / 3.0, pow: o.pow, batch: cm.batch, reseed: x.reseed };
    let mut d = Drawn { name: ly.name.clone(), depth: ly.depth, avg, ground: None, clip, shapes: String::new(), count: 0, by_kind: [0; 4], discarded: 0, rmse: 0.0, movie: None, quiz: None, palette: d_palette, canvas: None, placed: Vec::new(), start: Vec::new(), film: None };
    d.ground = d_ground;
    let every = o.every.unwrap_or(ly.n).max(1);
    // 動画の画面（GDR-IO-006）
    let screen = movie::Screen::new(w, h, o.aspect);
    // 動画: 置いた図形・番号・ラウンドの境目を残し、描き終えた後に当て直してコマを作る（GDR-IO-003・GDR-IO-028）
    let mut rec = o.movie.as_ref().map(|_| replay::Rec::default());
    // クイズ: 文字の絵を先に作り（失敗を早く知る）、置いた図形の並びを持つ（GDR-IO-005）
    let quiz_texts = match &o.quiz {
        None => None,
        Some(_) => {
            Some(quiz::Texts::render(&o.title.as_deref().unwrap_or(quiz::DEFAULT_TITLE).split('|').map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("　"), o.answer.as_deref(), o.quiz_words.as_ref().unwrap_or(&quiz::DEFAULT_WORDS.map(String::from)), &screen)?)
        }
    };
    let base = cur.clone();
    let mut placed: Vec<Shape> = Vec::new();
    let gcols = o.digit_set.num("grid") as usize;
    let st = if gcols > 0
        && let Some(dg) = &t.digit
    {
        // 数字の格子（GDR-FIT-018）: 探さずに 1 マスに 1 字
        let ds = &o.digit_set;
        let lay = grid_layout(cm, dg, w, h, gcols)?;
        let order = dgrid::by_ink(&dg.set, |d| dg.glyphs.ink(d as usize));
        let seq = (!dg.order.is_free()).then_some(dg.order.seq.as_slice());
        let (digits, _) = dgrid::choose(&t, &cur, &lay, &order, seq, grid_pick(ds, dg, false), ds.str("grid-norm") == "rank", avg, o.threads);
        // 文字の格子は空白のマスに図形を作らないので、置いた字の数で確かめる（GDR-FIT-019）
        if o.parts.is_some() && !dg.glyphs.cell && lay.len() > parts::MAX_SHAPES {
            let hw = dg.set.iter().map(|&d| dg.glyphs.g[d as usize].hw).fold(0.0, f64::max);
            let fit = dgrid::max_cols(w, h, ds.num("grid-gap"), hw, parts::MAX_SHAPES).map_or(String::new(), |(c, n)| format!("。この絵なら --digit-grid {c}（{n} マス）まで"));
            return Err(format!("--parts は図形 {} 枚までです（数字の格子が {} マス{fit}。GDR-ANIM-039）", parts::MAX_SHAPES, lay.len()));
        }
        let painted = dgrid::paint(&t, &cur, &lay, &digits, o.threads);
        let n_put = painted.iter().flatten().count();
        if o.parts.is_some() && n_put > parts::MAX_SHAPES {
            return Err(format!("--parts は図形 {} 枚までです（文字の格子に置いた字が {n_put}。列を減らしてください。GDR-FIT-019）", parts::MAX_SHAPES));
        }
        if o.parts.is_some() && n_put == 0 {
            return Err("文字の格子に置いた字がないので、部品箱の動画を作れません".into());
        }
        let id = dg.glyphs.id();
        for b in painted.iter().flatten() {
            if o.parts.is_some() {
                placed.push(*b);
            }
            t.apply(&mut cur, b);
            d.shapes.push_str(&shape_svg_id(b, id));
            d.count += 1;
        }
        // テキストに書き出す（GDR-IO-026）
        if ds.is_given("text") {
            write_grid_text(ds.str("text"), Some((&lay, &digits, &visible_cells(&painted, avg))), dg)?;
        }
        if dg.glyphs.cell {
            say!("文字の格子: {} 列 × {} 行（{} マス・置いた字 {n_put}・字の大きさ {}）", lay.cols, lay.rows, lay.len(), lay.s);
        } else {
            say!("数字の格子: {} 列 × {} 行（{} マス・字の大きさ {}）", lay.cols, lay.rows, lay.len(), lay.s);
        }
        fit::Stats::default()
    } else {
        let gid = cm.digit.as_ref().map_or("kd", |dg| dg.glyphs.id());
        t.run(&mut cur, &plan, |n, best, _| {
        if let (Some(r), Some(b)) = (rec.as_mut(), best) {
            r.shapes.push((n, *b));
        }
        if let Some(b) = best
            && (quiz_texts.is_some() || o.morph.is_some() || o.parts.is_some() || o.effect.is_some() || x.keep)
        {
            placed.push(*b);
        }
        if let Some(b) = best {
            d.shapes.push_str(&shape_svg_id(b, gid));
            d.count += 1;
            d.by_kind[match b.e.kind() {
                Kind::Ellipse => 0,
                Kind::Triangle => 1,
                Kind::Rect => 2,
                // 数字はほかの種類と並べない（GDR-FIT-016）。図形で補うときだけ内訳を出す（GDR-FIT-021）
                Kind::Glyph => 3,
            }] += 1;
        }
        if o.every.is_some() && n % every == 0 && n != ly.n {
            let name = step_name(&o.output, n);
            write_file(&name, &svg(cm, work, &[(ly, &d)]))?;
            say!("{n}/{} 枚目 図形 {} → {name}（{:.1} 秒）", ly.n, d.count, started.elapsed().as_secs_f64());
        }
        Ok(())
    })?
    };
    d.discarded = st.discarded;
    d.rmse = t.rmse(&cur);
    // 文の字（GDR-FIT-026・027）
    if st.text_lost > 0 {
        say!("文の字 {} 字は置けませんでした（描いてよい所に掛からない・差が減らない。--digit-order-text-force on で差が増えても置きます）", st.text_lost);
    }
    if let Some(n) = st.stopped.filter(|_| !x.quiet) {
        // 止めた（GDR-FIT-010）: 動画は完成の絵で残りのコマを埋める
        say!(
            "{}評価の RMSE が {} 以下・差がどこでも {} 階調以下になったので、{n}/{} 枚目で止めました",
            if ly.name.is_empty() { String::new() } else { format!("層 {}: ", ly.name) },
            fit::STOP_RMSE,
            fit::STOP_DIFF,
            ly.n
        );
        if st.text_after_stop > 0 {
            say!("止めた後に、残りの文の字 {} 字を置きました", st.text_after_stop);
        }
    }
    if o.morph.is_some() {
        d.placed = placed.clone();
    }
    if x.keep {
        d.placed = placed.clone();
        d.start = base.clone();
    }
    if o.camera.is_some() || o.anim.is_some() || x.keep {
        d.canvas = Some((cur.clone(), t.mask.clone()));
    }
    if let (Some(r), Some(_)) = (rec.as_mut(), &o.layers) {
        // 層の動画は全部の層を描き終えてから書く（GDR-ANIM-058）
        r.rounds = st.rounds.clone();
        let lite = Target { w, h, px: t.px.clone(), mask: t.mask.clone(), params: t.params, palette: Vec::new(), digit: t.digit.clone() };
        d.film = Some((lite, base.clone(), std::mem::take(r), ly.n));
    } else if let (Some(mut r), Some(path)) = (rec, &o.movie) {
        r.rounds = st.rounds.clone();
        let cfg = movie_single(o);
        let res = if cfg.alpha {
            replay::write_single(&t, &base, &r, ly.n, &cfg, &screen, movie::open_alpha(path))
        } else {
            replay::write_single(&t, &base, &r, ly.n, &cfg, &screen, movie::open(path))
        };
        d.movie = Some(res.map_err(|e| format!("動画: {e}")));
    }
    if let (Some(texts), Some(mp4)) = (&quiz_texts, &o.quiz) {
        // 透明のある絵: 透明な所は写真の代わりに描き終えた絵の色にする（切り替えで色が飛ばない。GDR-IO-008）
        let mut photo = work.orig.clone().unwrap_or_else(|| work.px.clone());
        if let Some(op) = &work.opaque {
            for i in (0..w * h).filter(|&i| !op[i]) {
                photo[i * 3..i * 3 + 3].copy_from_slice(&cur[i * 3..i * 3 + 3]);
            }
        }
        // 線画から始める（GDR-ANIM-003）: sketch の組で線の図形をもう 1 回描く（加工の前の写真から。範囲は同じ）
        let lines = if o.quiz_lines {
            let sk = STYLES.iter().find(|st| st.name == "sketch").unwrap();
            let mut lp = work.orig.clone().unwrap_or_else(|| work.px.clone());
            prep::apply(&mut lp, w, h, sk.prep);
            let pal = palette::parse(sk.palette.unwrap())?;
            let paper: Vec<f64> = (0..w * h * 3).map(|i| sk.base.unwrap()[i % 3] as f64).collect();
            let lt = Target { w, h, px: lp, mask: t.mask.clone(), params: Params { alpha: sk.alpha, kinds: Kinds::parse(sk.kinds)?, min_r: sk.min_r.unwrap(), min_h: 2.0 * sk.min_r.unwrap(), elong: sk.elong.unwrap(), ..Params::default() }, palette: pal, digit: None };
            let lv = &LEVELS[o.quality];
            let lplan = Plan { shapes: (sk.n * lv.num / lv.den).max(1), ..plan };
            let mut lcur = paper.clone();
            let mut lshapes: Vec<Shape> = Vec::new();
            lt.run(&mut lcur, &lplan, |_, b, _| {
                if let Some(b) = b {
                    lshapes.push(*b);
                }
                Ok(())
            })?;
            say!("クイズの線: 図形 {}", lshapes.len());
            Some((lt, lshapes, paper))
        } else {
            None
        };
        let inp = quiz::Input {
            t: &t,
            shapes: &placed,
            base: &base,
            photo: &photo,
            w,
            h,
            seed: o.seed,
            scr: screen,
            lines: lines.as_ref().map(|(lt, ls, p)| quiz::Lines { t: lt, shapes: ls, base: p, color: quiz::color_frames(o.quiz_color_len.unwrap_or(1.0)) }),
        };
        let res = quiz::write(&inp, texts, movie::open(mp4)).map_err(|e| format!("クイズ: {e}"));
        d.quiz = Some(res);
    }
    if let Some(mp4) = &o.parts {
        // 部品箱の動画（GDR-ANIM-005・006）
        if o.answer.is_some() && o.quiz.is_none() && o.parts_quiz {
            eprintln!("--answer は部品箱の動画では使いません（最後は文字なしで写真を画面いっぱいに見せます。GDR-ANIM-011）");
        }
        if hides_last_text(o) {
            eprintln!("--parts-texts の 7 つ目（完成形）は --parts-quiz では出しません（最後は文字なしで写真を画面いっぱいに見せます。GDR-ANIM-016）");
        }
        let texts = o.parts_texts.as_ref().map(|t| {
            let v: Vec<String> = if t == "quiz" {
                parts::QUIZ_TEXTS.iter().map(|s| s.to_string()).chain(std::iter::once(o.answer.clone().unwrap_or_default())).collect()
            } else {
                t.split(',').map(|s| s.trim().to_string()).collect()
            };
            std::array::from_fn(|i| v[i].clone())
        });
        let photo = work.orig.clone().unwrap_or_else(|| work.px.clone());
        // 部品が飛ぶ順（--parts-order-*）と雪崩の時間の値（--parts-avalanche-*。GDR-ANIM-056）
        let order = if o.order_set.given().is_some() { Some(parts::OrderCfg::from(&o.order_set, work.ow, work.oh, w, h)?) } else { None };
        let avt = o.parts_avalanche.then(|| parts::AvTime::from(&o.av_set));
        if let (Some(c), Some(_)) = (&order, &avt) {
            let grp = parts::groups(&placed, w, h);
            let tiers = (2..parts::G).filter(|&g| grp.contains(&g)).count();
            if let Some(m) = parts::pattern::unused_note(c, tiers) {
                say!("{m}");
            }
        }
        if o.parts_shot {
            // 撃ち込む UI（箱なし。照準を合わせて部品を撃ち込む。GDR-FIT-016 の追記）
            let inp = parts::Input { shapes: &placed, alpha: t.params.alpha, base: avg, photo: &photo, mask: &t.mask, w, h, texts: None, pause: 0.0, avalanche: None, order: None, landscape: o.aspect == Some((16, 9)), full_finale: false, hi: None, reverse: false, burst: false, hype: None, extra: 0.0, finale_text: if o.finale_cta || !o.finale_texts.is_empty() { Some(finale::FinaleText::from(&finale_rows(o), &o.finale_set)?) } else { None }, title: None, digit: t.digit.clone(), script: None, ground: ground_of(o, &gpic, &t, avg)? };
            let scenes = parts::shot::write(&inp, &o.shot_set, movie::open_with_audio(mp4, audio_fn(o, &[], &placed, w, h)))?.1;
            let table: String = scenes.iter().map(|s| format!("{:.1}\t{:.1}\t{}\n", s.start, s.end, s.name)).collect();
            let txt = iocheck::sidecar(mp4, ".txt");
            write_file(&txt, &format!("始まり（秒）\t終わり（秒）\t場面\n{table}"))?;
            say!("→ {mp4}（部品箱の動画・撃ち込む UI。{:.1} 秒）・{txt}（区切りの時刻）", scenes.last().map_or(0.0, |s| s.end));
        } else if o.parts_stream {
            // ストリーム UI（箱なし。数字の図形のほか、楕円・三角形・長方形も。GDR-FIT-016 の追記）
            let inp = parts::Input { shapes: &placed, alpha: t.params.alpha, base: avg, photo: &photo, mask: &t.mask, w, h, texts: None, pause: 0.0, avalanche: None, order: order.clone(), landscape: o.aspect == Some((16, 9)), full_finale: false, hi: None, reverse: false, burst: false, hype: None, extra: 0.0, finale_text: if o.finale_cta || !o.finale_texts.is_empty() { Some(finale::FinaleText::from(&finale_rows(o), &o.finale_set)?) } else { None }, title: None, digit: t.digit.clone(), script: script_lines(o)?, ground: ground_of(o, &gpic, &t, avg)? };
            let scenes = parts::stream::write(&inp, &o.stream_set, movie::open_with_audio(mp4, audio_fn(o, &[], &placed, w, h)))?.1;
            let table: String = scenes.iter().map(|s| format!("{:.1}\t{:.1}\t{}\n", s.start, s.end, s.name)).collect();
            let txt = iocheck::sidecar(mp4, ".txt");
            write_file(&txt, &format!("始まり（秒）\t終わり（秒）\t場面\n{table}"))?;
            say!("→ {mp4}（部品箱の動画・ストリーム UI。{:.1} 秒）・{txt}（区切りの時刻）", scenes.last().map_or(0.0, |s| s.end));
        } else {
        // 合図（GDR-ANIM-029）は描く前に決まる（効果音・ジングルが使う）。逆向きの型にはない
        let q = if o.parts_reverse { Vec::new() } else { parts::cues(&placed, w, h, o.parts_pause, avt.as_ref(), order.as_ref(), o.parts_quiz, &parts::CueCfg::from(&o.cue_set)) };
        // ジングルを鳴り終わるまで見せるときの、完成形に足す秒（GDR-IO-019）
        let grp = parts::groups(&placed, w, h);
        let len0 = if o.parts_reverse { parts::frames_rev(&grp, o.parts_pause, avt.as_ref()) } else { parts::frames(&grp, o.parts_pause, avt.as_ref()) } as f64 / 30.0;
        let mut extra = jingle_extra(o, &q, len0)?;
        // 完成形の文字を読む時間まで延ばす（GDR-ANIM-030。ジングルの分と大きいほう）
        if o.finale_cta || !o.finale_texts.is_empty() {
            let ft = finale::FinaleText::from(&finale_rows(o), &o.finale_set)?;
            if ft.read > 0.0
                && let Some(tf) = q.iter().find(|c| c.kind == parts::CueKind::Finale).map(|c| c.t)
            {
                let over = tf + ft.need() - len0;
                if over > extra + 1e-9 {
                    extra = (over * 30.0).ceil() / 30.0;
                }
            }
        }
        let inp = parts::Input { shapes: &placed, alpha: t.params.alpha, base: avg, photo: &photo, mask: &t.mask, w, h, texts, pause: o.parts_pause, avalanche: avt, order: order.clone(), landscape: o.aspect == Some((16, 9)), full_finale: o.parts_quiz, hi: work.hi.as_ref().map(|(hw, hh, px)| (&px[..], *hw, *hh)), reverse: o.parts_reverse, burst: o.parts_burst.unwrap_or(true), hype: o.hype.then(|| hype::Hype::from(&o.hype_set)), extra, finale_text: if o.finale_cta || !o.finale_texts.is_empty() { Some(finale::FinaleText::from(&finale_rows(o), &o.finale_set)?) } else { None }, title: if o.parts_reverse { None } else { o.title.as_ref().map(|t| match t.split_once('|') { Some((a, b)) => (a.trim().to_string(), Some(b.trim().to_string())), None => (t.trim().to_string(), None) }) }, digit: t.digit.clone(), script: script_lines(o)?, ground: ground_of(o, &gpic, &t, avg)? };
        // 印の桁のスロー（GDR-FIT-016 の追記）: 合図の時刻も動画の時刻にずらす
        let mut q = q;
        if let Some(st) = parts::stretch(&inp)? {
            for c in &mut q {
                c.t = st.to_video(c.t);
            }
        }
        let scenes = parts::write(&inp, &frame_cfg(o), movie::open_with_audio(mp4, audio_fn(o, &q, &placed, w, h)))?.1;
        if inp.extra > 0.0 {
            say!("完成形を {:.2} 秒延ばしました（ジングルを鳴り終わるまで・完成形の文字を読む時間まで。--parts-jingle-extend・--parts-finale-text-read）", inp.extra);
        }
        let table: String = scenes.iter().map(|s| format!("{:.1}\t{:.1}\t{}\n", s.start, s.end, s.name)).collect();
        let txt = iocheck::sidecar(mp4, ".txt");
        write_file(&txt, &format!("始まり（秒）\t終わり（秒）\t場面\n{table}"))?;
        say!("→ {mp4}（部品箱の動画。{:.1} 秒）・{txt}（区切りの時刻）", scenes.last().map_or(0.0, |s| s.end));
        // 合図の表（GDR-ANIM-029）。逆向きの型では書かない
        if !o.parts_reverse && !o.no_cues {
            let path = o.cues.clone().unwrap_or_else(|| iocheck::sidecar(mp4, ".cues.txt"));
            write_file(&path, &parts::cue_table(&q, o.cue_set.num("digits").round() as usize))?;
            say!("→ {path}（合図の表。{} 行）", q.len());
        }
        }
    }
    // 組み上がる 2 枚目があるときは、2 枚目も描いてから run で書く（GDR-ANIM-045）
    if let Some(mp4) = &o.effect
        && o.hole_set.str("to").trim().is_empty()
    {
        write_effect(o, mp4, work, &placed, &t, avg, None)?;
    }
    if o.effect.is_some() && !o.hole_set.str("to").trim().is_empty() {
        d.placed = placed.clone();
    }
    Ok(d)
}

/// 文の字の高さの半分の下限（`--digit-order-text-min`。付けなければ `--digit-min`。0.1 単位に切り上げる。GDR-FIT-026）
pub(super) fn text_min(ds: &opts::Set) -> f64 {
    (ds.num(if ds.is_given("order-text-min") { "order-text-min" } else { "min" }) * 10.0).ceil() / 10.0
}

/// 1 枚の制作の過程の動画の書き方（`--movie-*`。GDR-IO-028）
fn movie_single(o: &Opt) -> replay::Single {
    let ms = &o.movie_set;
    let or = |k: &str, d: f64| if ms.is_given(k) { ms.num(k) } else { d };
    let base = if ms.str("base") == "fade" { replay::Base::Fade } else { replay::Base::Flat };
    let paper = opts::color(ms.str("paper"));
    replay::Single { pace: replay::Pace::new(or("paint", 10.0), or("hold", 1.0), ms.num("pow")), base, paper, alpha: o.movie.as_deref().is_some_and(check::movie_alpha) }
}

/// 地の出し方の名前（知らせに出す）
fn base_name(b: replay::Base) -> &'static str {
    match b {
        replay::Base::Flat => "地は flat",
        replay::Base::Fade => "地は fade",
    }
}

/// 層を奥から順に描く 1 本の動画を書く（GDR-ANIM-058）
fn write_film(o: &Opt, work: &Work, drawn: &[(Layer, Drawn)], path: &str) -> Result<(), String> {
    let ms = &o.movie_set;
    let secs = |k: &str, d: f64| if ms.is_given(k) { ms.num(k) } else { d };
    let frames_of = |sec: f64| (sec * replay::FPS).round() as usize;
    let base = if ms.str("base") == "flat" { replay::Base::Flat } else { replay::Base::Fade };
    let alpha = check::movie_alpha(path);
    let cfg = film::Cfg { base, pow: ms.num("pow"), gap: frames_of(ms.num("gap")), hold: frames_of(secs("hold", 5.0)), paper: opts::color(ms.str("paper")).unwrap_or([255.0; 3]), alpha };
    let frames: Vec<usize> = drawn.iter().map(|(ly, _)| frames_of(ly.film.paint.unwrap_or(secs("paint", 6.0))).max(1)).collect();
    let (starts, total) = film::plan(&frames, cfg.gap, cfg.hold);
    let last = film::done_at(&starts, &frames, frames.len() - 1);
    let mut layers = Vec::new();
    for (i, (ly, d)) in drawn.iter().enumerate() {
        let (t, start, rec, n) = d.film.as_ref().expect("--movie のときは層ごとに材料を残す");
        let fx = match &ly.film.effect {
            None => None,
            Some(name) => {
                let at = if ly.film.start.as_deref().unwrap_or(ms.str("effect-start")) == "end" { last } else { film::done_at(&starts, &frames, i) };
                let fade = frames_of(ly.film.fade.unwrap_or(ms.num("effect-fade")));
                let len = ((total - at) as f64 / replay::FPS).max(1.0 / replay::FPS);
                layer_act(o, work, ly, d, t, start, rec, name, len, i).map_err(|e| format!("層 {}: {e}", ly.name))?.map(|act| film::Fx { act, start: at, fade })
            }
        };
        layers.push(film::Layer { t, start, rec, n: *n, frames: frames[i], fx });
    }
    if drawn.iter().any(|(l, _)| l.depth != 0.0 || l.mv != anim::Move::None) && o.camera.is_none() && o.anim.is_none() {
        say!("層の動画は depth・move を使いません（--camera・--anim の値です）");
    }
    let scr = movie::Screen::new(work.w, work.h, o.aspect);
    let res = if alpha { film::write(&layers, &cfg, &scr, movie::open_alpha(path)) } else { film::write(&layers, &cfg, &scr, movie::open(path)) };
    res.map_err(|e| format!("層の動画: {e}"))?;
    let order: Vec<String> = drawn.iter().zip(&starts).map(|((l, _), s)| format!("{} {:.1} 秒〜", l.name, *s as f64 / replay::FPS)).collect();
    let kind = if alpha { format!("透明・ProRes 4444。絵は左上 ({}, {}) に {}×{}・", scr.ox, scr.oy, scr.w, scr.h) } else { String::new() };
    say!("→ {path}（層の動画。{kind}{:.1} 秒・{}×{}・地は {}。{}）", total as f64 / replay::FPS, scr.fw, scr.fh, if base == replay::Base::Fade { "fade" } else { "flat" }, order.join("・"));
    Ok(())
}

/// 層の演出を組み立てる（GDR-ANIM-058）。len は演出の始まりから動画の終わりまでの秒。演出にする図形がなければ知らせて None。範囲が読めなければ誤り
#[allow(clippy::too_many_arguments)]
fn layer_act<'a>(o: &Opt, work: &Work, ly: &Layer, d: &Drawn, t: &'a Target, start: &[f64], rec: &'a replay::Rec, name: &str, len: f64, i: usize) -> Result<Option<Box<dyn film::Act + 'a>>, String> {
    let f = &ly.film;
    let (w, h) = (work.w, work.h);
    let inf = effect::info(name).ok_or("知らない演出です")?;
    let shapes: Vec<Shape> = rec.shapes.iter().map(|(_, s)| *s).collect();
    let opts = effect::Opts { wind: f.wind.unwrap_or(inf.wind.unwrap_or(180.0)), amount: f.amount.unwrap_or(1.0), len, seed: rng::mix(o.seed ^ (i as u64 + 1)), dim: 0.0 };
    let pl = effect::Place { ox: 0.0, oy: 0.0, scale: 1.0, fw: w, fh: h, iw: w, ih: h };
    let (sx, sy) = (work.ow as f64 / w as f64, work.oh as f64 / h as f64);
    let region_of = |fs: &[String]| -> Result<Option<effect::Region>, String> {
        if fs.is_empty() {
            return Ok(None);
        }
        let areas = fs.iter().map(|p| Area::read(p, work.ow, work.oh)).collect::<Result<Vec<_>, _>>()?;
        Ok(Some(effect::Region::new(&pl, |x, y| areas.iter().any(|a| a.contains(x * sx, y * sy)))))
    };
    let region = region_of(f.region.as_slice())?;
    let scr = movie::Screen::new(w, h, None);
    let none = |what: &str| {
        let keys = match name {
            "sway" => "effect-sway・effect-color・effect-region",
            "motion" => "effect-motion・effect-color・effect-region",
            _ => "effect-color・effect-region",
        };
        say!("層 {}: {what}図形がないので、演出 {name} はしません（{keys} を見直してください）", ly.name);
        Ok(None)
    };
    match name {
        "sway" => {
            let groups = match &f.color {
                Some(cs) => vec![effect::SwayGroup::of(cs.clone())],
                None => f.sway.clone(),
            };
            let regions = groups.iter().map(|g| region_of(&g.region)).collect::<Result<Vec<_>, _>>()?;
            let fx = effect::Sway::new(t, &shapes, d.avg, scr, groups, region.as_ref(), &regions, &opts).unrounded().on(start);
            if fx.chosen().iter().all(|&c| c == 0) {
                return none("そよがせる色の");
            }
            say!("層 {}: 演出 sway（{}）", ly.name, fx.groups_note().join("・"));
            Ok(Some(Box::new(film::Moves(move |tt, k| fx.picture_k(tt, k)))))
        }
        "motion" => {
            let mut groups = match &f.color {
                Some(cs) => vec![effect::MotionGroup::of(cs.clone(), effect::motion::Move::Spin)],
                None => f.motion.clone(),
            };
            for g in &mut groups {
                g.clip_boxes(work.ow as f64, work.oh as f64)?;
            }
            let kb = w as f64 / work.ow as f64;
            let groups: Vec<_> = groups.iter().map(|g| g.scaled(kb)).collect();
            let regions = groups.iter().map(|g| region_of(&g.region)).collect::<Result<Vec<_>, _>>()?;
            let fx = effect::Motion::new(t, &shapes, d.avg, scr, groups, region.as_ref(), &regions, &opts).unrounded().on(start);
            if fx.chosen().iter().all(|&c| c == 0) {
                return none("動かす色の");
            }
            say!("層 {}: 演出 motion（{}）", ly.name, fx.groups_note().join("・"));
            Ok(Some(Box::new(film::Moves(move |tt, k| fx.picture_k(tt, k)))))
        }
        _ => {
            let colors = match &f.color {
                Some(cs) => cs.clone(),
                None if matches!(name, "confetti" | "butterflies") => effect::photo_palette(&t.px, Some(&t.mask), &effect::default_colors(name)),
                None => effect::default_colors(name),
            };
            let seeds = if inf.family == effect::Family::Scatter {
                let inside = |x: f64, y: f64| region.as_ref().is_none_or(|r| r.inside(x, y));
                effect::pick(&shapes, inside, f.color.as_deref(), effect::seed_rule(name), w.max(h) as f64, opts.seed)
            } else {
                Vec::new()
            };
            if inf.family == effect::Family::Scatter && seeds.is_empty() && name != "embers" {
                return none("写しにする");
            }
            let rg = region.clone().unwrap_or_else(|| effect::Region::rect(&pl, inf.rect));
            let at = f.at.map(|(x, y)| (x * w as f64 / work.ow as f64, y * h as f64 / work.oh as f64));
            let base = vec![0u8; w * h * 3];
            let ctx = effect::Ctx { name, seeds: &seeds, pl, o: opts, region: rg, colors, base: &base, at };
            let fx = effect::build(&ctx);
            say!("層 {}: 演出 {name}（{}）", ly.name, fx.note());
            Ok(Some(Box::new(film::Particles { fx, w, h })))
        }
    }
}
