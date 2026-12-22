//! 動画の出口（動画を図形で描く・部品箱の音とジングル・下地のコマ・動画の 1 コマを絵に）。`src/cli.rs` から移した（GDR-DEV-007）。エフェクトの動画は `effects.rs`（GDR-DEV-016）

use super::*;

/// ジングルで鳴らすファイル（場所ごとに、この動画で選ぶ 1 本。GDR-IO-019）
pub(super) fn jingle_choice(o: &Opt) -> Result<[Option<audio::SeFile>; 5], String> {
    let c = audio::JingleCfg::from(&o.jingle_set)?;
    Ok(std::array::from_fn(|p| o.jingle.as_ref().and_then(|j| (!j[p].is_empty()).then(|| j[p][c.choose(j[p].len(), p)].clone()))))
}

/// ジングルの鳴り始め（秒）。end は除く（合図の時刻。open は 0）
pub(super) fn jingle_start(p: usize, q: &[parts::Cue]) -> Option<f64> {
    let kind = match p {
        0 => return Some(0.0),
        1 => parts::CueKind::Charge,
        2 => parts::CueKind::Reveal,
        3 => parts::CueKind::Finale,
        _ => return None,
    };
    q.iter().find(|c| c.kind == kind).map(|c| c.t)
}

/// 完成形に足す秒（--parts-jingle-extend。鳴り終わりがいちばん遅いジングルが動画の終わりを越える分。コマに切り上げ・上限まで）
pub(super) fn jingle_extra(o: &Opt, q: &[parts::Cue], len0: f64) -> Result<f64, String> {
    if o.jingle.is_none() {
        return Ok(0.0);
    }
    let ch = jingle_choice(o)?;
    let mut latest = 0.0f64;
    for p in 0..4 {
        if let (Some(f), Some(t)) = (&ch[p], jingle_start(p, q)) {
            latest = latest.max(t + crate::platform::audio_duration(&f.path)?);
        }
    }
    let over = latest - len0;
    if over <= 1e-9 {
        return Ok(0.0);
    }
    if !o.jingle_extend {
        say!("ジングルが動画の終わりより {over:.1} 秒長いので、終わりで絞って切ります（--parts-jingle-extend で完成形を延ばせます）");
        return Ok(0.0);
    }
    let max = audio::JingleCfg::from(&o.jingle_set)?.extend_max;
    if over > max {
        say!("ジングルが動画の終わりより {over:.1} 秒長いので、完成形を上限の {max} 秒だけ延ばし、残りは絞って切ります（--parts-jingle-extend-max）");
    }
    Ok((over.min(max) * 30.0).ceil() / 30.0)
}

/// 図形 1 つの音の材料（GDR-IO-020）: 形と細長さ・面積の割合（はみ出す分も含む）・色・中心の横の位置
pub(super) fn synth_tap(s: &Shape, w: usize, h: usize) -> synth::Tap {
    let asp = |e: &fit::Ellipse| e.rx.max(e.ry) / e.rx.min(e.ry).max(1e-9);
    let form = match &s.e {
        Geom::Ellipse(e) => synth::Form::Ellipse(asp(e)),
        Geom::Rect(e) => synth::Form::Rect(asp(e)),
        Geom::Tri(_) => synth::Form::Tri,
        Geom::Glyph { e, .. } => synth::Form::Rect(asp(e)),
    };
    synth::Tap { form, area_pct: parts::area(&parts::polygon(&s.e)) / (w * h) as f64 * 100.0, color: s.color, x: s.e.center().0 / w as f64 }
}

