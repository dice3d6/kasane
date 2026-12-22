//! エフェクトの動画の出口（`write_effect`・1280 の写真と描き直し・野火の段の数・動画の層とその音）。`src/cli/video.rs` から移した（GDR-DEV-016）

use super::*;

/// 崩す族の写真を長い辺 1280 で（元の解像度があればそこから。砂・野火）: 幅・高さ・評価の大きさからの倍率・画素
pub(super) fn hi_photo(work: &Work, photo: &[f64]) -> (usize, usize, f64, Vec<f64>) {
    let (w, h) = (work.w, work.h);
    let ks = 1280.0 / w.max(h) as f64;
    let (iw, ih) = (((w as f64 * ks).round() as usize).max(1), ((h as f64 * ks).round() as usize).max(1));
    let (sw, sh, src): (usize, usize, &[f64]) = match &work.hi {
        Some((hw, hh, px)) => (*hw, *hh, &px[..]),
        None => (w, h, photo),
    };
    let img = if (iw, ih) == (sw, sh) { src.to_vec() } else { raster::resample(src, sw, sh, iw, ih) };
    (iw, ih, ks, img)
}

/// 層 k の動画の層（読める動画なら Video・そうでなければ空の Image）。reveal は層が見え始める時刻（GDR-ANIM-036）
pub(super) fn video_layer(o: &Opt, k: usize, path: &str, iw: usize, ih: usize, reveal: f64, need: (f64, f64)) -> Result<effect::video::Layer, String> {
    if !effect::video::is_video(path) {
        return Ok(effect::video::Layer::Still);
    }
    let info = platform::video_info(path)?;
    Ok(effect::video::Feed::video(path, &info, iw, ih, effect::video::Timing::of(&o.video_set, k, reveal), need))
}

/// 動画の層の音（`--effect-video-audio`。GDR-ANIM-036）: none なら None。数は層の 1 つ・follow は燃え継ぐのに合わせて層から層へ。
/// 層の時刻の決め方（start・from・end）は絵と同じ。形式と抑えは曲（GDR-IO-017）と同じ固定の値
/// 差し込む音（GDR-IO-024）があれば足してから、リミッターを 1 度だけ掛ける。どちらもなければ None
pub(super) fn video_audio<'a>(o: &'a Opt, plan: &[(f64, f64)], paths: &[String], burns: &'a [effect::fire_sound::StageBurn], fire: Option<effect::fire_sound::SeCfg>) -> Option<movie::AudioFn<'a>> {
    let mode = o.video_set.str("audio").to_string();
    let se = effect::fire_sound::parse_se(o.fire_set.str("se")).unwrap_or_default();
    if mode == "none" && se.is_empty() {
        return None;
    }
    let (plan, paths) = (plan.to_vec(), paths.to_vec());
    Some(Box::new(move |frames: usize| {
        let fmt = audio::Fmt { rate: 48000, ch: 2 };
        let secs = frames as f64 / effect::FPS;
        let total = fmt.frames(secs);
        let sine = o.video_set.str("audio-curve") == "sine";
        let vols = o.video_set.nums("volume");
        let mut mix = vec![0f32; total * fmt.ch];
        for (j, path) in paths.iter().enumerate().filter(|_| mode != "none") {
            let chosen = mode == "follow" || mode.parse::<usize>().ok() == Some(j);
            if !chosen || !effect::video::is_video(path) {
                continue;
            }
            let info = platform::video_info(path)?;
            if !info.audio {
                continue;
            }
            let tm = effect::video::Timing::of(&o.video_set, j, if j == 0 { 0.0 } else { plan[j - 1].0 });
            let m = audio::Music {
                start: tm.start,
                volume: vols[j.min(vols.len() - 1)],
                fade_in: 0.0,
                fade_out: 0.0,
                fade_sine: sine,
                delay: tm.begin,
                looped: tm.looped,
                loop_end: None,
                xfade: o.video_set.num("audio-xfade"),
                xfade_sine: sine,
            };
            let (st, len) = audio::read_range(&m, info.dur, (secs - tm.begin).max(0.0));
            let src = platform::audio_read(path, st, len, fmt.rate, fmt.ch)?;
            let (mut tr, _) = audio::music_track(&src, fmt, &m, total);
            if mode == "follow" {
                for (k, fr) in tr.chunks_exact_mut(fmt.ch).enumerate() {
                    let w = effect::video::follow_weight(j, k as f64 / fmt.rate as f64, &plan, sine) as f32;
                    fr.iter_mut().for_each(|v| *v *= w);
                }
            }
            audio::mix_into(&mut mix, &tr);
        }
        // 頭と終わりのフェード（書き出し全体に）
        let (fi, fo) = (fmt.frames(o.video_set.num("audio-fade-in")), fmt.frames(o.video_set.num("audio-fade-out")));
        for (k, fr) in mix.chunks_exact_mut(fmt.ch).enumerate() {
            let mut g = 1.0;
            if fi > 0 && k < fi {
                g *= audio::rise(k as f64 / fi as f64, sine);
            }
            let rest = total - k;
            if fo > 0 && rest <= fo {
                g *= audio::rise((rest - 1) as f64 / fo as f64, sine);
            }
            fr.iter_mut().for_each(|v| *v *= g as f32);
        }
        // 差し込む音（フェードは自分の音だけ。足してから抑える）
        if let Some(c) = fire.filter(|_| !se.is_empty()) {
            let mut sounds = Vec::new();
            for f in &se {
                let dur = platform::audio_duration(&f.path)?;
                sounds.push(effect::fire_sound::SeSound { kind: f.kind, gain: f.gain, pcm: platform::audio_read(&f.path, 0.0, dur, fmt.rate, fmt.ch)? });
            }
            audio::mix_into(&mut mix, &effect::fire_sound::place(burns, &sounds, &c, fmt.rate, total));
        }
        audio::limit(&mut mix, fmt, audio::Limiter::Lookahead { limit: 0.9, look: 0.005, release: 0.2 });
        Ok((fmt, 192_000, mix))
    }))
}

