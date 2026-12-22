//! 描いてから動画にする出口（彫刻 `--orbit`・投げる `--toss`・曲 `--song`・息 `--breathe`。GDR-ANIM-052〜054・059）: 引数の検査と、描き直して動画のモジュールに渡す流れ

use super::*;

/// 指定した出口（名前・書き先・図形の数の既定）。検査を通った後は 1 つだけ
pub(super) fn show(o: &Opt) -> Option<(&'static str, &str, usize)> {
    shows(o).into_iter().next()
}

fn shows(o: &Opt) -> Vec<(&'static str, &str, usize)> {
    [("--orbit", &o.orbit, orbit::DEFAULT_SHAPES), ("--toss", &o.toss, toss::DEFAULT_SHAPES), ("--song", &o.song, song::DEFAULT_SHAPES), ("--breathe", &o.breathe, breathe::DEFAULT_SHAPES)].into_iter().filter_map(|(k, p, n)| p.as_deref().map(|p| (k, p, n))).collect()
}

/// 検査: 親のオプション・一緒に使えないもの・図形の数の既定
pub(super) fn check_shows(o: &mut Opt) -> Result<(), String> {
    for (set, on, k) in [(&o.orbit_set, o.orbit.is_some(), "--orbit"), (&o.toss_set, o.toss.is_some(), "--toss"), (&o.song_set, o.song.is_some(), "--song"), (&o.breathe_set, o.breathe.is_some(), "--breathe")] {
        if let Some(g) = set.given()
            && !on
        {
            return Err(format!("{g} は {k} と一緒に使います"));
        }
    }
    let v = shows(o);
    let Some(&(k, path, n)) = v.first() else {
        return Ok(());
    };
    if let Some((k2, _, _)) = v.get(1) {
        return Err(format!("{k} と {k2} は一緒に使えません"));
    }
    if !iocheck::ext_is(path, &[".mp4"]) {
        return Err(format!("{k} は .mp4 のファイルです: {path}"));
    }
    let no = [
        ("--movie", o.movie.is_some()),
        ("--quiz", o.quiz.is_some()),
        ("--camera", o.camera.is_some()),
        ("--anim", o.anim.is_some()),
        ("--morph", o.morph.is_some()),
        ("--parts", o.parts.is_some()),
        ("--effect", o.effect.is_some()),
        ("--video", o.video_out.is_some()),
        ("--layers", o.layers.is_some()),
        ("-e（途中の SVG）", o.every.is_some()),
        ("--no-paper（動画は透明を持てない）", o.no_paper),
        ("--shape digit（数字の図形）", o.kinds.as_slice().contains(&Kind::Glyph)),
        ("縁の線のある作風", o.style.is_some_and(|st| st.stroke.is_some())),
    ];
    if let Some((x, _)) = no.iter().find(|x| x.1) {
        return Err(format!("{k} は {x} と一緒に使えません"));
    }
    for (set, key, name) in [(&o.breathe_set, "count", "--breathe-count"), (&o.orbit_set, "to-n", "--orbit-to-n")] {
        let v = set.num(key);
        if !v.is_nan() && v.fract() != 0.0 {
            return Err(format!("{name} は整数です: {v}"));
        }
    }
    if o.orbit.is_some() {
        if o.orbit_set.str("to").trim().is_empty() {
            return Err("--orbit は --orbit-to 絵（真裏の絵）と一緒に使います".into());
        }
        // 図形を画面の別の場所に置き直すので、範囲と穴・下地は当てられない
        for (k, on) in [("--region", o.region.is_some()), ("--holes", o.holes.is_some()), ("--ground（まわりの色は --orbit-back）", ground::parse(&o.ground) != ground::Src::Auto)] {
            if on {
                return Err(format!("--orbit は {k} と一緒に使えません"));
            }
        }
        let ts = o.orbit_set.str("to-shape").trim();
        if !ts.is_empty() && Kinds::parse(ts).map_err(|e| format!("--orbit-to-shape: {e}"))?.as_slice().contains(&Kind::Glyph) {
            return Err("--orbit-to-shape に digit は使えません".into());
        }
        orbit::Cfg::from(&o.orbit_set)?;
    }
    if o.toss.is_some() {
        // 破片を並べて色を式で決めるので、探索と色を寄せる処理・範囲は当てられない（GDR-FIT-029）
        let no = [
            ("--region", o.region.is_some()),
            ("--holes", o.holes.is_some()),
            ("--ground（まわりの色は --toss-back）", ground::parse(&o.ground) != ground::Src::Auto),
            ("--style", o.style.is_some()),
            ("--colors", o.colors.is_some()),
            ("--palette", o.palette.is_some()),
            ("-k・--searches（探索を使わない）", o.given.searches),
            ("--batch（探索を使わない）", o.given.batch),
            ("--pow（探索を使わない）", o.given.pow),
        ];
        if let Some((x, _)) = no.iter().find(|x| x.1) {
            return Err(format!("--toss は {x} と一緒に使えません"));
        }
        if !o.given.kinds {
            o.kinds = Kinds::parse("rect")?;
        } else if !matches!(o.kinds.only(), Some(Kind::Rect | Kind::Ellipse)) {
            return Err(format!("--toss の --shape は rect か ellipse のどちらか 1 つです: {}", o.kinds.label()));
        }
        if !o.given.alpha {
            o.alpha = toss::DEFAULT_ALPHA;
        }
        let cfg = toss::Cfg::from(&o.toss_set)?;
        cfg.check_movies(&o.toss_set, &toss_paths(o, &cfg).map(effect::video::is_video).collect::<Vec<_>>())?;
    }
    if o.song.is_some() {
        if o.song_set.str("music").trim().is_empty() {
            return Err("--song は --song-music 曲 と一緒に使います".into());
        }
        song::Cfg::from(&o.song_set)?;
    }
    // 図形の数: -n も作風の数もなければ動画の既定（作風が数を持たない = 1 枚の絵の既定のまま）
    if !o.given.shapes && o.style.is_none_or(|st| st.n == PLAIN.n) {
        o.shapes = n;
        o.show_shapes = true;
    }
    Ok(())
}