/// 部品箱の動画に入れる音を作る関数（コマの数を受け取る）。曲（GDR-IO-017）と効果音（GDR-IO-018）を足して、最後に 1 度だけ抑える
pub(super) fn audio_fn<'a>(o: &'a Opt, q: &'a [parts::Cue], shapes: &'a [Shape], w: usize, h: usize) -> Option<movie::AudioFn<'a>> {
    if o.music.is_none() && o.se.is_none() && o.jingle.is_none() {
        return None;
    }
    let m = audio::music(&o.music_set, o.music_loop);
    let (fmt, br, lim) = audio::common(&o.audio_set);
    Some(Box::new(move |total: usize| {
        let n = total * fmt.rate as usize / 30;
        let len = n as f64 / fmt.rate as f64;
        let mut music = None;
        if let Some(path) = &o.music {
            let dur = crate::platform::audio_duration(path)?;
            let play = len - m.delay;
            if play <= 0.0 {
                eprintln!("--parts-music-delay {} は動画の長さ {len:.1} 秒より後なので、曲は鳴りません", m.delay);
            }
            let (st, ln) = audio::read_range(&m, dur, play.max(0.0));
            let src = if ln > 0.0 { crate::platform::audio_read(path, st, ln, fmt.rate, fmt.ch)? } else { Vec::new() };
            let (buf, short) = audio::music_track(&src, fmt, &m, n);
            if short {
                eprintln!("曲（{dur:.1} 秒）が動画より先に終わります。その後は無音です（繰り返すなら --parts-music-loop）");
            }
            music = Some(buf);
        }
        let mut out = vec![0.0f32; n * fmt.ch];
        // 曲に掛ける大きさ（効果音とジングルの下げを、小さいほうで合わせる）
        let mut duck_all = vec![1.0f32; n];
        if let Some(se) = &o.se {
            let cfg = audio::SeCfg::from(&o.se_set)?;
            let mut files: [Vec<(Vec<f32>, f64)>; 6] = Default::default();
            for (k, list) in se.iter().enumerate() {
                if audio::is_none(list) {
                    continue;
                }
                if audio::is_synth(list) {
                    // reveal・finale はジャジャーン（GDR-IO-021）、land・big は合図ごとに図形から作る（GDR-IO-020）
                    let pcm = if k >= 4 {
                        synth::fanfare(&synth::FanfareCfg::from(&o.fanfare_set)?, fmt.rate, fmt.ch)
                    } else if k == 2 {
                        synth::whoosh(&synth::WhooshCfg::from(&o.whoosh_set), fmt.rate, fmt.ch)
                    } else if k == 3 {
                        // ドラムロール: 長さは既定で合図 charge から reveal まで（答えの瞬間に鳴り終わる）
                        let dc = synth::DrumrollCfg::from(&o.drumroll_set);
                        let at = |kind: parts::CueKind| q.iter().find(|c| c.kind == kind).map(|c| c.t);
                        let len = dc.len.or_else(|| Some(at(parts::CueKind::Reveal)? - at(parts::CueKind::Charge)?)).filter(|l| *l > 0.05).unwrap_or(1.7);
                        synth::drumroll(&dc, len, fmt.rate, fmt.ch)
                    } else {
                        Vec::new()
                    };
                    files[k].push((pcm, list[0].gain));
                    continue;
                }
                for f in list {
                    let d = crate::platform::audio_duration(&f.path)?;
                    files[k].push((crate::platform::audio_read(&f.path, 0.0, d, fmt.rate, fmt.ch)?, f.gain));
                }
            }
            let cq: Vec<audio::CueAt> = q.iter().map(|c| audio::CueAt { at: fmt.frames(c.t), kind: c.kind as usize, strength: c.strength }).collect();
            // はまる音を図形から作る（GDR-IO-020）: synth の種類（big を書かず land が synth なら big も）の合図ごとに
            let syn_kind = |k: usize| audio::is_synth(&se[k]) || (k == 1 && se[1].is_empty() && audio::is_synth(&se[0]));
            // big=none は land の音でも鳴らさない（音無し。GDR-IO-021）
            let cq: Vec<audio::CueAt> = cq.into_iter().filter(|c| !(c.kind == 1 && audio::is_none(&se[1]))).collect();
            let q: Vec<parts::Cue> = q.iter().filter(|c| !(c.kind as usize == 1 && audio::is_none(&se[1]))).cloned().collect();
            let mut voices: Vec<Option<Vec<f32>>> = vec![None; q.len()];
            if syn_kind(0) || syn_kind(1) {
                let sc = synth::SynthCfg::from(&o.synth_set)?;
                let (mut lo, mut hi, mut folded, mut made) = (f64::MAX, 0.0f64, 0, 0);
                for (i, c) in q.iter().enumerate() {
                    if let Some(si) = c.shape
                        && (c.kind as usize) <= 1
                        && syn_kind(c.kind as usize)
                    {
                        let t = synth_tap(&shapes[si], w, h);
                        let (f0, fo) = synth::pitch(&t, &sc);
                        lo = lo.min(f0);
                        hi = hi.max(f0);
                        folded += fo as usize;
                        made += 1;
                        voices[i] = Some(synth::voice(&t, &sc, c.kind as usize, fmt.rate, fmt.ch));
                    }
                }
                say!("はまる音を図形から {made} 個作りました（基音 {lo:.0}〜{hi:.0} Hz・範囲へ折り返した {folded} 個。GDR-IO-020）");
            }
            let (se_buf, duck) = audio::render_se(&cq, &files, &voices, &cfg, fmt, n);
            audio::min_into(&mut duck_all, &duck);
            audio::mix_into(&mut out, &se_buf);
        }
        if o.jingle.is_some() {
            let cfg = audio::JingleCfg::from(&o.jingle_set)?;
            let ch = jingle_choice(o)?;
            let mut js: [Option<(usize, Vec<f32>, f64)>; 5] = Default::default();
            for p in 0..5 {
                let Some(f) = &ch[p] else { continue };
                let d = crate::platform::audio_duration(&f.path)?;
                let pcm = crate::platform::audio_read(&f.path, 0.0, d, fmt.rate, fmt.ch)?;
                // end は鳴り終わりが動画の終わりにそろうよう逆算（長ければ頭から）
                let start = if p == 4 { n.saturating_sub(pcm.len() / fmt.ch) } else { match jingle_start(p, q) { Some(t) => fmt.frames(t), None => continue } };
                js[p] = Some((start, pcm, f.gain));
            }
            let (jb, duck) = audio::render_jingle(&js, &cfg, fmt, n);
            audio::min_into(&mut duck_all, &duck);
            audio::mix_into(&mut out, &jb);
        }
        if let Some(mb) = &mut music {
            audio::apply_gain(mb, &duck_all, fmt.ch);
        }
        if let Some(mb) = &music {
            audio::mix_into(&mut out, mb);
        }
        audio::limit(&mut out, fmt, lim);
        Ok((fmt, br, out))
    }))
}

