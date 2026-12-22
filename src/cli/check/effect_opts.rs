//! エフェクトのオプションの検査（GDR-ANIM-017）。`check` から分けた（GDR-DEV-019）

use super::*;

/// 検査: エフェクト（GDR-ANIM-017 ほか。野火・黒い穴を含む）
pub(in crate::cli) fn check_effect(o: &Opt) -> Result<(), String> {
    // エフェクト（GDR-ANIM-017）
    if !o.effect_under.is_empty() && o.effect.is_none() {
        return Err("--effect-under は --effect と一緒に使います（--effect-type wildfire・wildfire-away）".into());
    }
    if let Some(k) = o.hole_set.given()
        && o.effect.is_none()
    {
        return Err(format!("{k} は --effect と一緒に使います（--effect-type blackhole-away・blackhole-build・blackhole-move）"));
    }
    if let Some(k) = o.fire_set.given()
        && o.effect.is_none()
    {
        return Err(format!("{k} は --effect と一緒に使います（--effect-type wildfire・wildfire-away）"));
    }
    if (o.effect_type.is_some() || o.effect_region.is_some() || o.effect_color.is_some() || o.effect_wind.is_some() || o.effect_amount.is_some() || o.effect_len.is_some() || o.effect_dim.is_some() || o.effect_at.is_some() || o.effect_alpha || o.effect_slide.is_some() || o.effect_count.is_some() || !o.effect_sway.is_empty() || !o.effect_motion.is_empty() || o.effect_pick.is_some()) && o.effect.is_none() {
        return Err("--effect-type・--effect-region・--effect-color・--effect-wind・--effect-amount・--effect-len・--effect-dim・--effect-at・--effect-alpha・--effect-slide・--effect-count・--effect-sway・--effect-motion・--effect-pick は --effect と一緒に使います".into());
    }
    if let Some(c) = &o.effect {
        let ext = if o.effect_alpha { ".mov" } else { ".mp4" };
        if !c.to_ascii_lowercase().ends_with(ext) {
            return Err(if o.effect_alpha { format!("--effect-alpha のときの --effect は .mov のファイルです: {c}") } else { format!("--effect は .mp4 のファイルです（透明で書くなら --effect-alpha と .mov）: {c}") });
        }
        if o.layers.is_some() || o.morph.is_some() {
            return Err("--effect は --layers・--morph と一緒に使えません".into());
        }
        let name = o.effect_type.as_deref().unwrap_or("sakura");
        let Some(inf) = effect::info(name) else {
            return Err(format!("--effect-type は {} です: {name}", effect::names()));
        };
        // 種類が使わない範囲・色は誤り（GDR-ANIM-018）
        if o.effect_region.is_some() && !inf.region {
            return Err(format!("{name} は --effect-region を使いません"));
        }
        if o.effect_color.is_some() && !inf.color {
            return Err(format!("{name} は --effect-color を使いません"));
        }
        // sway・motion は描く所の外を透明にする（GDR-ANIM-057）
        let warp_alpha = matches!(name, "sway" | "motion");
        if o.effect_alpha && (inf.family == effect::Family::Warp && !warp_alpha || inf.family == effect::Family::Sweep && !name.starts_with("sand") && !name.starts_with("wildfire")) {
            return Err(format!("{name} は写真ごと動かすので --effect-alpha は使えません（使えるのは散る・降る・光る族と sway・motion・砂・野火）"));
        }
        // 野火（GDR-ANIM-031）
        if !o.effect_under.is_empty() && !name.starts_with("wildfire") {
            return Err(format!("{name} は --effect-under を使いません（下に現れる絵。wildfire・wildfire-away）"));
        }
        if let Some(k) = o.fire_set.given()
            && !name.starts_with("wildfire")
        {
            return Err(format!("{k} は --effect-type wildfire・wildfire-away と一緒に使います"));
        }
        if name.starts_with("wildfire") {
            let sp = o.fire_set.num("spots");
            if sp.fract() != 0.0 {
                return Err(format!("--effect-fire-spots は 0〜10 の整数です: {sp}"));
            }
            if name == "wildfire" && o.fire_set.is_given("ground") {
                return Err("--effect-fire-ground は wildfire-away の焼け野原の色です（wildfire では描いた絵が現れる）".into());
            }
            // 差し込む音（GDR-IO-024）: 書き方は描く前に・透明とは使えない
            effect::fire_sound::parse_se(o.fire_set.str("se"))?;
            if !o.fire_set.str("se").trim().is_empty() && o.effect_alpha {
                return Err("--effect-fire-se は --effect-alpha と一緒に使えません（透明の .mov には音を入れない）".into());
            }
            if !o.effect_under.is_empty() && o.effect_alpha {
                return Err("--effect-under は --effect-alpha と一緒に使えません（透明では下のものを入れない。編集ソフトで下に置く）".into());
            }
            if o.effect_under.len() > 8 {
                return Err(format!("--effect-under は 8 枚までです（今は {} 枚）", o.effect_under.len()));
            }
            let fp = effect::FireParams::from(&o.fire_set);
            if !o.effect_under.is_empty() && !fp.burn_last && o.fire_set.is_given("ground") {
                return Err("--effect-under と --effect-fire-ground は、--effect-fire-last burn のときだけ一緒に使えます（最後の絵が燃えて焼け野原が現れる）".into());
            }
            // 長さと燃え広がる時間（GDR-ANIM-031 の追記・GDR-ANIM-032 の段）
            fp.plan(fire_stages(o, &fp), o.effect_len)?;
        }
        // 黒い穴（GDR-ANIM-041）
        if let Some(k) = o.hole_set.given()
            && !name.starts_with("blackhole")
        {
            return Err(format!("{k} は --effect-type blackhole-away・blackhole-build・blackhole-move と一緒に使います"));
        }
        if name != "blackhole-move"
            && let Some(k) = ["move", "move-spin", "flow", "lag", "path", "snake-amp", "snake-waves", "streak", "streak-width", "streak-life", "streak-color"].iter().find(|k| o.hole_set.is_given(k))
        {
            return Err(format!("--effect-hole-{k} は --effect-type blackhole-move と一緒に使います"));
        }
        if name.starts_with("blackhole") {
            if let Some(k) = effect::HoleParams::trail_without(&o.hole_set) {
                return Err(format!("{k} は --effect-hole-trail spiral・golden と一緒に使います"));
            }
            let len = effect::Opts { len: o.effect_len.unwrap_or(effect::hole::default_len(name)), ..effect::Opts::default() }.frames().1;
            let hp = effect::HoleParams::from(&o.hole_set);
            if name == "blackhole-move" { hp.check_move(len)? } else { hp.check(len)? }
        }
        // 組み上がる 2 枚目（GDR-ANIM-045）
        let to = o.hole_set.str("to").trim().to_string();
        if !to.is_empty() && name != "blackhole-move" {
            return Err("--effect-hole-to は --effect-type blackhole-move と一緒に使います".into());
        }
        if to.is_empty()
            && let Some(k) = ["to-shape", "to-n", "suck"].iter().find(|k| o.hole_set.is_given(k))
        {
            return Err(format!("--effect-hole-{k} は --effect-hole-to（組み上がる 2 枚目）と一緒に使います"));
        }
        if !to.is_empty() {
            for (on, k) in [(o.movie.is_some(), "--movie"), (o.quiz.is_some(), "--quiz"), (o.parts.is_some(), "--parts"), (o.every.is_some(), "-e")] {
                if on {
                    return Err(format!("--effect-hole-to は {k} と一緒に使えません（2 枚目を描くとその出力を上書きする）"));
                }
            }
            if o.kinds.only() == Some(Kind::Glyph) {
                return Err("--effect-hole-to は --shape digit と一緒に使えません".into());
            }
            let ts = o.hole_set.str("to-shape").trim();
            if !ts.is_empty() {
                let k = Kinds::parse(ts).map_err(|e| format!("--effect-hole-to-shape: {e}"))?;
                if k.only() == Some(Kind::Glyph) {
                    return Err("--effect-hole-to-shape に digit は使えません".into());
                }
            }
            let n = o.hole_set.num("to-n");
            if !n.is_nan() && n.fract() != 0.0 {
                return Err(format!("--effect-hole-to-n は整数です: {n}"));
            }
            let len = effect::Opts { len: o.effect_len.unwrap_or(effect::hole::default_len(name)), ..effect::Opts::default() }.frames().1;
            effect::HoleParams::from(&o.hole_set).check_suck(len)?;
        }
        if name == "blackhole-move" && o.hole_set.str("flow") == "sequential" && o.hole_set.is_given("lag") {
            return Err("--effect-hole-lag は --effect-hole-flow overlap（既定）のときに使います".into());
        }
        if name == "blackhole-move" && o.effect_ats.len() > 2 {
            return Err("blackhole-move の --effect-at は 2 回まで（吸い込む穴・組み上げる穴）です".into());
        }
        if o.effect_ats.len() > 1 && !name.starts_with("wildfire") && name != "blackhole-move" {
            return Err(format!("--effect-at を何回も書けるのは野火（段ごとの火の付く所）だけです: {name}"));
        }
        if o.effect_at.is_some() && !effect::uses_at(name) {
            return Err(format!("{name} は --effect-at を使いません（竜巻の足元・砂の崩れの始まり・野火の火の付く所・黒い穴の中心。tornado・tornado-away・tornado-build・sand・sand-away・wildfire・wildfire-away・blackhole-away・blackhole-build・blackhole-move）"));
        }
        if !o.effect_sway.is_empty() && name != "sway" {
            return Err(format!("{name} は --effect-sway を使いません（そよぐ色の組。sway）"));
        }
        if !o.effect_sway.is_empty() && o.effect_color.is_some() {
            return Err("--effect-sway と --effect-color は一緒に使えません（--effect-color は既定の値の 1 組の手軽な書き方）".into());
        }
        if name == "sway" && o.effect_sway.is_empty() && o.effect_color.is_none() {
            return Err("sway は --effect-sway 組（色,色[:tol=][:amp=][:speed=][:near=]）か --effect-color 色 で、そよがせる色を指定します".into());
        }
        // 色の動き（GDR-ANIM-047）と確かめの SVG（GDR-ANIM-048）
        if !o.effect_motion.is_empty() && name != "motion" {
            return Err(format!("{name} は --effect-motion を使いません（色の動きの組。motion）"));
        }
        if !o.effect_motion.is_empty() && o.effect_color.is_some() {
            return Err("--effect-motion と --effect-color は一緒に使えません（--effect-color は既定の値の 1 組の手軽な書き方）".into());
        }
        if name == "motion" && o.effect_motion.is_empty() && o.effect_color.is_none() {
            return Err("motion は --effect-motion 組（色,色[:move=spin|swing|orbit|turn|pulse|bob][:tol=]…）か --effect-color 色 で、動かす色を指定します".into());
        }
        if let Some(p) = &o.effect_pick {
            if !matches!(name, "sway" | "motion") {
                return Err(format!("{name} は --effect-pick を使いません（選ぶ図形を確かめる SVG。sway・motion）"));
            }
            if !p.to_ascii_lowercase().ends_with(".svg") {
                return Err(format!("--effect-pick は .svg のファイルです: {p}"));
            }
        }
        if o.effect_count.is_some() && !matches!(name, "sakura" | "petals" | "leaves") {
            return Err(format!("{name} は --effect-count を使いません（枚数で指定できるのは sakura・petals・leaves。ほかは --effect-amount）"));
        }
        if o.effect_count.is_some() && o.effect_amount.is_some() {
            return Err("--effect-count と --effect-amount は一緒に使えません（枚数か倍率のどちらか）".into());
        }
        if o.effect_slide.is_some() && !name.starts_with("sand") && !matches!(name, "sakura" | "petals" | "leaves") {
            return Err(format!("{name} は --effect-slide を使いません（絵が流れる。sand・sand-away・sakura・petals・leaves）"));
        }
        o.effect_dim.map(|v| EFFECT_DIM.check(v)).transpose()?;
        o.effect_amount.map(|v| EFFECT_AMOUNT.check(v)).transpose()?;
        o.effect_len.map(|v| EFFECT_LEN.check(v)).transpose()?;
        if o.effect_wind.is_some_and(|v| !v.is_finite()) {
            return Err("--effect-wind は角度（度）です".into());
        }
    }
    Ok(())
}