/// 息をする静止画（GDR-ANIM-054）: 描き終えた絵 d を 0 枚目に、境目より後の探索の種だけを替えて描き直し、輪にして書く
pub(super) fn write_breathe(cm: &Common, work: &Work, ly: &Layer, d: &Drawn, mp4: &str, started: std::time::Instant) -> Result<(), String> {
    let (o, s) = (cm.o, &cm.o.breathe_set);
    let count = s.num("count").round() as usize;
    let hold = breathe::hold(s.num("rate"));
    let loops = breathe::loops(s.num("len"), count, hold);
    let at = breathe::boundary(ly.n, s.num("keep"), cm.batch);
    let rate = 30.0 / hold as f64;
    if (rate - s.num("rate")).abs() > 1e-9 {
        say!("--breathe-rate は 30 ÷ 整数 の {} に寄せました（動画が 30 コマ毎秒のため）", num1(rate));
    }
    let scr = movie::Screen::new(work.w, work.h, o.aspect);
    let img = |d: &Drawn| scr.render(&d.canvas.as_ref().expect("描き終えた絵を残している").0);
    let mut imgs = vec![img(d)];
    for i in 1..count {
        let x = Extra { reseed: Some((at, breathe::seed_of(o.seed, i))), keep: true, quiet: true, ..Extra::default() };
        imgs.push(img(&draw_with(cm, work, ly, started, &x)?));
        say!("輪の {}/{count} 枚目（{:.1} 秒）", i + 1, started.elapsed().as_secs_f64());
    }
    if imgs[1..].iter().all(|v| *v == imgs[0]) {
        say!("輪の全部の枚が同じ絵になったので、揺れません（図形を探すのを境目の {at} 枚目までに止めたため。--breathe-keep を小さくしてください）");
    }
    breathe::write(&imgs, hold, loops, scr.fw, scr.fh, movie::open(mp4)).map_err(|e| format!("息の動画: {e}"))?;
    say!("→ {mp4}（息の動画。{count} 枚の輪を {loops} 回・1 秒に {} 枚・{:.1} 秒。はじめの {at} 枚の図形は全部の枚で同じ）", num1(rate), (count * hold * loops) as f64 / 30.0);
    Ok(())
}

/// 彫刻の 2 枚目（真裏の絵。GDR-ANIM-052）
pub(super) struct OrbitBack {
    shapes: Vec<Shape>,
    /// 2 枚目だけを正面から見た絵（8 bit に丸めてある）と、metadata の行
    pub(super) under: Vec<f64>,
    pub(super) meta: String,
}