/// 動画を図形で描き、粒度を時刻で変える動画を書く（GDR-ANIM-037・GDR-FIT-017）。SVG は最後のコマの図形
pub(super) fn run_grain(cm: &Common, work: &Work, mp4: &str, n: usize) -> Result<(), String> {
    let o = cm.o;
    let gs = &o.grain_set;
    movie::check_tool()?;
    let info = platform::video_info(&o.input)?;
    let start = gs.num("start");
    if start + 1.0 / grain::FPS > info.dur {
        return Err(format!("--video-start {start} 秒が、動画の長さ {:.2} 秒より前ではありません", info.dur));
    }
    let rest = info.dur - start;
    let mut len = if gs.num("len").is_nan() { rest } else { gs.num("len") };
    if len > rest + 1e-9 {
        say!("--video-len {len} 秒は残り {rest:.2} 秒より長いので、終わりまでにします");
        len = rest;
    }
    if len > 600.0 {
        say!("使う長さを 600 秒までにします");
        len = 600.0;
    }
    let frames = ((len * grain::FPS).round() as usize).max(1);
    let (w, h) = (work.w, work.h);
    // 書き出しの大きさ: 元の縦横比で長い辺を --video-size に
    let ko = gs.num("size") / work.ow.max(work.oh) as f64;
    let (ow, oh) = (((work.ow as f64 * ko).round() as usize).max(2), ((work.oh as f64 * ko).round() as usize).max(2));
    let ks = ow as f64 / w as f64;
    let (cap, circle) = o.style.map(|st| (st.cap.map(|c| c * cm.size).unwrap_or(f64::INFINITY), st.circle)).unwrap_or((f64::INFINITY, false));
    // 決まったパレット（--palette・作風の色の組）はコマで変わらないので使える。下ごしらえはコマごと・下地は作風の色
    let pal: Vec<[f64; 3]> = o.palette.clone().unwrap_or_default();
    let prep_steps = o.style.map_or(&[][..], |st| st.prep);
    let base = o.style.and_then(|st| st.base).map(|b| b.map(|v| v as f64));
    let min_r = o.min_r.unwrap_or(if pal.is_empty() { fit::MIN_R } else { PALETTE_MIN_R });
    let min_h = if o.min_r.is_none() && pal.is_empty() { fit::MIN_H } else { 2.0 * min_r };
    let params = Params { alpha: o.alpha, kinds: o.kinds, min_r, min_h, elong: o.elong, cap, circle, digit_min: (o.digit_set.num("min") * 10.0).ceil() / 10.0, tilt: o.digit_set.num("tilt").to_radians(), ..Params::default() };
    let mut t = Target { w, h, px: Vec::new(), mask: vec![true; w * h], params, palette: pal.clone(), digit: cm.digit.clone() };
    let plan = Plan { shapes: n, searches: cm.searches, threads: o.threads, seed: o.seed, max_r0: cm.size / 3.0, pow: o.pow, batch: cm.batch, reseed: None };
    let kind = match gs.str("grain-curve") {
        "linear" => grain::Kind::Linear,
        "ease" => grain::Kind::Ease,
        _ => grain::Kind::Log,
    };
    // 数字の格子（GDR-FIT-018）: 曲線の物差しの図形の数は、いちばん細かい格子のマスの数
    let mut gridv = match &cm.digit {
        Some(dg) if o.digit_set.num("grid") > 0.0 => Some(GridVideo::new(cm, dg, w, h)?),
        _ => None,
    };
    let n = gridv.as_ref().map_or(n, |g| g.cells);
    let curve = grain::Curve::new(&grain::parse_points(gs.str("grain"))?, len, kind, gs.num("grain-steps").round() as usize, n)?;
    let (renew, band) = (gs.num("renew"), gs.num("renew-band"));
    say!(
        "動画 {}×{}・{:.2} 秒（{start} 秒から {len:.2} 秒・{frames} コマ）。評価 {w}×{h}・書き出し {ow}×{oh}・図形 {n}",
        info.w,
        info.h,
        info.dur
    );
    let mut src = grain::Frames::open(&o.input, &info, start, w, h)?;
    let (fw, fh) = (ow.div_ceil(8) * 8, oh + oh % 2);
    // 音: 使う区間の動画の音（--video-audio。形式と抑えは GDR-IO-017 と同じ）
    let audio_fn: Option<movie::AudioFn> = if gs.str("audio") == "on" && info.audio {
        let input = o.input.clone();
        Some(Box::new(move |nf: usize| {
            let fmt = audio::Fmt { rate: 48000, ch: 2 };
            let secs = nf as f64 / grain::FPS;
            let total = fmt.frames(secs);
            let m = audio::Music { start, volume: gs.num("volume"), fade_in: gs.num("audio-fade-in"), fade_out: gs.num("audio-fade-out"), fade_sine: true, delay: 0.0, looped: false, loop_end: None, xfade: 0.0, xfade_sine: true };
            let (st, l) = audio::read_range(&m, info.dur, secs);
            let src = platform::audio_read(&input, st, l, fmt.rate, fmt.ch)?;
            let (mut mix, _) = audio::music_track(&src, fmt, &m, total);
            audio::limit(&mut mix, fmt, audio::Limiter::Lookahead { limit: 0.9, look: 0.005, release: 0.2 });
            Ok((fmt, 192_000, mix))
        }))
    } else {
        if gs.str("audio") == "on" {
            say!("動画に音がないので、音なしで書きます");
        }
        None
    };
    let open = movie::open_with_audio(mp4, audio_fn);
    let mut sink = open(fw, fh, frames).map_err(|e| format!("動画: {e}"))?;
    let mut follow = fit::Follow::default();
    let started = std::time::Instant::now();
    let (mut sum, mut avg) = (fit::FollowStats::default(), [0.0; 3]);
    let (mut avg_prev, hold) = ([0.0; 3], gs.num("ground-hold"));
    let mut t_draw = 0.0;
    let mut last_shapes: Vec<Shape> = Vec::new();
    if gridv.is_some() && o.digit_set.is_given("text") && curve.at((frames.max(1) - 1) as f64 / grain::FPS) <= 0.0 {
        say!("最後のコマの粒度が 0 で字がないので、--digit-text は空のテキストになります");
    }
    for f in 0..frames {
        let tt = f as f64 / grain::FPS;
        avg = grain::set_target(&mut t, src.at(start + tt)?);
        if !prep_steps.is_empty() {
            prep::apply(&mut t.px, w, h, prep_steps);
            avg = grain::mean(&t.px);
        }
        // 地の色: 平均 → パレットのいちばん近い色（前のコマの色を保つ）→ 下地（GDR-ANIM-038）
        let prev = (f > 0).then_some(avg_prev);
        avg = grain::ground(avg, &pal, base, prev, hold);
        avg_prev = avg;
        if let Some(gd) = gridv.as_mut() {
            // 数字の格子（GDR-FIT-018）: 粒度で列を決め、全部のマスを評価し直す
            let g = curve.at(tt);
            let shapes = gd.frame(cm, &t, avg, g, start + tt)?;
            let t0 = std::time::Instant::now();
            let hi = grain::render(&t, &shapes, avg, ow, oh, ks);
            let (rgb, _, _) = movie::frame(&hi, ow, oh);
            movie::Sink::push(&mut sink, &rgb).map_err(|e| format!("動画: {e}"))?;
            t_draw += t0.elapsed().as_secs_f64();
            if f % 30 == 29 || f + 1 == frames {
                let el = started.elapsed().as_secs_f64();
                say!("コマ {}/{frames}・粒度 {g:.3}・{} {} 列 × {} 行・入れ替わった字 {}（描き直し {t_draw:.1} 秒・{el:.0} 秒・残り {:.0} 秒）", f + 1, if gd.dg.glyphs.cell { "文字の格子" } else { "数字の格子" }, gd.cols, gd.rows, gd.changed, el / (f + 1) as f64 * (frames - f - 1) as f64);
            }
            last_shapes = shapes;
            continue;
        }
        let upto = curve.upto(curve.at(tt));
        let (_, st) = grain::step(&t, &mut follow, &plan, f, avg, upto, band, renew);
        let t0 = std::time::Instant::now();
        let shapes: Vec<Shape> = follow.list.iter().map(|k| k.s).collect();
        let hi = grain::render(&t, &shapes, avg, ow, oh, ks);
        let (rgb, _, _) = movie::frame(&hi, ow, oh);
        movie::Sink::push(&mut sink, &rgb).map_err(|e| format!("動画: {e}"))?;
        t_draw += t0.elapsed().as_secs_f64();
        sum.cut += st.cut;
        sum.dropped += st.dropped;
        sum.searched += st.searched;
        sum.placed += st.placed;
        sum.t_fit += st.t_fit;
        sum.t_search += st.t_search;
        if f % 30 == 29 || f + 1 == frames {
            let el = started.elapsed().as_secs_f64();
            say!(
                "コマ {}/{frames}・粒度 {:.3}（{upto} 番まで）・図形 {}・捨てた {}・探した {}・置いた {}（合わせ直し {:.1} 秒・探索 {:.1} 秒・描き直し {:.1} 秒・{el:.0} 秒・残り {:.0} 秒）",
                f + 1,
                curve.at(tt),
                follow.list.len(),
                st.dropped,
                st.searched,
                st.placed,
                sum.t_fit,
                sum.t_search,
                t_draw,
                el / (f + 1) as f64 * (frames - f - 1) as f64
            );
        }
    }
    movie::Sink::finish(sink).map_err(|e| format!("動画: {e}"))?;
    if let Some(gd) = &gridv {
        say!("→ {mp4}（{frames} コマ・{:.1} 秒）", started.elapsed().as_secs_f64());
        // 最後のコマの格子をテキストに（GDR-IO-027）
        if o.digit_set.is_given("text") {
            write_grid_text(o.digit_set.str("text"), gd.last.as_ref().map(|(lay, vis)| (lay, gd.prev.as_slice(), vis.as_slice())), &gd.dg)?;
        }
        follow.list = last_shapes.iter().enumerate().map(|(i, s)| fit::Kept { n: i + 1, s: *s, rate: 0.0 }).collect();
    } else {
        say!("→ {mp4}（{frames} コマ・{:.1} 秒。粒度で捨てた {}・合わせ直しで捨てた {}・探した {}・置いた {}）", started.elapsed().as_secs_f64(), sum.cut, sum.dropped, sum.searched, sum.placed);
    }
    // SVG: 最後のコマの図形
    let ly = Layer { name: String::new(), n, region: None, holes: None, input: None, fill: Fill::Horizontal, grow: 0.0, depth: 0.0, kinds: o.kinds, colors: None, palette: None, mv: Default::default(), angle: 6.0, film: Default::default(), line: String::new() };
    let mut d = Drawn { name: String::new(), depth: 0.0, avg, ground: None, clip: String::new(), start: Vec::new(), shapes: String::new(), count: follow.list.len(), by_kind: [0; 4], discarded: 0, rmse: 0.0, movie: None, quiz: None, palette: String::new(), canvas: None, placed: Vec::new(), film: None };
    let id = cm.digit.as_ref().map_or("kd", |dg| dg.glyphs.id());
    for k in &follow.list {
        d.shapes.push_str(&shape_svg_id(&k.s, id));
    }
    let last = Work { px: t.px.clone(), ow: work.ow, oh: work.oh, w, h, k: work.k, opaque: None, orig: None, hi: None };
    write_file(&o.output, &svg(cm, &last, &[(&ly, &d)]))?;
    say!("→ {}（最後のコマの図形）", o.output);
    Ok(())
}