/// 野火の段の数（GDR-ANIM-032）: 下の絵の枚数（最後も燃やすなら + 1）。下の絵がなければ 1
pub(super) fn fire_stages(o: &Opt, fp: &effect::FireParams) -> usize {
    if o.effect_under.is_empty() { 1 } else { o.effect_under.len() + fp.burn_last as usize }
}

/// 描いた絵を 1280 の大きさで描き直す（図形を ks 倍。砂・野火）
pub(super) fn drawn_hi(placed: &[Shape], t: &Target, avg: [f64; 3], iw: usize, ih: usize, ks: f64) -> Vec<f64> {
    let tt = fit::Target { w: iw, h: ih, px: Vec::new(), mask: vec![true; iw * ih], params: t.params, palette: Vec::new(), digit: t.digit.clone() };
    let mut full: Vec<f64> = (0..iw * ih * 3).map(|i| avg[i % 3]).collect();
    for s in placed {
        tt.apply_alpha(&mut full, &effect::scaled(s, ks), tt.params.alpha);
    }
    full
}

/// second は組み上がる 2 枚目（図形・写真・地の色。blackhole-move。GDR-ANIM-045）
pub(super) fn write_effect(o: &Opt, mp4: &str, work: &Work, placed: &[Shape], t: &Target, avg: [f64; 3], second: Option<(&[Shape], &[f64], [f64; 3])>) -> Result<(), String> {
    let (w, h, k) = (work.w, work.h, work.k);
    let name = o.effect_type.as_deref().unwrap_or("sakura");
    let inf = effect::info(name).ok_or("--effect-type が分かりません")?;
    let photo0 = || {
        let mut p = work.orig.clone().unwrap_or_else(|| work.px.clone());
        if let Some(op) = &work.opaque {
            for i in (0..w * h).filter(|&i| !op[i]) {
                p[i * 3..i * 3 + 3].copy_from_slice(&[255.0; 3]);
            }
        }
        p
    };
    // 崩す族: 評価の大きさで、描いた図形を全部使う（GDR-ANIM-020）
    if inf.family == effect::Family::Sweep {
        let photo = photo0();
        let opts = effect::Opts { wind: 180.0, amount: 1.0, len: o.effect_len.unwrap_or(effect::hole::default_len(name)), seed: o.seed, dim: 0.0 };
        let (scr, pl, region) = effect::sweep_place(w, h, o.aspect);
        let base = scr.render(&photo);
        // 野火（GDR-ANIM-031）: 写真に 1 点から火が付いて燃え広がり、描いた絵（wildfire）か焼け野原（wildfire-away）が現れる。長い辺 1280 で描く
        if name.starts_with("wildfire") {
            let mut fp = effect::FireParams::from(&o.fire_set);
            let wind = o.effect_wind.unwrap_or(90.0);
            let n = fire_stages(o, &fp);
            let (plan, len) = fp.plan(n, o.effect_len)?;
            let opts = effect::Opts { wind, amount: o.effect_amount.unwrap_or(1.0), len, seed: o.seed, dim: 0.0 };
            let total = opts.frames().1;
            let (iw, ih, ks, img) = hi_photo(work, &photo);
            let (scr, pl, _) = effect::sweep_place(iw, ih, o.aspect);
            // 段ごとの火の付く所: 書いた順（足りない段は最後の値）。書かなければ 下の真ん中 → 左下 → 右下 を回す（GDR-ANIM-032）
            const CYCLE: [(f64, f64); 3] = [(0.5, 0.9), (0.15, 0.85), (0.85, 0.85)];
            let at = |k: usize| match o.effect_ats.len() {
                0 => (CYCLE[k % 3].0 * iw as f64, CYCLE[k % 3].1 * ih as f64),
                m => {
                    let (x, y) = o.effect_ats[k.min(m - 1)];
                    (x * iw as f64 / work.ow as f64, y * ih as f64 / work.oh as f64)
                }
            };
            // 段 k の natural の炎の色: --effect-color の k 番目（足りない段は最後。GDR-ANIM-033）
            let flame = |k: usize| o.effect_color.as_ref().map_or([255.0, 140.0, 40.0], |c| c[k.min(c.len() - 1)]);
            let fronts: Vec<effect::FireFront> = plan.iter().enumerate().map(|(k, &(st, sp))| effect::FireFront::new(iw, ih, at(k), wind, &fp.stage(st, sp), o.seed + k as u64, total)).collect();
            // 燃える音と合図の表のための段の燃え方（GDR-IO-023）
            let stage_ends: Vec<f64> = plan.iter().map(|&(st, sp)| st + sp + fp.end()).collect();
            let burns: Vec<effect::fire_sound::StageBurn> = plan
                .iter()
                .enumerate()
                .map(|(k, &(st, _))| {
                    let fade = (k > 0 && st < stage_ends[k - 1]).then_some(fp.fadein);
                    let spots = fronts[k].ignitions.iter().filter(|g| !g.3).map(|g| g.2).collect();
                    effect::fire_sound::StageBurn::new(&fronts[k].tc, fp.burn, st, stage_ends[k], fade, spots)
                })
                .collect();
            if fp.cues {
                let path = iocheck::sidecar(mp4, ".cues.txt");
                let rows = effect::fire_sound::cues(&burns);
                write_file(&path, &parts::cue_text(&rows, 2))?;
                say!("→ {path}（合図の表。{} 行）", rows.len());
            }
            let mut unused = Vec::new();
            if o.effect_color.is_some() && (0..n).all(|k| fp.clone().nth(k).palette() != "natural") {
                unused.push("--effect-color（natural の段がない）");
            }
            // 絵の色に寄せる: 焼け野原の段・透明では寄せる先がない（GDR-ANIM-033）
            let away_only = name == "wildfire-away" && o.effect_under.is_empty();
            if fp.tint > 0.0 && (o.effect_alpha || away_only) {
                unused.push("--effect-fire-tint");
                fp.tint = 0.0;
            }
            if o.effect_dim.is_some() {
                unused.push("--effect-dim");
            }
            if o.effect_ats.len() > n {
                unused.push("段より多い --effect-at");
            }
            if o.effect_under.is_empty() && o.fire_set.is_given("last") {
                unused.push("--effect-fire-last");
            }
            let se = effect::fire_sound::parse_se(o.fire_set.str("se"))?;
            if se.is_empty() && ["se-volume", "se-follow", "se-xfade", "se-fade-in", "se-fade-out"].iter().any(|k| o.fire_set.is_given(k)) {
                unused.push("差し込む音の値（--effect-fire-se と一緒に）");
            }
            // 最後の段の end は動画の終わりなので鳴らない（GDR-IO-024）
            if se.iter().any(|f| f.kind == "end") && stage_ends.last().is_some_and(|&e| e + 1e-9 >= total) {
                unused.push("--effect-fire-se の最後の段の end（動画の終わり）");
            }
            if n == 1 && o.fire_set.is_given("overlap") {
                unused.push("--effect-fire-overlap（段が 1 つ）");
            }
            let overlapped = plan.windows(2).any(|q| q[1].0 < q[0].0 + q[0].1 + fp.end());
            if !overlapped && o.fire_set.is_given("fadein") {
                unused.push("--effect-fire-fadein（重ねた段がない）");
            }
            if o.effect_alpha {
                if o.fire_set.is_given("ground") {
                    unused.push("--effect-fire-ground");
                }
                let p0 = fp.stage(plan[0].0, plan[0].1);
                let mk = |c: f64| effect::Wildfire::new(&fronts[0], &img, vec![c; iw * ih * 3], scr, &p0, flame(0), wind, opts.amount, o.seed).with_margin([c; 3]);
                // 入力が動画なら、黒と白の 2 本で動画の層を共有する（GDR-ANIM-036）
                let feed = effect::video::Feed::new(vec![video_layer(o, 0, &o.input, iw, ih, 0.0, (0.0, f64::INFINITY))?]);
                let end0 = vec![plan[0].0 + plan[0].1 + fp.end()];
                let (fb, fwh) = (effect::fire::Stages::new(vec![mk(0.0)], end0.clone(), fp.fadein).with_feed(&feed), effect::fire::Stages::new(vec![mk(255.0)], end0, fp.fadein).with_feed(&feed));
                let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
                say!("エフェクト {name}（{}）: {}・透明では wildfire と wildfire-away は同じ{extra}", inf.ja, fb.note());
                effect::write_matte(&pl, &fb, &fwh, &opts, o.threads, movie::open_alpha(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
                say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}・透明。燃え尽きた所は透明・下のものは入れない・重ね方は通常・ProRes 4444。絵は左上 ({}, {}) に {}×{}）", total, scr.fw, scr.fh, scr.ox, scr.oy, iw, ih);
                return Ok(());
            }
            // 層: 入力の写真 → 下に現れる絵（書いた順）→（下の絵がないか、最後も燃やすとき）描いた絵か焼け野原
            let mut layers = vec![img.clone()];
            for u in &o.effect_under {
                // 動画は start 秒のコマを代わりの絵に（動画のコマは Feed から。GDR-ANIM-036）
                let im = if effect::video::is_video(u) { video_poster(u, 0.0)? } else { bmp::load(u)? };
                layers.push(raster::cover(&im, iw, ih));
            }
            if o.effect_under.is_empty() || fp.burn_last {
                layers.push(if name == "wildfire" { drawn_hi(placed, t, avg, iw, ih, ks) } else { (0..iw * ih * 3).map(|i| fp.ground[i % 3]).collect() });
            }
            let stages: Vec<effect::Wildfire> = (0..n)
                .map(|k| {
                    // 最後も燃やす wildfire-away の焼け野原の段は、寄せる先がない
                    let mut pk = fp.stage(plan[k].0, plan[k].1).nth(k);
                    if name == "wildfire-away" && k + 1 == n && (o.effect_under.is_empty() || fp.burn_last) {
                        pk.tint = 0.0;
                    }
                    effect::Wildfire::new(&fronts[k], &layers[k], layers[k + 1].clone(), scr, &pk, flame(k), wind, opts.amount, o.seed + k as u64)
                })
                .collect();
            let ends: Vec<f64> = plan.iter().map(|&(st, sp)| st + sp + fp.end()).collect();
            // 動画の層（GDR-ANIM-036）: 層 k は段 k − 1 の火から（層 0 は頭から）、段 k の終わりまで（最後の層は終わりまで）読む
            let paths: Vec<&String> = std::iter::once(&o.input).chain(&o.effect_under).collect();
            let mut feed_layers = Vec::new();
            for k in 0..layers.len() {
                let from = if k == 0 { 0.0 } else { plan[k - 1].0 };
                let until = if k < n { ends[k] } else { f64::INFINITY };
                feed_layers.push(match paths.get(k) {
                    Some(path) if effect::video::is_video(path) => video_layer(o, k, path, iw, ih, from, (from, until))?,
                    _ => effect::video::Layer::Still,
                });
            }
            let feed = effect::video::Feed::new(feed_layers);
            let fx = effect::fire::Stages::new(stages, ends, fp.fadein).with_feed(&feed);
            for (k, path) in paths.iter().enumerate().filter(|(_, p)| effect::video::is_video(p)) {
                let i = platform::video_info(path)?;
                let tm = effect::video::Timing::of(&o.video_set, k, if k == 0 { 0.0 } else { plan[k - 1].0 });
                say!("  層 {k}: 動画 {}×{}・{:.1} 秒・向き {} 度・{:.1} 秒から・{:.1} 秒に流し始め・{}", i.w, i.h, i.dur, i.rot, tm.start, tm.begin, if tm.looped { "繰り返す" } else { "最後で止める" });
            }
            let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
            say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
            if n > 1 {
                for (k, &(st, sp)) in plan.iter().enumerate() {
                    let (x, y) = at(k);
                    say!("  段 {}: 火 {:.1} 秒・({:.0}, {:.0})・燃え広がる {:.1} 秒・終わり {:.1} 秒", k + 1, st, x / iw as f64 * work.ow as f64, y / ih as f64 * work.oh as f64, sp, st + sp + fp.end());
                }
            }
            let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
            effect::write(&scr.render(&img), &pl, &fx, &opts, o.threads, movie::open_with_audio(mp4, video_audio(o, &plan, &paths, &burns, Some(fp.se_cfg)))).map_err(|e| format!("エフェクト: {e}"))?;
            say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}・{n} 段）", total, scr.fw, scr.fh);
            return Ok(());
        }
        // 砂（GDR-ANIM-023）: 写真が 1 点から砂になって崩れ、描いた絵（sand）か地（sand-away）が現れる。長い辺 1280 で描く
        if name.starts_with("sand") {
            let (sdir, sspd) = o.effect_slide.unwrap_or((180.0, SLIDE_SPEED));
            let opts = effect::Opts { wind: o.effect_wind.unwrap_or(if sspd > 0.0 { sdir } else { 180.0 }), amount: o.effect_amount.unwrap_or(1.0), len: o.effect_len.unwrap_or(15.0), seed: o.seed, dim: 0.0 };
            let (iw, ih, ks, img) = hi_photo(work, &photo);
            let (scr, pl, _) = effect::sweep_place(iw, ih, o.aspect);
            let base = scr.render(&img);
            let g = o.effect_at.map_or((0.5 * iw as f64, 0.5 * ih as f64), |(x, y)| (x * iw as f64 / work.ow as f64, y * ih as f64 / work.oh as f64));
            let under = if name == "sand" {
                drawn_hi(placed, t, avg, iw, ih, ks)
            } else {
                // 地: 既定は暗い地（元の試作の色）。--effect-color で替えられる
                let c = o.effect_color.as_ref().map_or([15.0, 17.0, 21.0], |c| c[0]);
                (0..iw * ih * 3).map(|i| c[i % 3]).collect()
            };
            let glow = (name == "sand").then(|| o.effect_color.as_ref().map_or([255.0, 150.0, 60.0], |c| c[0]));
            let slide = (sdir, sspd * iw as f64);
            let mut unused = Vec::new();
            if o.effect_dim.is_some() {
                unused.push("--effect-dim");
            }
            // 透明（GDR-ANIM-024）: 下のものを黒と白にした 2 つの砂の差から透明を求める（下のものは入れない）
            if o.effect_alpha {
                if name == "sand-away" && o.effect_color.is_some() {
                    unused.push("--effect-color");
                }
                let mk = |c: f64| effect::Sand::new(&img, vec![c; iw * ih * 3], iw, ih, scr, g, glow, slide, &opts).with_margin([c; 3]);
                let (fb, fwh) = (mk(0.0), mk(255.0));
                let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
                say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fb.note());
                effect::write_matte(&pl, &fb, &fwh, &opts, o.threads, movie::open_alpha(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
                say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}・透明。崩れた所は透明・下のものは入れない・ProRes 4444。絵は左上 ({}, {}) に {}×{}）", opts.frames().1, scr.fw, scr.fh, scr.ox, scr.oy, iw, ih);
                if sspd > 0.0 {
                    say!("  絵が流れるので、編集ソフトで下に置いた絵とは崩れた後の位置がずれます（同じ絵にするなら --effect-slide none）");
                }
                return Ok(());
            }
            let fx = effect::Sand::new(&img, under, iw, ih, scr, g, glow, slide, &opts);
            let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
            say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
            effect::write(&base, &pl, &fx, &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
            say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}）", opts.frames().1, scr.fw, scr.fh);
            return Ok(());
        }
        if placed.is_empty() {
            say!("エフェクト: {}で動かす図形がないので、動画は書きません", if name.starts_with("blackhole") { "黒い穴" } else { "竜巻" });
            return Ok(());
        }
        // 黒い穴（GDR-ANIM-041）: 穴の中心は既定で絵の真ん中。blackhole-move（GDR-ANIM-043）は書いた順に 吸い込む穴・組み上げる穴
        //（既定は横 30%・縦 50% と、それを左右に返した所）
        if name.starts_with("blackhole") {
            let ats: Vec<(f64, f64)> = o.effect_ats.iter().map(|&(x, y)| (x * k, y * k)).collect();
            let mvg = name == "blackhole-move";
            let g = ats.first().copied().unwrap_or(if mvg { (0.3 * w as f64, 0.5 * h as f64) } else { (0.5 * w as f64, 0.5 * h as f64) });
            let mut fx = effect::BlackHole::with_move(name, t, placed, &photo, avg, scr, g, ats.get(1).copied(), &opts, effect::HoleParams::from(&o.hole_set));
            if let Some((sb, pb, ab)) = second {
                fx = fx.with_second(sb, pb, ab, o.seed);
            }
            let mut unused = Vec::new();
            for (given, n) in [
                (o.effect_wind.is_some(), "--effect-wind"),
                (o.effect_amount.is_some(), "--effect-amount"),
                (o.effect_dim.is_some(), "--effect-dim"),
                (mvg && o.hole_set.is_given("close"), "--effect-hole-close"),
                (mvg && o.hole_set.is_given("hold"), "--effect-hole-hold"),
                (mvg && o.hole_set.str("flow") == "overlap" && o.hole_set.is_given("move"), "--effect-hole-move（overlap では穴がずっと動く。sequential で使う）"),
            ] {
                if given {
                    unused.push(n);
                }
            }
            let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
            say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
            effect::write(&base, &pl, &fx, &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
            say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}）", opts.frames().1, scr.fw, scr.fh);
            return Ok(());
        }
        let g = o.effect_at.map_or((0.5 * w as f64, 0.95 * h as f64), |(x, y)| (x * k, y * k));
        let c = effect::Ctx { name, seeds: &[], pl, o: opts.clone(), region, colors: vec![], base: &base, at: None };
        let fx = effect::Sweep::new(&c, t, placed, &photo, avg, scr, g, &opts);
        let mut unused = Vec::new();
        if o.effect_wind.is_some() {
            unused.push("--effect-wind");
        }
        if o.effect_amount.is_some() {
            unused.push("--effect-amount");
        }
        if o.effect_dim.is_some() {
            unused.push("--effect-dim");
        }
        let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
        say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
        effect::write(&base, &pl, &fx, &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
        say!("→ {mp4}（エフェクト {name}。{:.1} 秒・{}×{}）", opts.frames().1, scr.fw, scr.fh);
        return Ok(());
    }
    let area = o.effect_region.as_ref().map(|p| mask::Area::read(p, work.ow, work.oh)).transpose()?;
    // そよぐ（GDR-ANIM-027）と色の動き（GDR-ANIM-047）: 描いた絵を長い辺 1280 で毎コマ描き直し、指定の色の図形（と近くの図形）を動かす
    if name == "sway" || name == "motion" {
        let opts = effect::Opts { wind: o.effect_wind.unwrap_or(180.0), amount: o.effect_amount.unwrap_or(1.0), len: o.effect_len.unwrap_or(15.0), seed: o.seed, dim: 0.0 };
        let ks = 1280.0 / w.max(h) as f64;
        let (iw, ih) = (((w as f64 * ks).round() as usize).max(1), ((h as f64 * ks).round() as usize).max(1));
        let (scr, pl, _) = effect::sweep_place(iw, ih, o.aspect);
        let region = area.as_ref().map(|a| effect::Region::new(&pl, |x, y| a.contains(x * work.ow as f64 / iw as f64, y * work.oh as f64 / ih as f64)));
        let big: Vec<_> = placed.iter().map(|s| effect::scaled(s, ks)).collect();
        // 組ごとの範囲（GDR-ANIM-027）
        let regions_of = |files: Vec<&Vec<String>>| {
            files
                .into_iter()
                .map(|fs| -> Result<Option<effect::Region>, String> {
                    if fs.is_empty() {
                        return Ok(None);
                    }
                    let areas = fs.iter().map(|p| mask::Area::read(p, work.ow, work.oh)).collect::<Result<Vec<_>, _>>()?;
                    Ok(Some(effect::Region::new(&pl, |x, y| areas.iter().any(|a| a.contains(x * work.ow as f64 / iw as f64, y * work.oh as f64 / ih as f64)))))
                })
                .collect::<Result<Vec<_>, _>>()
        };
        let mut base = vec![0u8; scr.fw * scr.fh * 3];
        let (fx, picks, boxes, what): (Box<dyn effect::Fx>, Vec<effect::choose::Pick>, Vec<[f64; 4]>, &str) = if name == "sway" {
            let groups = match &o.effect_color {
                Some(cs) => vec![effect::SwayGroup::of(cs.clone())],
                None => o.effect_sway.clone(),
            };
            let regions = regions_of(groups.iter().map(|g| &g.region).collect())?;
            let fx = effect::Sway::new(t, &big, avg, scr, groups, region.as_ref(), &regions, &opts);
            let chosen = fx.chosen();
            if chosen.iter().all(|&c| c == 0) && o.effect_pick.is_none() {
                say!("エフェクト: そよがせる色の図形がないので、動画は書きません（--effect-sway の色・tol・region を見直してください）");
                return Ok(());
            }
            for (i, _) in chosen.iter().enumerate().filter(|(_, c)| **c == 0) {
                say!("エフェクト: 組 {} の色の図形がありません（その組はそよぎません）", i + 1);
            }
            let unused = if o.effect_dim.is_some() { vec!["--effect-dim"] } else { vec![] };
            say!("エフェクト {name}（{}）: {}{}", inf.ja, fx.note(), if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) });
            for line in fx.groups_note() {
                say!("  {line}");
            }
            let picks = fx.picks().to_vec();
            (Box::new(fx), picks, Vec::new(), "そよがせる")
        } else {
            let mut groups = match &o.effect_color {
                Some(cs) => vec![effect::MotionGroup::of(cs.clone(), effect::motion::Move::Spin)],
                None => o.effect_motion.clone(),
            };
            for g in &mut groups {
                g.clip_boxes(work.ow as f64, work.oh as f64)?;
            }
            let kb = iw as f64 / work.ow as f64;
            let groups: Vec<_> = groups.iter().map(|g| g.scaled(kb)).collect();
            let boxes = groups.iter().flat_map(|g| g.boxes.clone()).collect();
            let regions = regions_of(groups.iter().map(|g| &g.region).collect())?;
            let fx = effect::Motion::new(t, &big, avg, scr, groups, region.as_ref(), &regions, &opts);
            let chosen = fx.chosen();
            if chosen.iter().all(|&c| c == 0) && o.effect_pick.is_none() {
                say!("エフェクト: 動かす色の図形がないので、動画は書きません（--effect-motion の色・tol・soft・big・region・box を見直してください）");
                return Ok(());
            }
            for (i, _) in chosen.iter().enumerate().filter(|(_, c)| **c == 0) {
                say!("エフェクト: 組 {} の色の図形がありません（その組は動きません）", i + 1);
            }
            let mut unused = Vec::new();
            for (given, n) in [(o.effect_wind.is_some(), "--effect-wind"), (o.effect_dim.is_some(), "--effect-dim"), (o.effect_amount.is_some() && fx.amount_unused(), "--effect-amount（spin・turn には効かない）")] {
                if given {
                    unused.push(n);
                }
            }
            say!("エフェクト {name}（{}）: {}{}", inf.ja, fx.note(), if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) });
            for line in fx.groups_note() {
                say!("  {line}");
            }
            let picks = fx.picks().to_vec();
            (Box::new(fx), picks, boxes, "動かす")
        };
        // 選ぶ図形を確かめる SVG だけを書く（GDR-ANIM-048）
        if let Some(p) = &o.effect_pick {
            std::fs::write(p, pick_svg(t, &big, &picks, &boxes, avg, iw, ih)).map_err(|e| format!("--effect-pick を書けません: {p}: {e}"))?;
            say!("→ {p}（{what}図形の確かめの SVG。動画は書きません）");
            return Ok(());
        }
        fx.draw(&mut base, 0.0);
        if o.effect_alpha {
            // 描く所（範囲 かつ 入力の不透明な所）の外を透明に（GDR-ANIM-057）。不透明は元の解像度から作り直す
            let (mask, all) = draw_mask(o, work, iw, ih)?;
            let wt = crate::camera::weights(&mask, iw, ih);
            effect::write_masked(&base, &pl, fx.as_ref(), &opts, o.threads, &wt, movie::open_alpha(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
            say!("→ {mp4}（エフェクト {name}。{:.1} 秒のループ・{}×{}・透明。描く所の外は透明・ProRes 4444。絵は左上 ({}, {}) に {}×{}）", opts.frames().1, scr.fw, scr.fh, scr.ox, scr.oy, iw, ih);
            if all && o.aspect.is_none() {
                say!("  入力に透明な所も範囲もないので、描く所は全部が不透明です");
            }
            return Ok(());
        }
        effect::write(&base, &pl, fx.as_ref(), &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
        say!("→ {mp4}（エフェクト {name}。{:.1} 秒のループ・{}×{}）", opts.frames().1, scr.fw, scr.fh);
        return Ok(());
    }
    // 散る族と竜巻は種を選ぶ（GDR-ANIM-017・018）
    let seeds = if inf.family == effect::Family::Scatter {
        effect::pick(placed, |x, y| area.as_ref().is_none_or(|a| a.contains(x / k, y / k)), o.effect_color.as_deref(), effect::seed_rule(name), w.max(h) as f64, o.seed)
    } else {
        Vec::new()
    };
    let cond = match &o.effect_color {
        Some(cs) => format!("色 {}（差 {} 以内）", palette::label(cs), effect::COLOR_DIST),
        None => format!("{name} の色"),
    };
    if inf.family == effect::Family::Scatter && seeds.is_empty() && name != "embers" {
        say!("エフェクト: 写しにする図形がないので、動画は書きません（{cond}。--effect-region・--effect-color を見直してください）");
        return Ok(());
    }
    // 背景: 元の写真（下ごしらえの前。透明な所は白）。元の解像度があればそこから
    let photo = photo0();
    let (sw, sh, src): (usize, usize, &[f64]) = match &work.hi {
        Some((hw, hh, px)) => (*hw, *hh, &px[..]),
        None => (w, h, &photo[..]),
    };
    let long = |iw: usize, ih: usize| {
        let s = movie::Screen::new(iw, ih, o.aspect);
        s.fw.max(s.fh)
    };
    let mut f = (1920.0 / long(sw, sh) as f64).min(1.0);
    let (iw, ih) = loop {
        let (iw, ih) = (((sw as f64 * f).round() as usize).max(1), ((sh as f64 * f).round() as usize).max(1));
        if long(iw, ih) <= 1920 || f < 0.01 {
            break (iw, ih);
        }
        f *= 0.995;
    };
    let img = if (iw, ih) == (sw, sh) { src.to_vec() } else { raster::resample(src, sw, sh, iw, ih) };
    let scr = movie::Screen::new(iw, ih, o.aspect);
    let mut base = scr.render(&img);
    let opts = effect::Opts { wind: o.effect_wind.unwrap_or(inf.wind.unwrap_or(180.0)), amount: o.effect_amount.unwrap_or(1.0), len: o.effect_len.unwrap_or(15.0), seed: o.seed, dim: o.effect_dim.unwrap_or(0.0) };
    effect::dim(&mut base, opts.dim);
    let pl = effect::Place { ox: scr.ox as f64, oy: scr.oy as f64, scale: iw as f64 / w as f64, fw: scr.fw, fh: scr.fh, iw, ih };
    let region = match &area {
        Some(a) => effect::Region::new(&pl, |x, y| a.contains(x * work.ow as f64 / iw as f64, y * work.oh as f64 / ih as f64)),
        None => effect::Region::rect(&pl, inf.rect),
    };
    // 色: 指定・写真から（紙吹雪・蝶）・種類の既定（GDR-ANIM-018）
    let colors = match &o.effect_color {
        Some(cs) => cs.clone(),
        None if matches!(name, "confetti" | "butterflies") => effect::photo_palette(&photo, work.opaque.as_deref(), &effect::default_colors(name)),
        None => effect::default_colors(name),
    };
    let at = o.effect_at.map(|(x, y)| (pl.ox + x * iw as f64 / work.ow as f64, pl.oy + y * ih as f64 / work.oh as f64));
    // 絵が流れる（花びらの組。GDR-ANIM-026）: ループがつながるよう速さを丸める
    let vel = match o.effect_slide {
        Some((d, sp)) if sp > 0.0 => effect::loop_slide(d, sp * iw as f64, iw, ih, opts.frames().1),
        _ => (0.0, 0.0),
    };
    // 枚数で指定（GDR-ANIM-025）: 倍率 1 で数えた同時の枚数から倍率を決め、丸めのずれを 1 度直す
    let mut opts = opts;
    if let Some(nc) = o.effect_count {
        // 作って数え、合うまで倍率を直す（2% 以内か 12 回まで）。0 枚なら倍率を 4 倍にして作り直す。倍率は 0.1〜5 の外でもよい
        let mut best = (f64::INFINITY, opts.amount);
        for _ in 0..12 {
            let c = effect::on_screen(&effect::Ctx { name, seeds: &seeds, pl, o: opts.clone(), region: region.clone(), colors: colors.clone(), base: &base, at }, vel);
            if c <= 0.0 {
                opts.amount *= 4.0;
                continue;
            }
            let err = (c - nc as f64).abs() / nc as f64;
            if err < best.0 {
                best = (err, opts.amount);
            }
            if err <= 0.02 {
                break;
            }
            opts.amount *= nc as f64 / c;
        }
        opts.amount = best.1;
    }
    let ctx = effect::Ctx { name, seeds: &seeds, pl, o: opts.clone(), region, colors: colors.clone(), base: &base, at };
    let fx = if vel != (0.0, 0.0) { effect::build_slide(&ctx, vel) } else { effect::build(&ctx) };
    let mut unused = Vec::new();
    if o.effect_wind.is_some() && inf.wind.is_none() {
        unused.push("--effect-wind");
    }
    if o.effect_amount.is_some() && !inf.amount {
        unused.push("--effect-amount");
    }
    let extra = if unused.is_empty() { String::new() } else { format!("・使わない指定: {}", unused.join("・")) };
    let cols = if matches!(name, "confetti" | "butterflies") && o.effect_color.is_none() { format!("・写真から取った色 {}", palette::label(&colors)) } else { String::new() };
    let picked = if inf.family == effect::Family::Scatter { format!("（{cond}）") } else { String::new() };
    let mut cnt = o.effect_count.map_or(String::new(), |n| format!("（--effect-count {n}。倍率 {:.3}）", opts.amount));
    if vel != (0.0, 0.0) {
        let (sp, dir) = (vel.0.hypot(vel.1), (vel.1).atan2(-vel.0).to_degrees().rem_euclid(360.0));
        cnt += &format!("・絵が流れる（ループがつながるよう {:.0} 度・絵の幅の {:.3}/秒 に丸めた）", dir, sp / iw as f64);
    }
    say!("エフェクト {name}（{}）: {}{cnt}{picked}{cols}{extra}", inf.ja, fx.note());
    if o.effect_alpha {
        effect::write_alpha(&pl, fx.as_ref(), &opts, o.threads, movie::open_alpha(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
        say!("→ {mp4}（エフェクト {name}。{:.1} 秒のループ・{}×{}・透明。写真なし・ProRes 4444。絵は左上 ({}, {}) に {}×{}）", opts.frames().1, scr.fw, scr.fh, scr.ox, scr.oy, iw, ih);
    } else {
        effect::write(&base, &pl, fx.as_ref(), &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
        say!("→ {mp4}（エフェクト {name}。{:.1} 秒のループ・{}×{}）", opts.frames().1, scr.fw, scr.fh);
    }
    Ok(())
}

/// 選ぶ図形を確かめる SVG（GDR-ANIM-048）: 描く大きさ（iw×ih）の図形を描いた順に。選んだ図形は元の色・重みが 1 未満は半ば・ほかと地は薄い灰色。
/// 組の四角は枠の線で
fn pick_svg(t: &Target, shapes: &[Shape], picks: &[effect::choose::Pick], boxes: &[[f64; 4]], avg: [f64; 3], iw: usize, ih: usize) -> String {
    let faded = |c: [f64; 3]| {
        let g = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        [g + 0.7 * (255.0 - g); 3]
    };
    let id = t.digit.as_ref().map_or("k", |dg| dg.glyphs.id());
    let mut body = String::new();
    for (s, p) in shapes.iter().zip(picks) {
        let f = faded(s.color);
        let w = p.wt.clamp(0.0, 1.0);
        let c = [0, 1, 2].map(|k| f[k] + w * (s.color[k] - f[k]));
        body.push_str(&svg::shape_svg_id(&Shape { color: c, ..*s }, id));
    }
    let mut defs = String::new();
    if let Some(dg) = &t.digit {
        for d in 0..dg.glyphs.g.len() {
            if body.contains(&format!("\"#{id}{d}\"")) {
                defs.push_str(&format!(r#"<path id="{id}{d}" d="{}"/>"#, dg.glyphs.path(d)));
            }
        }
    }
    let frames: String = boxes
        .iter()
        .map(|b| format!(r##"<rect x="{}" y="{}" width="{}" height="{}" fill="none" stroke="#e0218a" stroke-width="2" stroke-dasharray="8 5"/>"##, svg::num1(b[0]), svg::num1(b[1]), svg::num1(b[2] - b[0]), svg::num1(b[3] - b[1])))
        .collect();
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {iw} {ih}" width="{iw}" height="{ih}"><desc>kasane --effect-pick（選ぶ図形の確かめ。色は替えてある）</desc>{}<rect width="{iw}" height="{ih}" fill="{}"/><g fill-opacity="{}">{body}</g>{frames}</svg>
"#,
        if defs.is_empty() { String::new() } else { format!("<defs>{defs}</defs>") },
        svg::rgb(faded(avg)),
        t.params.alpha
    )
}

/// 描く所（範囲 かつ 入力の不透明な所）を iw×ih で作り直す（GDR-ANIM-057）。入力の不透明は元の解像度のもの（α ≥ 128）。
/// 2 つ目は、全部が描く所か
fn draw_mask(o: &Opt, work: &Work, iw: usize, ih: usize) -> Result<(Vec<bool>, bool), String> {
    let region = o.region.as_ref().map(|p| mask::Area::read(p, work.ow, work.oh)).transpose()?;
    let src = if work.opaque.is_some() { Some(bmp::load(&o.input)?) } else { None };
    let mut m = vec![true; iw * ih];
    for y in 0..ih {
        for x in 0..iw {
            let (fx, fy) = ((x as f64 + 0.5) * work.ow as f64 / iw as f64, (y as f64 + 0.5) * work.oh as f64 / ih as f64);
            let mut inside = region.as_ref().is_none_or(|a| a.contains(fx, fy));
            if let Some(op) = src.as_ref().and_then(|s| s.opaque.as_ref()) {
                let (sx, sy) = ((fx as usize).min(work.ow - 1), (fy as usize).min(work.oh - 1));
                inside &= op[sy * work.ow + sx];
            }
            m[y * iw + x] = inside;
        }
    }
    let all = m.iter().all(|&b| b);
    Ok((m, all))
}
