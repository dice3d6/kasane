//! SVG と metadata・出力のパスの名前。`src/cli.rs` から移した（GDR-DEV-007）

use super::*;

/// 図形 1 つの SVG。楕円は <ellipse>、三角形と長方形は <polygon>（GDR-FIT-006）（数字の字形の id の頭を与える。数字は kd・文字の格子は kc。GDR-FIT-019）
pub(super) fn shape_svg_id(b: &Shape, id: &str) -> String {
    let poly = |p: &[(f64, f64)]| {
        let pts: Vec<String> = p.iter().map(|(x, y)| format!("{},{}", num1(*x), num1(*y))).collect();
        format!(r#"<polygon points="{}" fill="{}"/>"#, pts.join(" "), rgb(b.color))
    };
    match &b.e {
        Geom::Ellipse(e) => format!(
            r#"<ellipse rx="{}" ry="{}" transform="translate({} {}) rotate({})" fill="{}"/>"#,
            num1(e.rx),
            num1(e.ry),
            num1(e.x),
            num1(e.y),
            num1(e.a * 180.0 / PI),
            rgb(b.color)
        ),
        Geom::Rect(e) => poly(&e.corners()),
        Geom::Tri(p) => poly(p),
        // 数字: 字形は <defs> に 1 回だけ書き、<use> で置く（GDR-FIT-016）
        Geom::Glyph { e, d } => format!(
            r##"<use href="#{id}{d}" transform="translate({} {}) rotate({}) scale({})" fill="{}"/>"##,
            num1(e.x),
            num1(e.y),
            num1(e.a.to_degrees().rem_euclid(360.0)),
            num1(e.ry),
            rgb(b.color)
        ),
    }
}

/// XML の文字を置き換える
pub(super) fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// パスからファイル名だけを取り出す（配った SVG に場所を残さない）
pub(super) fn base(p: &str) -> String {
    std::path::Path::new(p).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()
}

/// 作り直しに要る設定（GDR-IO-002）
pub(super) fn metadata(cm: &Common, layers: &[(&Layer, &Drawn)]) -> String {
    let o = cm.o;
    let mut m = format!(
        "kasane={} input={} size={} alpha={} searches={} batch={} pow={} seed={} quality={}",
        env!("CARGO_PKG_VERSION"),
        base(&o.input),
        cm.size,
        o.alpha,
        cm.searches,
        cm.batch,
        o.pow,
        o.seed,
        LEVELS[o.quality].name
    );
    match &o.layers {
        None => {
            let ly = layers[0].0;
            write!(m, " n={} fill={} grow={} shape={}", ly.n, ly.fill.name(), ly.grow, ly.kinds.label()).unwrap();
            if cm.digit.is_some() {
                let ds = &o.digit_set;
                match &cm.digit {
                    // 文字の格子（GDR-FIT-019）: 並びの縛り・傾き・使う数字は書かない
                    // 文の順の格子（GDR-FIT-028）: 文の順の鍵と字の組
                    Some(dg) if dg.order.is_text() && ds.num("grid") > 0.0 => {
                        write!(m, " digit-order=text digit-font={} digit-min={} digit-curve={} digit-chars={}", ds.str("font"), (ds.num("min") * 10.0).ceil() / 10.0, ds.num("curve").round(), glyph::chars_label(&dg.glyphs.chars)).unwrap();
                        if let Some(t) = dg.order.meta_text() {
                            m.push_str(&t);
                        }
                        if ds.is_given("order-file") {
                            write!(m, " digit-order-file-as={}", ds.str("order-file-as")).unwrap();
                        }
                        text_meta(&mut m, ds);
                    }
                    Some(dg) if dg.glyphs.cell && ds.num("grid") > 0.0 => write!(m, " digit-font={} digit-min={} digit-curve={} digit-chars={}", ds.str("font"), (ds.num("min") * 10.0).ceil() / 10.0, ds.num("curve").round(), glyph::chars_label(&dg.glyphs.chars)).unwrap(),
                    // 文字の図形・文の順（GDR-FIT-020）: 使う数字は書かない。文の順は文そのものは書かず字の数だけ
                    Some(dg) if dg.glyphs.cell => {
                        let ord = dg.order.meta_order(ds.str("order"));
                        // src の区切り（GDR-FIT-023）: 1 字の字形が無い区切り（line・word・image）は digit-chars を書かない。
                        // 画像だけ（image）はフォントを使わないので digit-font・digit-curve も書かない（GDR-FIT-024）
                        let unit = ds.str("order-unit");
                        if unit == "image" {
                            write!(m, " digit-order={ord} digit-min={} digit-tilt={}", (ds.num("min") * 10.0).ceil() / 10.0, ds.num("tilt")).unwrap();
                        } else {
                            write!(m, " digit-order={ord} digit-font={} digit-min={} digit-curve={} digit-tilt={}", ds.str("font"), (ds.num("min") * 10.0).ceil() / 10.0, ds.num("curve").round(), ds.num("tilt")).unwrap();
                        }
                        if !["line", "word", "image"].contains(&unit) {
                            write!(m, " digit-chars={}", glyph::chars_label(&dg.glyphs.chars)).unwrap();
                        }
                        if let Some(t) = dg.order.meta_text() {
                            // 区切ったら数は部品の数（Nparts）
                            m.push_str(&if unit == "char" { t } else { t.replacen("chars", "parts", 1) });
                            if unit != "char" {
                                write!(m, " digit-order-unit={unit}").unwrap();
                                if unit != "image" {
                                    write!(m, " digit-order-unit-max={}", ds.num("order-unit-max").round()).unwrap();
                                }
                                for k in ["order-prefix-whole", "order-prefix-image", "order-prefix-escape"] {
                                    if unit == "mixed" && ds.is_given(k) {
                                        write!(m, " digit-{k}={}", ds.str(k)).unwrap();
                                    }
                                }
                                if ["image", "mixed"].contains(&unit) {
                                    write!(m, " digit-image-threshold={} digit-image-invert={} digit-image-size={} digit-image-simplify={}", ds.num("image-threshold"), ds.str("image-invert"), ds.num("image-size").round(), ds.num("image-simplify")).unwrap();
                                }
                            }
                            if ds.is_given("order-file") {
                                write!(m, " digit-order-file-as={}", ds.str("order-file-as")).unwrap();
                            }
                            text_meta(&mut m, ds);
                        }
                    }
                    _ => write!(m, " digit-order={} digit-font={} digit-min={} digit-curve={} digit-tilt={} digit-set={}", ds.str("order"), ds.str("font"), (ds.num("min") * 10.0).ceil() / 10.0, ds.num("curve").round(), ds.num("tilt"), ds.str("set")).unwrap(),
                }
                if ds.num("grid") > 0.0 {
                    if cm.digit.as_ref().is_some_and(|dg| dg.order.is_text()) {
                        // 文の順の格子は選び方を使わない（GDR-FIT-028）
                        write!(m, " digit-grid={} digit-grid-gap={}", ds.num("grid"), ds.num("grid-gap")).unwrap();
                    } else {
                        write!(m, " digit-grid={} digit-grid-gap={} digit-grid-pick={} digit-grid-norm={}", ds.num("grid"), ds.num("grid-gap"), ds.str("grid-pick"), ds.str("grid-norm")).unwrap();
                    }
                }
                // 小数点の書き方（GDR-ANIM-040）は付けたときだけ
                if ds.is_given("order-point") {
                    write!(m, " digit-order-point={}", ds.str("order-point")).unwrap();
                }
                // 埋めた文は書かない（絵の字だけに文がある。GDR-IO-025）
                if let Some(t) = cm.digit.as_ref().and_then(|dg| dg.order.meta_message()) {
                    m.push_str(&t);
                }
            }
            if let Some(st) = o.style {
                write!(m, " style={}", st.name).unwrap();
            }
            // 投げる動画（GDR-FIT-029）: 破片は全部の絵で決まるので、絵の名前と、SVG に効く値を書く
            if o.toss.is_some() {
                let s = &o.toss_set;
                let names: Vec<String> = s.str("to").split(',').map(|p| base(p.trim())).collect();
                let b = s.color("back").map(|v| v as u8);
                write!(m, " toss-to={} toss-side={} toss-size={} toss-mix={} toss-back={:02x}{:02x}{:02x}", names.join(","), s.str("side"), s.num("size"), s.num("mix"), b[0], b[1], b[2]).unwrap();
            }
            if o.no_paper {
                m.push_str(" no-paper");
            }
            // 開始時の下地（GDR-FIT-025）: 色は付けたときだけ・画像と動画は残す形のときだけ（ファイル名と合わせた画面と描く場所）
            if let ground::Src::Color(c) = ground::parse(&o.ground) {
                write!(m, " ground={:02x}{:02x}{:02x}", c[0] as u8, c[1] as u8, c[2] as u8).unwrap();
            }
            if let Some((_, g)) = &layers[0].1.ground {
                m.push_str(g);
            }
            if !layers[0].1.palette.is_empty() {
                write!(m, " palette={}", layers[0].1.palette).unwrap();
            }
            if let Some(r) = &ly.region {
                write!(m, " region={}", base(r)).unwrap();
            }
            if let Some(r) = &ly.holes {
                write!(m, " holes={}", base(r)).unwrap();
            }
        }
        Some(f) => {
            write!(m, " layers={}", base(f)).unwrap();
            for (ly, _) in layers {
                write!(m, "\nlayer: {}", ly.line).unwrap();
            }
        }
    }
    format!("<metadata>{}</metadata>", esc(&m))
}

/// SVG を組む。図形の座標は評価の座標のまま、元の絵の大きさで表示される（GDR-IO-002）
pub(super) fn svg(cm: &Common, work: &Work, layers: &[(&Layer, &Drawn)]) -> String {
    let (vw, vh) = (work.ow as f64 * work.k, work.oh as f64 * work.k);
    let mut defs = String::new();
    let mut body = String::new();
    for (_, d) in layers {
        let id = if d.name.is_empty() { "c".to_string() } else { format!("c-{}", d.name) };
        let cuse = if d.clip.is_empty() {
            String::new()
        } else {
            write!(defs, r#"<clipPath id="{id}">{}</clipPath>"#, d.clip).unwrap();
            format!(r#" clip-path="url(#{id})""#)
        };
        let gid = if d.name.is_empty() { String::new() } else { format!(r#" id="{}""#, d.name) };
        // 図形の縁の線（GDR-IO-011。評価・動画には入れない飾り）
        let stroke = match cm.o.style.and_then(|st| st.stroke) {
            Some((c, r)) => format!(r#" stroke="{}" stroke-width="{}" stroke-linejoin="round""#, rgb(c.map(|v| v as f64)), num1((r * cm.size).max(0.5))),
            None => String::new(),
        };
        write!(
            body,
            r#"<g{gid}{cuse}><rect width="{vw}" height="{vh}" fill="{}"/>{}<g fill-opacity="{}"{stroke}>{}</g></g>"#,
            rgb(d.avg),
            // 下地を残す形の地の絵（GDR-FIT-025。描く場所の部分を BMP で埋める）
            d.ground.as_ref().map_or(String::new(), |(b, _)| format!(r#"<image width="{vw}" height="{vh}" preserveAspectRatio="none" href="data:image/bmp;base64,{b}"/>"#)),
            cm.o.alpha,
            d.shapes
        )
        .unwrap();
    }
    // 地を透明にする（GDR-IO-010）: 線の色の図形を白・地の色の図形（と下地）を黒にした mask を、線の色の長方形に掛ける
    if let Some((bg, fg)) = cm.o.paper {
        let (b, f) = (format!(r#"fill="{}""#, rgb(bg)), format!(r#"fill="{}""#, rgb(fg)));
        let m = body.replace(&f, "fill=\u{1}").replace(&b, r##"fill="#000""##).replace("fill=\u{1}", r##"fill="#fff""##);
        write!(defs, r#"<mask id="paper" maskUnits="userSpaceOnUse" x="0" y="0" width="{vw}" height="{vh}">{m}</mask>"#).unwrap();
        body = format!(r#"<rect width="{vw}" height="{vh}" fill="{}" mask="url(#paper)"/>"#, rgb(fg));
    }
    // 透明のある絵: 全体を不透明の切り抜きで囲む（GDR-IO-008）
    if let Some(op) = &work.opaque {
        write!(defs, r#"<clipPath id="alpha"><path d="{}"/></clipPath>"#, mask::runs_path(op, work.w, work.h)).unwrap();
        body = format!(r#"<g clip-path="url(#alpha)">{body}</g>"#);
    }
    // 数字の字形（GDR-FIT-016）: 使った字だけ <defs> に 1 回書く。--no-paper では図形が mask（defs の中）に移っているので、そこも見る
    if let Some(dg) = &cm.digit {
        let id = dg.glyphs.id();
        for d in 0..dg.glyphs.g.len() {
            let r = format!("\"#{id}{d}\"");
            if body.contains(&r) || defs.contains(&r) {
                write!(defs, r#"<path id="{id}{d}" d="{}"/>"#, dg.glyphs.path(d)).unwrap();
            }
        }
    }
    let defs = if defs.is_empty() { defs } else { format!("<defs>{defs}</defs>") };
    // 格子の作風は縁をぼかさない（升目の境に下の層の色の細い線を出さない。GDR-FIT-015）
    let crisp = if cm.o.style.is_some_and(|st| st.grid.is_some()) { r#" shape-rendering="crispEdges""# } else { "" };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {vw} {vh}" width="{}" height="{}"{crisp}>{}{defs}{body}</svg>"#,
        work.ow,
        work.oh,
        metadata(cm, layers)
    )
}

/// 色を四捨五入して 16 進にする（3 桁にできれば #rgb。GDR-IO-009）
pub(super) fn rgb(c: [f64; 3]) -> String {
    let q = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    let v = [q(c[0]), q(c[1]), q(c[2])];
    if v.iter().all(|x| x >> 4 == x & 15) {
        format!("#{:x}{:x}{:x}", v[0] & 15, v[1] & 15, v[2] & 15)
    } else {
        format!("#{:02x}{:02x}{:02x}", v[0], v[1], v[2])
    }
}

/// 数を小数 1 桁に丸めて書き、末尾の `.0` を省く（`-0` は `0`。GDR-IO-009）
pub(super) fn num1(v: f64) -> String {
    let s = format!("{v:.1}");
    let s = s.strip_suffix(".0").unwrap_or(&s);
    if s == "-0" { "0".to_string() } else { s.to_string() }
}

/// 途中の SVG の名前。ファイル名の拡張子の前に _N を入れる（拡張子がなければ末尾に付ける）
pub(super) fn step_name(output: &str, n: usize) -> String {
    layer_name(output, &n.to_string())
}

/// HTML（from）から見たファイル（to）の場所。同じ場所ならファイル名だけ。違えば相対の道筋（`../` を使う）
pub(super) fn rel_path(from: &str, to: &str) -> String {
    let dir = |p: &str| {
        let d = std::path::Path::new(p).parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
        std::fs::canonicalize(d).unwrap_or_else(|_| d.to_path_buf())
    };
    let (a, b) = (dir(from), dir(to));
    let name = base(to);
    if a == b {
        return name;
    }
    let (ac, bc): (Vec<_>, Vec<_>) = (a.components().collect(), b.components().collect());
    let common = ac.iter().zip(&bc).take_while(|(x, y)| x == y).count();
    let mut s = String::new();
    for _ in common..ac.len() {
        s.push_str("../");
    }
    for c in &bc[common..] {
        s.push_str(&c.as_os_str().to_string_lossy());
        s.push('/');
    }
    s + &name
}

/// 層ごとの SVG の名前（出力_名前.svg）
pub(super) fn layer_name(output: &str, tag: &str) -> String {
    let p = std::path::Path::new(output);
    match (p.file_stem(), p.extension()) {
        (Some(stem), Some(ext)) => p.with_file_name(format!("{}_{tag}.{}", stem.to_string_lossy(), ext.to_string_lossy())).to_string_lossy().into_owned(),
        _ => format!("{output}_{tag}"),
    }
}

/// metadata に書く、置いた文の字に掛かるオプションと文の読み方（付けたときだけ。GDR-FIT-026・027・028）
const TEXT_META_STR: &[&str] = &["order-text-at", "order-text-force", "order-text-box", "order-text-align", "order-text-valign", "order-text-break", "order-text-color", "order-space"];
const TEXT_META_NUM: &[&str] = &["order-text-min", "order-text-max", "order-text-tilt", "order-text-size", "order-text-gap", "order-text-leading", "order-text-contrast", "order-text-pivot"];

/// 置いた文の字に掛かるオプションを metadata に（付けた値だけ。区切りの空白は U+3000 の形で）
fn text_meta(m: &mut String, ds: &opts::Set) {
    for k in TEXT_META_STR {
        if ds.is_given(k) {
            write!(m, " digit-{k}={}", ds.str(k)).unwrap();
        }
    }
    for k in TEXT_META_NUM {
        if ds.is_given(k) {
            write!(m, " digit-{k}={}", ds.num(k)).unwrap();
        }
    }
    if ds.is_given("order-sep") {
        let v: Vec<char> = ds.str("order-sep").chars().collect();
        write!(m, " digit-order-sep={}", if v.is_empty() { "none".to_string() } else { glyph::chars_label(&v) }).unwrap();
    }
}