/// 部品箱の動画の開始時の下地（GDR-FIT-025）: 画像・動画の下地を画面に合わせ、絵の無い所は描く場所の中を下地の色 avg・外を今の地の色で埋める。
/// 背景を消す形（--ground-fade が 0 でない）のときだけ。色・auto・残す形は None（今と同じ地。残す形は探索の始めの絵が下地）
pub(super) fn ground_of(o: &Opt, gpic: &Option<ground::Pic>, t: &Target, avg: [f64; 3]) -> Result<Option<parts::Ground>, String> {
    let gs = &o.ground_set;
    let Some(pic) = gpic else { return Ok(None) };
    let ((sw, sh), r) = ground_frame(o, t.w, t.h);
    let scr = ground::place(pic, sw, sh, ground::Fit::parse(gs.str("fit")));
    let px = ground::screen(&scr, sw, r, avg, parts::PAGE);
    Ok(Some(if ground_fades(o) {
        say!("下地: {} の{}（{sw}×{sh} に {}）・背景は {} 秒で消えます（SVG・--movie・--quiz には入りません。残すなら --ground-fade 0）", o.ground, if matches!(ground::parse(&o.ground), ground::Src::Video(_)) { "コマ" } else { "絵" }, gs.str("fit"), gs.num("fade"));
        parts::Ground { px, keep: false, start: gs.num("fade-start"), fade: gs.num("fade"), ease: gs.str("fade-curve") == "ease", ui_in: gs.num("ui-in") }
    } else {
        // 残す形: 描く場所の中は下地のまま・余白だけ --ground-margin-fade 秒で今の地の色へ（0 で残す）
        parts::Ground { px, keep: true, start: 0.0, fade: gs.num("margin-fade"), ease: true, ui_in: gs.num("ui-in") }
    }))
}

