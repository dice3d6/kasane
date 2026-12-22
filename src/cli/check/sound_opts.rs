//! 音のオプションの検査。`check` から分けた（GDR-DEV-019）

use super::*;

/// 音（曲・効果音）を、描き始める前に確かめる（読めるか・使う所が曲の中か・書き手が音の設定で書けるか。GDR-IO-017・018）
pub(in crate::cli) fn check_audio(o: &Opt) -> Result<(), String> {
    // 野火に差し込む音（GDR-IO-024）: ファイルがあるか・読めるか
    for f in effect::fire_sound::parse_se(o.fire_set.str("se"))? {
        crate::platform::audio_duration(&f.path).map_err(|e| format!("--effect-fire-se: {e}"))?;
    }
    if o.music.is_none() && o.se.is_none() && o.jingle.is_none() {
        return Ok(());
    }
    // 効果音・ジングルのファイルは並べた全部を確かめる（シリーズの途中で初めて誤りにならないように。GDR-IO-018・019）
    for f in o.se.iter().flatten().flatten().filter(|f| f.path != audio::SYNTH && f.path != audio::NONE) {
        crate::platform::audio_duration(&f.path).map_err(|e| format!("--parts-se: {e}"))?;
    }
    for f in o.jingle.iter().flatten().flatten() {
        crate::platform::audio_duration(&f.path).map_err(|e| format!("--parts-jingle: {e}"))?;
    }
    if let Some(path) = &o.music {
        let dur = crate::platform::audio_duration(path)?;
        let m = audio::music(&o.music_set, o.music_loop);
        if m.start >= dur {
            return Err(format!("--parts-music-start {} は曲の長さ {dur:.2} 秒より前にします", m.start));
        }
        if let Some(le) = m.loop_end
            && le > dur + 1e-6
        {
            return Err(format!("--parts-music-loop-end {le} は曲の長さ {dur:.2} 秒以下にします"));
        }
        if m.looped && m.loop_end.unwrap_or(dur) - m.start < 2.0 * m.xfade {
            return Err(format!("ループする区間（{:.2} 秒）が、継ぎ目のクロスフェードの 2 倍（{:.2} 秒）より短いです", m.loop_end.unwrap_or(dur) - m.start, 2.0 * m.xfade));
        }
    }
    let (fmt, br, _) = audio::common(&o.audio_set);
    // 書き手が音の設定で書けるか、小さな動画に無音を実際に書いて確かめる（canApply だけでは、AAC で書けない
    // ビットレートの組を描いた後まで見逃す）
    let probe = std::env::temp_dir().join(format!("kasane-audio-probe-{}.mp4", std::process::id()));
    let r = (|| {
        let mut m = crate::platform::Mp4::open(&probe.to_string_lossy(), 64, 64, 30, 100_000, false, Some((fmt.rate, fmt.ch, br)))?;
        m.push_audio(&vec![0.0f32; fmt.rate as usize * fmt.ch / 10])?;
        m.end_audio()?;
        m.push(&vec![0u8; 64 * 64 * 3])?;
        m.finish()
    })();
    let _ = std::fs::remove_file(&probe);
    r.map_err(|e| format!("音の設定（AAC・{} Hz・{} ch・{} kbps）で書けません: {e}", fmt.rate, fmt.ch, br / 1000))
}

