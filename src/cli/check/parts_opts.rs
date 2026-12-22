//! 部品箱の動画のオプションの検査。`check` から分けた（GDR-DEV-019）

use super::*;

/// 検査: 刺激のメーターの印・ストリーム UI・一枚の UI・`--parts-ui`・演出の台本・メーターの数字
pub(in crate::cli) fn check_parts_ui(o: &Opt) -> Result<(), String> {
    hype::mark_ranges(o.hype_set.str("meter-digits-mark"))?;
    // ストリーム UI（--parts-ui stream。GDR-FIT-016 の追記）
    if let Some(k) = o.stream_set.given()
        && !o.parts_stream
    {
        return Err(format!("{k} は --parts-ui stream と一緒に使います"));
    }
    if let Some(k) = o.shot_set.given()
        && !o.parts_shot
    {
        return Err(format!("{k} は --parts-ui shot と一緒に使います"));
    }
    if o.parts_shot {
        if o.parts_reverse || o.parts_quiz || o.parts_texts.is_some() || o.hype || o.parts_av.is_some() || o.parts_burst.is_some() || o.title.is_some() {
            return Err("--parts-ui shot は --parts-reverse・--parts-quiz・--parts-texts・--parts-hype・--parts-avalanche・--parts-burst・--title と一緒に使えません（撃ち込む UI は箱を使わない）".into());
        }
        if o.se.is_some() || o.jingle.is_some() || o.cues.is_some() || o.cue_set.given().is_some() {
            return Err("--parts-ui shot は効果音・ジングル・合図の表と一緒に使えません（曲 --parts-music は使えます）".into());
        }
    }
    if o.parts_ui.is_some() && o.parts.is_none() {
        return Err("--parts-ui は --parts と一緒に使います".into());
    }
    // 演出の台本（GDR-ANIM-040）: 列の見える UI（箱・ストリーム）だけ。読めるかはここで確かめる
    if !o.parts_script.is_empty() {
        if o.parts.is_none() {
            return Err("--parts-script は --parts と一緒に使います".into());
        }
        if o.parts_shot {
            return Err("--parts-script は撃ち込む UI（--parts-ui shot）では使えません（列を見せない）".into());
        }
        for sp in &o.parts_script {
            scenario::load(sp)?;
        }
    }
    if o.parts_stream {
        if o.kinds.only() != Some(Kind::Glyph) && ["look", "color", "mark", "mark-color"].iter().any(|k| o.stream_set.is_given(k)) {
            return Err("--parts-stream-look・-color・-mark・-mark-color は数字の図形（--shape digit）のときだけ使えます（ほかの図形は部品の色のまま流れる）".into());
        }
        if o.parts_reverse || o.parts_quiz || o.parts_texts.is_some() || o.hype || o.parts_av.is_some() || o.parts_burst.is_some() || o.title.is_some() {
            return Err("--parts-ui stream は --parts-reverse・--parts-quiz・--parts-texts・--parts-hype・--parts-avalanche・--parts-burst・--title と一緒に使えません（ストリーム UI は箱を使わない）".into());
        }
        if o.se.is_some() || o.jingle.is_some() || o.cues.is_some() || o.cue_set.given().is_some() {
            return Err("--parts-ui stream は効果音・ジングル・合図の表と一緒に使えません（曲 --parts-music は使えます）".into());
        }
        hype::mark_ranges(o.stream_set.str("mark"))?;
    }
    if o.hype_set.str("meter-digits") == "on" && o.kinds.only() != Some(Kind::Glyph) {
        return Err("--parts-hype-meter-digits on は --shape digit と一緒に使います".into());
    }
    Ok(())
}

/// 検査: `--quiz-from`・`--parts` の拡張子と枚数・`--parts` と一緒に使うもの・刺激
pub(in crate::cli) fn check_parts(o: &Opt) -> Result<(), String> {
    if o.quiz_color_len.is_some() && !o.quiz_lines {
        return Err("--quiz-color-len は --quiz-from lines と一緒に使います".into());
    }
    if o.quiz_lines && o.quiz.is_none() {
        return Err("--quiz-from は --quiz と一緒に使います".into());
    }
    if let Some(c) = &o.parts {
        if !c.to_ascii_lowercase().ends_with(".mp4") {
            return Err(format!("--parts は .mp4 のファイルです: {c}"));
        }
        if o.layers.is_some() || o.morph.is_some() {
            return Err("--parts は --layers・--morph と一緒に使えません".into());
        }
        let lv = &LEVELS[o.quality];
        let n = (o.shapes * lv.num / lv.den).max(1);
        // 数字の格子は -n を使わず、割り付けの後にマスの数で確かめる（GDR-ANIM-039）
        let grid = o.kinds.only() == Some(Kind::Glyph) && o.digit_set.num("grid") > 0.0;
        if !grid && n > parts::MAX_SHAPES {
            return Err(format!("--parts は図形 {} 枚までです（今は {n} 枚。--style mosaic -n 2000 などで描いてください。3000 枚を超えると超極小の部品の箱が加わります）", parts::MAX_SHAPES));
        }
    }
    if (o.parts_texts.is_some() || o.parts_pause != parts::PAUSE || o.parts_av.is_some() || o.parts_reverse || o.parts_quiz || o.parts_burst.is_some()) && o.parts.is_none() {
        return Err("--parts-texts・--parts-pause・--parts-avalanche・--no-parts-avalanche・--parts-reverse・--parts-quiz・--parts-burst・--no-parts-burst は --parts と一緒に使います".into());
    }
    if o.hype && o.parts.is_none() {
        return Err("--parts-hype は --parts と一緒に使います".into());
    }
    if let Some(k) = o.hype_set.given()
        && !o.hype
    {
        return Err(format!("{k} は --parts-hype と一緒に使います"));
    }
    Ok(())
}

