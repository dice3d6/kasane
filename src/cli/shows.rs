//! 描いてから動画にする出口（彫刻 `--orbit`・息 `--breathe`。GDR-ANIM-052・054）: 引数の検査と、描き直して動画のモジュールに渡す流れ

use super::*;

/// 指定した出口（名前・書き先・図形の数の既定）。検査を通った後は 1 つだけ
pub(super) fn show(o: &Opt) -> Option<(&'static str, &str, usize)> {
    shows(o).into_iter().next()
}

fn shows(o: &Opt) -> Vec<(&'static str, &str, usize)> {
    [("--orbit", &o.orbit, orbit::DEFAULT_SHAPES), ("--breathe", &o.breathe, breathe::DEFAULT_SHAPES)].into_iter().filter_map(|(k, p, n)| p.as_deref().map(|p| (k, p, n))).collect()
}

/// 検査: 親のオプション・一緒に使えないもの・図形の数の既定
pub(super) fn check_shows(o: &mut Opt) -> Result<(), String> {
    for (set, on, k) in [(&o.orbit_set, o.orbit.is_some(), "--orbit"), (&o.breathe_set, o.breathe.is_some(), "--breathe")] {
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