/// 検査: 部品箱の音（合図の表・曲・効果音・はまる音・ジャジャーン・完成形の文字・箱の音・ドラムロール・ジングル）。名前だけで、ファイルに触る `check_audio` は `run` の頭
pub(in crate::cli) fn check_parts_sound(o: &Opt) -> Result<(), String> {
    // 合図の表（GDR-ANIM-029）
    if let Some(k) = o.cue_set.given().or(o.cues.as_ref().map(|_| "--parts-cues".into())).or(o.no_cues.then(|| "--no-parts-cues".into()))
        && o.parts.is_none()
    {
        return Err(format!("{k} は --parts と一緒に使います"));
    }
    if o.cues.is_some() && o.no_cues {
        return Err("--parts-cues と --no-parts-cues は一緒に使えません".into());
    }
    if o.parts_reverse && (o.cues.is_some() || o.cue_set.given().is_some()) {
        return Err("逆向きの型（--parts-reverse）は合図の表を書きません（--parts-cues・--parts-cues-* は使えません）".into());
    }
    // 差し込む曲（GDR-IO-017）
    if o.music.is_some() && o.parts.is_none() {
        return Err("--parts-music は --parts と一緒に使います".into());
    }
    if let Some(k) = o.music_set.given().or(o.music_loop.then(|| "--parts-music-loop".to_string()))
        && o.music.is_none()
    {
        return Err(format!("{k} は --parts-music と一緒に使います"));
    }
    if !o.music_loop {
        for k in ["loop-end", "loop-xfade", "loop-xfade-curve"] {
            if o.music_set.is_given(k) {
                return Err(format!("--parts-music-{k} は --parts-music-loop と一緒に使います"));
            }
        }
    }
    // 効果音（GDR-IO-018）
    if o.se.is_some() && o.parts.is_none() {
        return Err("--parts-se は --parts と一緒に使います".into());
    }
    if let Some(k) = o.se_set.given()
        && o.se.is_none()
    {
        return Err(format!("{k} は --parts-se と一緒に使います"));
    }
    if o.se.is_some() && o.parts_reverse {
        return Err("--parts-se は逆向きの型（--parts-reverse）では使えません（合図の表がありません）".into());
    }
    if o.music.is_none() {
        for k in ["duck", "duck-attack", "duck-release"] {
            if o.se_set.is_given(k) {
                return Err(format!("--parts-se-{k} は --parts-music と一緒に使います（曲がなければ下げる物がありません）"));
            }
        }
    }
    audio::SeCfg::from(&o.se_set)?;
    // はまる音を図形から作る（GDR-IO-020）
    let uses_synth = o.se.as_ref().is_some_and(|se| audio::is_synth(&se[0]) || audio::is_synth(&se[1]));
    if let Some(k) = o.synth_set.given()
        && !uses_synth
    {
        return Err(format!("{k} は --parts-se の land か big に synth を書いたときに使います"));
    }
    synth::SynthCfg::from(&o.synth_set)?;
    // 答えのジャジャーン（GDR-IO-021）
    let uses_fanfare = o.se.as_ref().is_some_and(|se| audio::is_synth(&se[4]) || audio::is_synth(&se[5]));
    if let Some(k) = o.fanfare_set.given()
        && !uses_fanfare
    {
        return Err(format!("{k} は --parts-se の reveal か finale に synth を書いたときに使います"));
    }
    synth::FanfareCfg::from(&o.fanfare_set)?;
    // 完成形に重ねる文字（GDR-ANIM-030）
    let has_ft = o.finale_cta || !o.finale_texts.is_empty();
    if has_ft && o.parts.is_none() {
        return Err("--parts-finale-text・--parts-finale-cta は --parts と一緒に使います".into());
    }
    if has_ft && o.parts_reverse {
        return Err("--parts-finale-text・--parts-finale-cta は逆向きの型（--parts-reverse）では使えません（完成形の写真で終わりません）".into());
    }
    if let Some(k) = o.finale_set.given()
        && !has_ft
    {
        return Err(format!("{k} は --parts-finale-text か --parts-finale-cta と一緒に使います"));
    }
    if has_ft {
        finale::FinaleText::from(&finale_rows(o), &o.finale_set)?;
    }
    // 箱の音（GDR-IO-021）
    if let Some(k) = o.whoosh_set.given()
        && !o.se.as_ref().is_some_and(|se| audio::is_synth(&se[2]))
    {
        return Err(format!("{k} は --parts-se の box に synth を書いたときに使います"));
    }
    // ドラムロール（GDR-IO-021）
    if let Some(k) = o.drumroll_set.given()
        && !o.se.as_ref().is_some_and(|se| audio::is_synth(&se[3]))
    {
        return Err(format!("{k} は --parts-se の charge に synth を書いたときに使います"));
    }
    // ジングル（GDR-IO-019）
    if o.jingle.is_some() && o.parts.is_none() {
        return Err("--parts-jingle は --parts と一緒に使います".into());
    }
    if let Some(k) = o.jingle_set.given().or(o.jingle_extend.then(|| "--parts-jingle-extend".into()))
        && o.jingle.is_none()
    {
        return Err(format!("{k} は --parts-jingle と一緒に使います"));
    }
    if o.jingle_set.is_given("extend-max") && !o.jingle_extend {
        return Err("--parts-jingle-extend-max は --parts-jingle-extend と一緒に使います".into());
    }
    if let Some(j) = &o.jingle
        && o.parts_reverse
    {
        if let Some(i) = (1..4).find(|&i| !j[i].is_empty()) {
            return Err(format!("逆向きの型（--parts-reverse）では、ジングルの {} は使えません（その場面がありません。open・end は使えます）", audio::PLACES[i]));
        }
        if o.jingle_extend {
            return Err("逆向きの型（--parts-reverse）では --parts-jingle-extend は使えません".into());
        }
    }
    if o.music.is_none() {
        for k in ["duck", "duck-attack", "duck-release", "stop-music"] {
            if o.jingle_set.is_given(k) {
                return Err(format!("--parts-jingle-{k} は --parts-music と一緒に使います（曲がなければ下げる物がありません）"));
            }
        }
    }
    audio::JingleCfg::from(&o.jingle_set)?;
    if let Some(k) = o.audio_set.given()
        && o.music.is_none()
        && o.se.is_none()
        && o.jingle.is_none()
    {
        return Err(format!("{k} は --parts-music・--parts-se・--parts-jingle のどれかと一緒に使います"));
    }
    if o.audio_set.str("limiter") != "lookahead" {
        for k in ["lookahead", "release"] {
            if o.audio_set.is_given(k) {
                return Err(format!("--parts-audio-{k} は --parts-audio-limiter lookahead のときだけ使えます"));
            }
        }
    }
    let le = o.music_set.num("loop-end");
    if !le.is_nan() && le <= o.music_set.num("start") {
        return Err("--parts-music-loop-end は --parts-music-start より後にします".into());
    }
    Ok(())
}