/// 彫刻の 2 枚目を、1 枚目の縦横比に真ん中で切り抜いて同じ設定で描き、正面から透けて見える絵を作る
pub(super) fn orbit_back(cm: &Common, work: &Work, ly: &Layer, started: std::time::Instant) -> Result<OrbitBack, String> {
    let (o, s) = (cm.o, &cm.o.orbit_set);
    let cfg = orbit::Cfg::from(s)?;
    let to = s.str("to").trim();
    let mut wb = Work { px: raster::fit_to(&bmp::load(to)?, work.w, work.h), ow: work.ow, oh: work.oh, w: work.w, h: work.h, k: work.k, opaque: None, orig: None, hi: None };
    if let Some(st) = o.style {
        prep::apply(&mut wb.px, wb.w, wb.h, st.prep);
    }
    let mut lb = ly.clone();
    let ts = s.str("to-shape").trim();
    if !ts.is_empty() {
        lb.kinds = Kinds::parse(ts)?;
    }
    if s.is_given("to-n") {
        lb.n = s.num("to-n") as usize;
    }
    let d = draw_with(cm, &wb, &lb, started, &Extra { base: Some(cfg.back), keep: true, ..Extra::default() })?;
    say!("真裏の絵 {to}: 図形 {}（重なりで捨てた {}）。評価の中の PSNR {:.2}（{:.1} 秒）", d.count, d.discarded, psnr(d.rmse), started.elapsed().as_secs_f64());
    let under = orbit::under(&d.placed, work.w, work.h, o.alpha, o.seed, cfg);
    let name = std::path::Path::new(to).file_name().map_or(to.to_string(), |f| f.to_string_lossy().into_owned());
    Ok(OrbitBack { shapes: d.placed, under, meta: format!(" orbit-to={name}") })
}

/// 彫刻の動画を書く。d は 2 枚目の透けた絵を下地にして描いた 1 枚目
pub(super) fn write_orbit(cm: &Common, work: &Work, d: &Drawn, b: &OrbitBack, mp4: &str) -> Result<(), String> {
    let o = cm.o;
    let cfg = orbit::Cfg::from(&o.orbit_set)?;
    let sc = orbit::Scene::new(&d.placed, &b.shapes, work.w, work.h, o.alpha, o.seed, cfg);
    let scr = movie::Screen::new(work.w, work.h, o.aspect);
    let frames = orbit::views(&cfg).len();
    say!("彫刻の動画を書きます（図形 {} + {}・{frames} コマ）", d.placed.len(), b.shapes.len());
    orbit::write(&sc, &scr, o.aspect.is_some(), &frame_cfg(o), movie::open(mp4)).map_err(|e| format!("彫刻の動画: {e}"))?;
    say!("→ {mp4}（彫刻の動画。{:.1} 秒）", frames as f64 / 30.0);
    Ok(())
}

/// 投げる動画の絵のファイル（入力から）
fn toss_paths<'a>(o: &'a Opt, cfg: &'a toss::Cfg) -> impl Iterator<Item = &'a str> {
    std::iter::once(o.input.as_str()).chain(cfg.to.iter().map(String::as_str))
}

/// 投げる動画の設定・動画の絵の情報（絵は None）・止まる長さを上限で切った絵と残りの秒
type TossMovies = (toss::Cfg, Vec<Option<platform::VideoInfo>>, Vec<(usize, f64)>);

/// 投げる動画の設定と動画の絵の情報を読む。読めない動画・使い始めの誤りはここで出す（GDR-ANIM-060）
pub(super) fn toss_movies(o: &Opt) -> Result<TossMovies, String> {
    let mut cfg = toss::Cfg::from(&o.toss_set)?;
    let infos: Vec<_> = toss_paths(o, &cfg).map(|p| if effect::video::is_video(p) { platform::video_info(p).map(Some) } else { Ok(None) }).collect::<Result<_, _>>()?;
    let cuts = cfg.set_movies(&o.toss_set, &infos.iter().map(|i| i.as_ref().map(|i| i.dur)).collect::<Vec<_>>())?;
    if o.toss_set.str("video-audio") == "on" {
        // 読めない音は、破片を作る前に知らせる
        let mut any = false;
        for (k, p) in toss_paths(o, &cfg).enumerate() {
            let (Some(i), Some(m)) = (&infos[k], &cfg.movies[k]) else { continue };
            if i.audio {
                platform::audio_read(p, m.start, 0.05, TOSS_AUDIO.rate, TOSS_AUDIO.ch)?;
                any = true;
            }
        }
        if !any {
            return Err("--toss-video-audio on ですが、音のある動画の絵がありません".into());
        }
    }
    Ok((cfg, infos, cuts))
}