/// 背景を消す形か（GDR-FIT-025）: 画像・動画の下地で、部品箱の動画があり --ground-fade が 0 でない
pub(super) fn ground_fades(o: &Opt) -> bool {
    ground::parse(&o.ground).is_pic() && o.parts.is_some() && o.ground_set.num("fade") > 0.0
}

/// 下地を合わせる画面と、その中の描く場所（GDR-FIT-025）: 部品箱の動画があればその画面全体、なければ描く場所（w×h）
pub(super) fn ground_frame(o: &Opt, w: usize, h: usize) -> ((usize, usize), (f64, f64, f64, f64)) {
    if o.parts.is_none() {
        return ((w, h), (0.0, 0.0, w as f64, h as f64));
    }
    let ui = if o.parts_stream {
        parts::Ui::Stream
    } else if o.parts_shot {
        parts::Ui::Shot
    } else {
        parts::Ui::Box
    };
    let meter = o.hype.then(|| hype::Hype::from(&o.hype_set)).filter(|h| h.meter).map(|h| (h.meter_pos, h.meter_h));
    parts::pic_rect(ui, w, h, o.aspect == Some((16, 9)), o.title.is_some() && !o.parts_reverse, meter)
}

/// 動画の start 秒のコマを、向きを直した元の大きさの絵にする（動画の入力で描く絵。GDR-ANIM-036）
pub(super) fn video_poster(path: &str, start: f64) -> Result<bmp::Image, String> {
    let info = platform::video_info(path)?;
    let (w, h) = if info.rot % 180 == 90 { (info.h, info.w) } else { (info.w, info.h) };
    let g = effect::video::Geom::new(&info, w, h);
    let mut r = platform::VideoReader::open(path, start, g.rw, g.rh)?;
    let mut b = vec![0u8; g.rw * g.rh * 3];
    r.next(&mut b)?.ok_or_else(|| format!("{path}: {start} 秒のコマがありません"))?;
    let px = g.fit(&b).as_chunks::<3>().0.iter().map(|c| c.map(|v| v as f64)).collect();
    Ok(bmp::Image { w, h, px, opaque: None })
}
