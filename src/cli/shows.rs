//! 描いてから動画にする出口（息 `--breathe`。GDR-ANIM-054）: 引数の検査と、描き直して動画のモジュールに渡す流れ

use super::*;

/// 指定した出口（名前・書き先・図形の数の既定）。検査を通った後は 1 つだけ
pub(super) fn show(o: &Opt) -> Option<(&'static str, &str, usize)> {
    shows(o).into_iter().next()
}

fn shows(o: &Opt) -> Vec<(&'static str, &str, usize)> {
    [("--breathe", &o.breathe, breathe::DEFAULT_SHAPES)].into_iter().filter_map(|(k, p, n)| p.as_deref().map(|p| (k, p, n))).collect()
}

/// 検査: 親のオプション・一緒に使えないもの・図形の数の既定
pub(super) fn check_shows(o: &mut Opt) -> Result<(), String> {
    if let Some(g) = o.breathe_set.given()
        && o.breathe.is_none()
    {
        return Err(format!("{g} は --breathe と一緒に使います"));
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
    let count = o.breathe_set.num("count");
    if count.fract() != 0.0 {
        return Err(format!("--breathe-count は整数です: {count}"));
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
        let x = Extra { reseed: Some((at, breathe::seed_of(o.seed, i))), keep: true, quiet: true };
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
