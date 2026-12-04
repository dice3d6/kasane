//! 動画の出口（エフェクト・動画を図形で描く・音・ジングル・下地のコマ）。`src/cli.rs` から移した（GDR-DEV-007）

use super::*;

/// 部品箱の動画に入れる音を作る関数（コマの数を受け取る）。曲（GDR-IO-017）と効果音（GDR-IO-018）を足して、最後に 1 度だけ抑える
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
    let plan = Plan { shapes: n, searches: cm.searches, threads: o.threads, seed: o.seed, max_r0: cm.size / 3.0, pow: o.pow, batch: cm.batch };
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
    let ly = Layer { name: String::new(), n, region: None, holes: None, fill: Fill::Horizontal, grow: 0.0, depth: 0.0, kinds: o.kinds, colors: None, palette: None, mv: Default::default(), angle: 6.0, line: String::new() };
    let mut d = Drawn { name: String::new(), depth: 0.0, avg, ground: None, clip: String::new(), shapes: String::new(), count: follow.list.len(), by_kind: [0; 4], discarded: 0, rmse: 0.0, movie: None, quiz: None, palette: String::new(), canvas: None, placed: Vec::new() };
    let id = cm.digit.as_ref().map_or("kd", |dg| dg.glyphs.id());
    for k in &follow.list {
        d.shapes.push_str(&shape_svg_id(&k.s, id));
    }
    let last = Work { px: t.px.clone(), ow: work.ow, oh: work.oh, w, h, k: work.k, opaque: None, orig: None, hi: None };
    write_file(&o.output, &svg(cm, &last, &[(&ly, &d)]))?;
    say!("→ {}（最後のコマの図形）", o.output);
    Ok(())
}

/// 字の図形（GDR-FIT-016・018〜022・GDR-IO-025〜027）の引数の検査（`parse_args` から。誤りの文と返す順は変えない。GDR-DEV-006）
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

/// 崩す族の写真を長い辺 1280 で（元の解像度があればそこから。砂・野火）: 幅・高さ・評価の大きさからの倍率・画素
pub(super) fn hi_photo(work: &Work, photo: &[f64]) -> (usize, usize, f64, Vec<f64>) {
    let (w, h) = (work.w, work.h);
    let ks = 1280.0 / w.max(h) as f64;
    let (iw, ih) = (((w as f64 * ks).round() as usize).max(1), ((h as f64 * ks).round() as usize).max(1));
    let (sw, sh, src): (usize, usize, &[f64]) = match &work.hi {
        Some((hw, hh, px)) => (*hw, *hh, &px[..]),
        None => (w, h, photo),
    };
    let img = if (iw, ih) == (sw, sh) { src.to_vec() } else { movie::resample(src, sw, sh, iw, ih) };
    (iw, ih, ks, img)
}

/// 絵を、縦横比 w:h に真ん中で切り抜き、w×h へ伸び縮みさせる（透明な所は白。--effect-under。GDR-ANIM-031 の追記）
pub(super) fn cover(src: &bmp::Image, w: usize, h: usize) -> Vec<f64> {
    let (sw, sh) = (src.w as f64, src.h as f64);
    let (cw, ch) = if sw / sh > w as f64 / h as f64 { ((sh * w as f64 / h as f64).round() as usize, src.h) } else { (src.w, (sw * h as f64 / w as f64).round() as usize) };
    let (cw, ch) = (cw.clamp(1, src.w), ch.clamp(1, src.h));
    let (x0, y0) = ((src.w - cw) / 2, (src.h - ch) / 2);
    let mut px = Vec::with_capacity(cw * ch * 3);
    for y in y0..y0 + ch {
        for x in x0..x0 + cw {
            let i = y * src.w + x;
            px.extend(if src.opaque.as_ref().is_some_and(|o| !o[i]) { [255.0; 3] } else { src.px[i] });
        }
    }
    if (cw, ch) == (w, h) { px } else { movie::resample(&px, cw, ch, w, h) }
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
    let tt = fit::Target { w: iw, h: ih, px: Vec::new(), mask: vec![true; iw * ih], params: t.params.clone(), palette: Vec::new(), digit: t.digit.clone() };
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
                layers.push(cover(&im, iw, ih));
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
    // そよぐ（GDR-ANIM-027）: 描いた絵を長い辺 1280 で毎コマ描き直し、指定の色の図形と近くの図形を風の場で動かす
    if name == "sway" {
        let opts = effect::Opts { wind: o.effect_wind.unwrap_or(180.0), amount: o.effect_amount.unwrap_or(1.0), len: o.effect_len.unwrap_or(15.0), seed: o.seed, dim: 0.0 };
        let ks = 1280.0 / w.max(h) as f64;
        let (iw, ih) = (((w as f64 * ks).round() as usize).max(1), ((h as f64 * ks).round() as usize).max(1));
        let (scr, pl, _) = effect::sweep_place(iw, ih, o.aspect);
        let groups = match &o.effect_color {
            Some(cs) => vec![effect::SwayGroup::of(cs.clone())],
            None => o.effect_sway.clone(),
        };
        let region = area.as_ref().map(|a| effect::Region::new(&pl, |x, y| a.contains(x * work.ow as f64 / iw as f64, y * work.oh as f64 / ih as f64)));
        let big: Vec<_> = placed.iter().map(|s| effect::scaled(s, ks)).collect();
        // 組ごとの範囲（GDR-ANIM-027）
        let regions = groups
            .iter()
            .map(|g| -> Result<Option<effect::Region>, String> {
                if g.region.is_empty() {
                    return Ok(None);
                }
                let areas = g.region.iter().map(|p| mask::Area::read(p, work.ow, work.oh)).collect::<Result<Vec<_>, _>>()?;
                Ok(Some(effect::Region::new(&pl, |x, y| areas.iter().any(|a| a.contains(x * work.ow as f64 / iw as f64, y * work.oh as f64 / ih as f64)))))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let fx = effect::Sway::new(t, &big, avg, scr, groups, region.as_ref(), &regions, &opts);
        let chosen = fx.chosen();
        if chosen.iter().all(|&c| c == 0) {
            say!("エフェクト: そよがせる色の図形がないので、動画は書きません（--effect-sway の色・tol・region を見直してください）");
            return Ok(());
        }
        for (i, _) in chosen.iter().enumerate().filter(|(_, c)| **c == 0) {
            say!("エフェクト: 組 {} の色の図形がありません（その組はそよぎません）", i + 1);
        }
        let extra = if o.effect_dim.is_some() { "・使わない指定: --effect-dim" } else { "" };
        say!("エフェクト {name}（{}）: {}{extra}", inf.ja, fx.note());
        for line in fx.groups_note() {
            say!("  {line}");
        }
        let mut base = vec![0u8; scr.fw * scr.fh * 3];
        fx.draw(&mut base, 0.0);
        effect::write(&base, &pl, &fx, &opts, o.threads, movie::open(mp4)).map_err(|e| format!("エフェクト: {e}"))?;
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
    let img = if (iw, ih) == (sw, sh) { src.to_vec() } else { movie::resample(src, sw, sh, iw, ih) };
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