/// 検査: 部品が飛ぶ順（--parts-order-*）と雪崩の時間の値（--parts-avalanche-*）。雪崩にするかが決まった後（GDR-ANIM-056）
pub(in crate::cli) fn check_order(o: &Opt) -> Result<(), String> {
    parts::pattern::check(&o.order_set, &o.av_set, o.parts_stream, o.parts.is_some() && o.parts_avalanche && !o.parts_stream && !o.parts_shot)?;
    // ストリーム UI の数字の図形で、列の順に意味があるときは並べ替えない（円周率や文が読めなくなる）
    if o.parts_stream
        && let Some(k) = o.order_set.given()
        && o.kinds.only() == Some(Kind::Glyph)
        && (!matches!(o.digit_set.str("order"), "free" | "random") || !o.digit_set.str("order-text").is_empty() || !o.digit_set.str("order-file").is_empty())
    {
        return Err(format!("{k} は、数字の図形の列の順に意味があるとき（--digit-order が free・random でない・--digit-order-text・--digit-order-file）は使えません（並べ替えると列が読めなくなる）"));
    }
    Ok(())
}

/// 検査と値を決める所: 逆向きの型・**クイズの演出（`parts_quiz`）と雪崩（`parts_avalanche`）を決める**・文言の数・題・`--quiz-texts`・`--answer`・`--quiz` と `--movie` の拡張子
pub(in crate::cli) fn settle_parts(o: &mut Opt) -> Result<(), String> {
    if o.hype && o.parts_reverse {
        return Err("--parts-hype は --parts-reverse とは一緒に使えません（逆向きの型は完成へ向かう流れがなく、メーター・溜めが成り立たない）".into());
    }
    if o.parts_reverse && o.parts_texts.is_some() {
        return Err("--parts-reverse は文言なしです（--parts-texts とは一緒に使えません）".into());
    }
    if o.parts_reverse && o.parts_quiz {
        return Err("--parts-reverse は写真から始まり、全画面の完成形がないので --parts-quiz とは一緒に使えません".into());
    }
    // クイズの演出: --parts-quiz か、文言 quiz（GDR-ANIM-016）
    o.parts_quiz |= o.parts_texts.as_deref() == Some("quiz");
    // 雪崩にするか: 指定があればそれ、なければクイズの演出と逆向きのとき（GDR-ANIM-009・016）
    o.parts_avalanche = o.parts_av.unwrap_or(o.parts_quiz || o.parts_reverse);
    if let Some(t) = &o.parts_texts
        && t != "quiz"
        && t.split(',').count() != parts::SEATS
    {
        return Err(format!("--parts-texts は {} 個の文言をカンマで並べます（箱 1〜5・しめの間・完成形。空なら出さない）か quiz です（今は {} 個）", parts::SEATS, t.split(',').count()));
    }
    if o.title.is_some() && o.quiz.is_none() && o.parts.is_none() {
        return Err("--title は --quiz か --parts と一緒に使います".into());
    }
    if let Some(t) = &o.title
        && (t.split('|').all(|x| x.trim().is_empty()) || t.matches('|').count() > 1)
    {
        return Err("--title は空にできません。2 行にするときは「上の行|下の行」（| は 1 つ）です".into());
    }
    if o.title.is_some() && o.parts_reverse && o.quiz.is_none() {
        return Err("--parts-reverse は文言なしです（--title とは一緒に使えません）".into());
    }
    if o.quiz_words.is_some() && o.quiz.is_none() {
        return Err("--quiz-texts は --quiz と一緒に使います".into());
    }
    if o.answer.is_some() && o.quiz.is_none() && !o.parts_quiz {
        return Err("--answer は --quiz か --parts-quiz（--parts-texts quiz）と一緒に使います".into());
    }
    if let Some(q) = &o.quiz {
        if !q.to_ascii_lowercase().ends_with(".mp4") {
            return Err(format!("--quiz は .mp4 のファイルです: {q}"));
        }
        if o.layers.is_some() {
            return Err("--quiz は 1 枚で描くときだけ使えます（--layers と一緒には使えません）".into());
        }
    }
    check_movie(o)?;
    Ok(())
}