/// 投げる動画の音の形式（野火の動画の層の音と同じ。GDR-IO-029）
const TOSS_AUDIO: audio::Fmt = audio::Fmt { rate: 48000, ch: 2 };

/// 投げる動画の音（GDR-IO-029）: 絵ごとの音を絵の時計どおりに置いて足し、最後に 1 度だけ抑える
fn toss_audio(voices: &[(&str, toss::Voice)], frames: usize) -> Result<(audio::Fmt, usize, Vec<f32>), String> {
    let f = TOSS_AUDIO;
    let total = frames * f.rate as usize / 30;
    let mut mix = vec![0f32; total * f.ch];
    for (path, v) in voices {
        let src = platform::audio_read(path, v.start, v.lap.min(v.end - v.begin), f.rate, f.ch)?;
        audio::mix_into(&mut mix, &audio::clock_track(&src, f, v.begin, v.lap, v.looped, total, |t| v.gain(t)));
    }
    audio::limit(&mut mix, f, audio::Limiter::Lookahead { limit: 0.9, look: 0.005, release: 0.2 });
    Ok((f, 192_000, mix))
}

/// 投げる動画（GDR-ANIM-059）: 絵を全部読み、1 組の破片を作り、SVG（入力の絵）と動画を書く
pub(super) fn run_toss(cm: &Common, work: &Work, mp4: &str, ly: &Layer) -> Result<(), String> {
    let o = cm.o;
    let started = std::time::Instant::now();
    let (cfg, infos, cuts) = toss_movies(o)?;
    let paths: Vec<String> = toss_paths(o, &cfg).map(String::from).collect();
    for (k, left) in cuts {
        say!("{} 枚目の動画は残り {left:.1} 秒ですが、止まるのは --toss-video-max の {} 秒までです（--toss-hold でも決められます）", k + 1, o.toss_set.num("video-max"));
    }
    let mut pics = vec![share::Pic { w: work.w, h: work.h, px: work.px.clone(), looks: Vec::new() }];
    for (k, p) in cfg.to.iter().enumerate() {
        // 縦横比のまま、長い辺を評価の大きさに（透明は見ない）
        let img = bmp::Image { opaque: None, ..if let Some(m) = &cfg.movies[k + 1] { video_poster(p, m.start)? } else { bmp::load(p)? } };
        let (w, h, _, px, _) = raster::shrink(&img, cm.size);
        pics.push(share::Pic { w, h, px, looks: Vec::new() });
    }
    // 動画の絵は、使い始めのコマを絵にし、何コマかの細かさで破片を並べる（後のコマと同じ読み方で）
    let clip = |k: usize, (w, h): (usize, usize), tm: effect::video::Timing| {
        infos[k].as_ref().map(|i| {
            let g = effect::video::Geom::new(i, w, h);
            effect::video::Clip::new(Box::new(effect::video::OsSource::new(&paths[k], &g)), g, i.dur, tm)
        })
    };
    let bad = |k: usize, e: String| format!("{}: {e}", paths[k]);
    for (k, p) in pics.iter_mut().enumerate() {
        let Some(m) = &cfg.movies[k] else { continue };
        let Some(mut c) = clip(k, (p.w, p.h), effect::video::Timing { start: m.start, begin: 0.0, looped: false }) else { continue };
        p.looks = cfg.looks(k).into_iter().map(|t| c.frame_at(t).map(|f| f.1)).collect::<Result<_, _>>().map_err(|e| bad(k, e))?;
        p.px = p.looks[0].iter().map(|&v| v as f64).collect();
    }
    if o.show_shapes {
        say!("破片の数は --toss の既定の {} です（-n で変えられます）", toss::DEFAULT_SHAPES);
    }
    let c = share::Cfg { n: ly.n, size: cfg.size, alpha: o.alpha, rect: o.kinds.only() == Some(Kind::Rect), side: cfg.side, mix: cfg.mix, back: cfg.back, seed: o.seed, threads: o.threads };
    let mut v = share::make(&pics, &c);
    // 動画の絵の色は、動画のコマと同じ解き方にそろえる
    for (k, p) in pics.iter().enumerate().filter(|(_, p)| !p.looks.is_empty()) {
        let col = share::Tones::new(&v, k, p.w, p.h, &c).solve(&p.looks[0]);
        v.iter_mut().zip(col).for_each(|(q, x)| q.colors[k] = x.map(f64::from));
    }
    let errs = share::errors(&v, &pics, &c);
    say!("破片 {} で絵 {} 枚。評価の中の PSNR {}（{:.1} 秒）", v.len(), pics.len(), errs.iter().map(|e| format!("{:.2}", psnr(*e))).collect::<Vec<_>>().join(" / "), started.elapsed().as_secs_f64());
    let mut d = Drawn { name: String::new(), depth: 0.0, avg: cfg.back, ground: None, clip: String::new(), shapes: String::new(), count: v.len(), by_kind: [0; 4], discarded: 0, rmse: errs[0], movie: None, quiz: None, palette: String::new(), canvas: None, placed: Vec::new(), start: Vec::new(), film: None };
    for p in &v {
        d.shapes.push_str(&shape_svg_id(&p.shape(0, &c), ""));
    }
    write_file(&o.output, &svg(cm, work, &[(ly, &d)]))?;
    say!("→ {}（入力の絵。動画と同じ破片）", o.output);
    let sizes: Vec<(usize, usize)> = pics.iter().map(|p| (p.w, p.h)).collect();
    drop(pics);
    let mut sc = toss::Scene::new(v, &sizes, c, cfg, o.aspect);
    let view = sc.view(o.aspect);
    let (times, cut) = sc.times(&view);
    let shown = sc.shown(&times);
    for (k, &size) in sizes.iter().enumerate() {
        let Some(mut c) = sc.timing(&times, k).and_then(|tm| clip(k, size, tm)) else { continue };
        let n = sc.load(&times, &shown, k, size, &mut c).map_err(|e| bad(k, e))?;
        say!("{} 枚目の動画: {n} コマの色を決めました（{:.1} 秒）", k + 1, started.elapsed().as_secs_f64());
    }
    // 着地したら見せる元の絵を、画面に映る大きさで読む（GDR-ANIM-062）
    for (k, p) in paths.iter().enumerate().filter(|_| shown.iter().any(|&u| u > 0.0)) {
        let (_, _, w, h) = sc.frame_of(&view, k);
        sc.reals[k] = Some(match sc.timing(&times, k).and_then(|tm| clip(k, (w, h), tm)) {
            Some(c) => toss::Real::movie(c),
            None => toss::Real::Photo(raster::cover(&bmp::Image { opaque: None, ..bmp::load(p)? }, w, h).into_iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect()),
        });
    }
    // 36864 は H.264 の Level 5.1 の、1 コマのマクロブロックの上限（GDR-ANIM-061）
    if view.w.div_ceil(16) * view.h.div_ceil(16) > 36864 {
        say!("画面が {}×{} と大きいので、再生できない機器があります（--toss-long を小さくするか、--aspect 16:9 などで細長くすると避けられます）", view.w, view.h);
    }
    let (_, _, pw, ph) = sc.frame_of(&view, 0);
    say!("1 枚目の絵は {pw}×{ph} で映ります（画面の大きさは --toss-long で変えられます）");
    if cut {
        say!("--toss-arc が小さいので、破片が画面に残ったまま始まります（止まった絵から始めるなら --toss-start rest）");
    }
    say!("投げる動画を書きます（{}×{}・{} コマ）", view.w, view.h, times.len());
    let mut voices = Vec::new();
    if o.toss_set.str("video-audio") == "on" {
        for (k, info) in infos.iter().enumerate() {
            match info {
                Some(i) if !i.audio => say!("{} 枚目の動画には音がありません（その間は無音です）", k + 1),
                Some(_) => voices.extend(sc.voice(&times, k, &o.toss_set).filter(|v| v.volume > 0.0).map(|v| (paths[k].as_str(), v))),
                None => {}
            }
        }
    }
    let sound = (o.toss_set.str("video-audio") == "on").then(|| Box::new(|n| toss_audio(&voices, n)) as movie::AudioFn);
    toss::write(&sc, &view, &times, &shown, &frame_cfg(o), movie::open_with_audio(mp4, sound)).map_err(|e| format!("投げる動画: {e}"))?;
    say!("→ {mp4}（投げる動画。{:.1} 秒。{:.1} 秒かかりました）", times.len() as f64 / 30.0, started.elapsed().as_secs_f64());
    Ok(())
}

/// 読んだ曲（使う所だけ）
pub(super) struct SongSrc {
    pcm: Vec<f32>,
    fmt: audio::Fmt,
    start: f64,
    len: f64,
}

/// 曲の使う所を決めて読む（--song のとき）。音の形式は部品箱の動画の既定と同じ
pub(super) fn song_read(o: &Opt) -> Result<Option<SongSrc>, String> {
    if o.song.is_none() {
        return Ok(None);
    }
    let path = o.song_set.str("music").trim();
    let dur = platform::audio_duration(path).map_err(|e| format!("--song-music: {e}"))?;
    let (start, len) = song::range(&o.song_set, dur)?;
    let (fmt, _, _) = audio::common(&opts::Set::new(audio::AUDIO_PREFIX, audio::AUDIO_SPECS));
    let pcm = platform::audio_read(path, start, len, fmt.rate, fmt.ch).map_err(|e| format!("--song-music: {e}"))?;
    if pcm.is_empty() {
        return Err(format!("--song-music: {path} の {start} 秒からの音を読めません"));
    }
    say!("曲: {path} の {start:.1} 秒から {len:.1} 秒を使います");
    Ok(Some(SongSrc { pcm, fmt, start, len }))
}

/// 曲が描く絵の動画（GDR-ANIM-053）を書く。d は描き終えた絵
pub(super) fn write_song(cm: &Common, work: &Work, d: &Drawn, src: &SongSrc, mp4: &str) -> Result<(), String> {
    let (o, s) = (cm.o, &cm.o.song_set);
    let c = song::Cfg::from(s)?;
    let bands = song::listen(&src.pcm, src.fmt.rate, src.fmt.ch, c.split, c.onset);
    let area: Vec<f64> = d.placed.iter().map(|s| song::area(&s.e)).collect();
    let p = song::plan(&bands, &area, src.len, &c);
    if p.flat {
        say!("曲に音の立ち上がりが無いので、図形を時間に一様に置きます（--song-onset を小さくすると、小さい増え方も拾います）");
    }
    let quiet: Vec<&str> = (0..3).filter(|&k| p.quiet[k]).map(|k| song::BANDS[k]).collect();
    if !quiet.is_empty() {
        say!("{}の立ち上がりがほとんど無いので、その図形は曲全体の音に合わせます（境は --song-split・--song-quiet）", quiet.join("・"));
    }
    let n = [0, 1, 2].map(|k| p.band.iter().filter(|&&b| b == k).count());
    say!("曲の動画を書きます（図形 {}{}・{}{}・{}{}、{} コマ）", song::BANDS[0], n[0], song::BANDS[1], n[1], song::BANDS[2], n[2], p.frames);
    let (cur, mask) = d.canvas.as_ref().expect("描き終えた絵を残している");
    debug_assert_eq!(cur.len(), d.start.len());
    let t = Target { w: work.w, h: work.h, px: Vec::new(), mask: mask.clone(), params: Params { alpha: o.alpha, ..Params::default() }, palette: Vec::new(), digit: None };
    let audio: movie::AudioFn = Box::new(|total| {
        let (fmt, br, lim) = audio::common(&opts::Set::new(audio::AUDIO_PREFIX, audio::AUDIO_SPECS));
        // フェードアウトは使う所の終わりで 0。その後の、完成した絵を見せる間は無音
        let fi = s.num("fade-in");
        let m = audio::Music {
            start: src.start,
            volume: s.num("volume"),
            fade_in: if fi.is_nan() { if src.start > 0.0 { 0.3 } else { 0.0 } } else { fi },
            fade_out: s.num("fade-out"),
            fade_sine: true,
            delay: 0.0,
            looped: false,
            loop_end: None,
            xfade: 0.0,
            xfade_sine: true,
        };
        let n = total * fmt.rate as usize / 30;
        let (mut v, _) = audio::music_track(&src.pcm, fmt, &m, fmt.frames(src.len).min(n));
        v.resize(n * fmt.ch, 0.0);
        audio::limit(&mut v, fmt, lim);
        Ok((fmt, br, v))
    });
    let scr = movie::Screen::new(work.w, work.h, o.aspect);
    song::write(&t, &d.start, &d.placed, &p, &c, &scr, &frame_cfg(o), movie::open_with_audio(mp4, Some(audio))).map_err(|e| format!("曲の動画: {e}"))?;
    say!("→ {mp4}（曲の動画。{:.1} 秒）", p.frames as f64 / 30.0);
    Ok(())
}
