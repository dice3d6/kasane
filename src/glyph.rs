//! 数字の図形の字形と、円周率の桁（GDR-FIT-016）。
//! 字形は Swift の層がフォントから取った輪郭（platform/swift/Glyph.swift）を、曲線を等分の折れ線にし、
//! 10 字の箱の高さの最大が 2 になるように縮め、字ごとに箱の真ん中を原点に・y を下向きにして持つ。
//! 座標は 0.001 に丸める（SVG の path に書く数と、覆う割合を数える数を同じにする）。

use std::fmt::Write;

/// 置く字か（空白・改行・制御文字でない字。文の順・文の源で数える字。GDR-DEV-006）
pub fn is_text_char(c: char) -> bool {
    !c.is_whitespace() && !c.is_control()
}

/// 文の順の字の組（GDR-FIT-020）: 文に出てくる字を初めて出た順に（空白・改行・制御文字は外す）
pub fn text_chars(text: &str) -> Vec<char> {
    let mut v: Vec<char> = Vec::new();
    for c in text.chars() {
        if is_text_char(c) && !v.contains(&c) {
            v.push(c);
        }
    }
    v
}

/// 置く字（空白・改行・制御文字でない字）の数
pub fn text_chars_count(text: &str) -> usize {
    text.chars().filter(|&c| is_text_char(c)).count()
}

/// 丸ごとの字形（顔文字。GDR-FIT-022）の印の字（補助の私用領域 U+F0000〜）
pub fn is_whole(c: char) -> bool {
    ('\u{F0000}'..='\u{FFFFD}').contains(&c)
}

/// 空白と扱う字（半角・全角。GDR-FIT-019）
pub fn is_space(c: char) -> bool {
    c == ' ' || c == '\u{3000}'
}

/// `--digit-chars` を読む: 1〜64 字（Unicode のスカラー値）・制御文字なし・重なりなし・空白だけは誤り（GDR-FIT-019）
pub fn parse_chars(s: &str) -> Result<Vec<char>, String> {
    let v: Vec<char> = s.chars().collect();
    if v.is_empty() || v.len() > 64 {
        return Err(format!("--digit-chars は 1〜64 字です（{} 字）", v.len()));
    }
    if let Some(c) = v.iter().find(|c| c.is_control()) {
        return Err(format!("--digit-chars に制御文字（U+{:04X}）があります", *c as u32));
    }
    for (i, c) in v.iter().enumerate() {
        if v[..i].contains(c) {
            return Err(format!("--digit-chars の字「{c}」が重なっています"));
        }
    }
    if v.iter().all(|&c| is_space(c)) {
        return Err("--digit-chars が空白だけです".into());
    }
    Ok(v)
}

/// metadata に書く字の列（空白は U+0020・U+3000 と書く）
pub fn chars_label(v: &[char]) -> String {
    v.iter().filter(|&&c| !is_whole(c)).map(|&c| if is_space(c) { format!("U+{:04X}", c as u32) } else { c.to_string() }).collect::<Vec<_>>().join("")
}

/// 数字 1 字の字形
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    /// 輪郭（閉じた折れ線。最後の点から最初の点へ戻る辺は書かない）
    pub contours: Vec<Vec<(f64, f64)>>,
    /// 箱の半分の幅（字の高さの最大を 2 としたとき）
    pub hw: f64,
}

/// 0〜9 の字形の表（フォントと曲線を分ける数ごとに作る。`Target` が持つ）。
/// 文字の格子（GDR-FIT-019）では `--digit-chars` の字の表で、字の番号は `--digit-chars` の何番目か
#[derive(Clone, Debug, PartialEq)]
pub struct Glyphs {
    pub g: Vec<Glyph>,
    pub font: String,
    pub curve: usize,
    /// 字（数字なら '0'〜'9'）
    pub chars: Vec<char>,
    /// 文字の格子か（字の枠の位置のまま置く・字形の id は kc）
    pub cell: bool,
    /// 送り幅がフォントの大きさの 0.75 倍以上（テキストの空白を全角にする。GDR-IO-026）
    pub wide: bool,
}

/// src の区切りの部品（GDR-FIT-023）: 1 字ずつの字か、丸ごと 1 つの字形にする塊か、画像の形（GDR-FIT-024。
/// key は同じ画像を 1 種にする鍵、label は台本のラベル、輪郭は外接の箱の真ん中が原点・高さ 2 に整えたもの）
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Char(char),
    Whole(String),
    Image { key: String, label: String, contours: Vec<Vec<(f64, f64)>>, hw: f64 },
}

/// 文の順の字形と並び（GDR-FIT-020・GDR-FIT-021）
pub struct TextOrder {
    pub glyphs: Glyphs,
    /// 文の字の並び（字の番号）
    pub seq: Vec<u8>,
    /// 置けない字と出た数
    pub skipped: Vec<(char, usize)>,
    /// 字の種類が 255 を超えて文を切ったか
    pub cut: bool,
    /// 丸ごとの字形（GDR-FIT-022）の字の番号（wholes の順。置ける字がなければ None）
    pub whole: Vec<Option<u8>>,
    /// 丸ごとの字形にした字の並び（wholes。私用領域の印の字 U+F0000 + i が i 番目。台本のラベル。GDR-ANIM-040）
    pub wholes: Vec<String>,
}

/// Swift の層の列（F の行の上の高さと下の深さ・字の列）
type RawText = (Option<(f64, f64)>, Vec<RawGlyph>);

/// Swift の層の列から読んだ 1 字（送り幅と、フォントの座標の輪郭）
#[derive(Clone)]
struct RawGlyph {
    adv: Option<f64>,
    contours: Vec<Vec<(f64, f64)>>,
}

/// 字の高さを 2 にしたときの座標の丸め（0.001）
fn r3(v: f64) -> f64 {
    let r = (v * 1000.0).round() / 1000.0;
    if r == 0.0 { 0.0 } else { r }
}

impl Glyphs {
    /// フォントから 0〜9 の字形を取る
    pub fn load(font: &str, curve: usize) -> Result<Glyphs, String> {
        let text = crate::platform::glyph_outline(font, "0123456789")?;
        Glyphs::parse(&text, font, curve)
    }

    /// フォントから `--digit-chars` の字形を取る（grid なら文字の格子 GDR-FIT-019・ほかは文字の図形 GDR-FIT-020）
    pub fn load_chars(font: &str, curve: usize, chars: &[char], grid: bool) -> Result<Glyphs, String> {
        let s: String = chars.iter().collect();
        let text = crate::platform::glyph_outline(font, &s)?;
        Glyphs::parse_chars(&text, font, curve, chars, grid)
    }

    /// 文の順（GDR-FIT-020）: 文の字の組の字形と、文の字の並び（字の番号）。空白・改行・制御文字は黙って飛ばし、
    /// 置けない字（フォントに字形がない・輪郭がない・送り幅が 0）は飛ばして（字, 出た数）で返す。置ける字がなければ・255 種を超えれば誤り
    pub fn load_text(font: &str, curve: usize, text: &str) -> Result<TextOrder, String> {
        Glyphs::load_text_whole(font, curve, text, &[])
    }

    /// load_text に、空白の字（半角・全角の空白。輪郭なし・送り幅だけの字。並びには入れない）を表に足す（文のブロック・文の順の格子。GDR-FIT-027・028）
    pub fn load_text_blanks(font: &str, curve: usize, text: &str) -> Result<TextOrder, String> {
        let uniq0 = text_chars(text);
        if uniq0.is_empty() {
            return Err("文の順の文に置く字がありません（空白と改行だけ）".into());
        }
        let mut uniq = uniq0;
        uniq.extend([' ', '\u{3000}']);
        let s: String = uniq.iter().collect();
        let out = crate::platform::glyph_outline(font, &s)?;
        Glyphs::parse_text_as(&out, font, curve, text, &uniq, &[], true)
    }

    /// load_text に、丸ごと 1 つの字形にする字の並び wholes（顔文字。GDR-FIT-022）を足す。丸ごとの字形は字の表の後ろに足し、番号は TextOrder.whole
    pub fn load_text_whole(font: &str, curve: usize, text: &str, wholes: &[String]) -> Result<TextOrder, String> {
        let mut all = text.to_string();
        for w in wholes {
            all.push_str(w);
        }
        let uniq = text_chars(&all);
        if text_chars(text).is_empty() {
            return Err("文の順の文に置く字がありません（空白と改行だけ）".into());
        }
        let s: String = uniq.iter().collect();
        let out = crate::platform::glyph_outline(font, &s)?;
        Glyphs::parse_text(&out, font, curve, text, &uniq, wholes)
    }

    /// load_text の読み方（Swift の層の列 out は字の組 uniq の順）
    pub fn parse_text(out: &str, font: &str, curve: usize, text: &str, uniq: &[char], wholes: &[String]) -> Result<TextOrder, String> {
        Glyphs::parse_text_as(out, font, curve, text, uniq, wholes, false)
    }

    /// parse_text の本体。blanks なら、字の組 uniq の空白の字（送り幅のあるもの）を、文の字の後・丸ごとの字形の前に表へ足す（並びには入れない）
    fn parse_text_as(out: &str, font: &str, curve: usize, text: &str, uniq: &[char], wholes: &[String], blanks: bool) -> Result<TextOrder, String> {
        let n = curve.max(1);
        let (frame, raw) = Glyphs::read_raw(out, n)?;
        if raw.len() != uniq.len() {
            return Err(format!("フォント {font} から字の数（{}）だけの字形を取れません（{} 字）", uniq.len(), raw.len()));
        }
        let ok = |g: &RawGlyph| g.adv.is_some_and(|a| a > 0.0) && !g.contours.is_empty();
        // 丸ごとの字形（GDR-FIT-022）: 置ける字の輪郭を送り幅どおり横に並べる（置けない字は飛ばす）
        let by: std::collections::HashMap<char, &RawGlyph> = uniq.iter().copied().zip(raw.iter()).collect();
        let composed: Vec<Option<RawGlyph>> = wholes
            .iter()
            .map(|w| {
                let mut x = 0.0;
                let mut g = RawGlyph { adv: None, contours: Vec::new() };
                for c in w.chars() {
                    let Some(r) = by.get(&c).filter(|r| ok(r)) else { continue };
                    g.contours.extend(r.contours.iter().map(|cs| cs.iter().map(|p| (p.0 + x, p.1)).collect::<Vec<_>>()));
                    x += r.adv.unwrap_or(0.0);
                }
                (x > 0.0).then_some(RawGlyph { adv: Some(x), ..g })
            })
            .collect();
        let nwhole = composed.iter().filter(|c| c.is_some()).count();
        let (mut kc, mut kr, mut bad) = (Vec::new(), Vec::new(), Vec::new());
        let mut sp: Vec<(char, RawGlyph)> = Vec::new();
        for (&c, g) in uniq.iter().zip(raw) {
            if is_space(c) {
                if blanks && g.adv.is_some_and(|a| a > 0.0) {
                    sp.push((c, RawGlyph { contours: Vec::new(), ..g }));
                }
                continue;
            }
            if ok(&g) {
                kc.push(c);
                kr.push(g);
            } else {
                bad.push(c);
            }
        }
        if kc.is_empty() {
            return Err(format!("文の順の文に、フォント {font} で置ける字がありません"));
        }
        // 255 種を超えたら、256 種目の字が初めて出た所で文を切る（GDR-FIT-021。字の組は初めて出た順なので、その手前の字は 255 種に入る）。
        // 丸ごとの字形の分は先に取っておく（GDR-FIT-022）
        let limit = 255 - (nwhole + sp.len()).min(255);
        let cut = kc.get(limit).copied();
        kc.truncate(limit);
        kr.truncate(limit);
        let nchars = kc.len();
        for (c, g) in sp {
            kc.push(c);
            kr.push(g);
        }
        let mut whole = Vec::new();
        for (i, c) in composed.into_iter().enumerate() {
            whole.push(c.map(|g| {
                kc.push(char::from_u32(0xF0000 + i as u32).unwrap());
                kr.push(g);
                (kc.len() - 1) as u8
            }));
        }
        let text = match cut {
            Some(c) => &text[..text.find(c).unwrap_or(text.len())],
            None => text,
        };
        let g = Glyphs::from_raw(frame, kr, font, n, &kc, false)?;
        let idx: std::collections::HashMap<char, u8> = kc[..nchars].iter().enumerate().map(|(i, &c)| (c, i as u8)).collect();
        let seq: Vec<u8> = text.chars().filter_map(|c| idx.get(&c).copied()).collect();
        let skipped = bad.iter().map(|&b| (b, text.chars().filter(|&c| c == b).count())).filter(|x| x.1 > 0).collect();
        Ok(TextOrder { glyphs: g, seq, skipped, cut: cut.is_some(), whole, wholes: wholes.to_vec() })
    }

    /// src の区切り（GDR-FIT-023）の字形と並び: 1 字の字と丸ごとの塊を、src に初めて出た順に 1 つの表に並べる。
    /// 塊は置ける字の輪郭を送り幅どおり横に並べ、空白は送り幅だけ空ける（輪郭は無い）。置けない字は飛ばして（字, 出た数）で返す。
    /// 種類が 255 を超えたら、256 種目が初めて出る部品の手前で切る。塊の番号は TextOrder.wholes の順（印の字は U+F0000 + i）
    pub fn load_pieces(font: &str, curve: usize, pieces: &[Piece]) -> Result<TextOrder, String> {
        let mut uniq: Vec<char> = Vec::new();
        let mut add = |c: char| {
            if !uniq.contains(&c) {
                uniq.push(c);
            }
        };
        for p in pieces {
            match p {
                Piece::Char(c) if is_text_char(*c) => add(*c),
                Piece::Char(_) => {}
                Piece::Whole(w) => {
                    for c in w.chars().filter(|c| !c.is_control()) {
                        add(c);
                    }
                    if w.chars().any(|c| c.is_whitespace()) {
                        add(' ');
                    }
                }
                Piece::Image { .. } => {}
            }
        }
        let images = pieces.iter().any(|p| matches!(p, Piece::Image { .. }));
        if !images && uniq.iter().all(|&c| !is_text_char(c)) {
            return Err("文の順の文に置く字がありません（空白と改行だけ）".into());
        }
        // 字が無ければフォントを読まない（画像だけ。font が空ならフォントを使わない。GDR-FIT-024）
        let out = if uniq.is_empty() {
            if !font.is_empty() {
                crate::platform::glyph_outline(font, "0")?;
            }
            String::new()
        } else {
            crate::platform::glyph_outline(font, &uniq.iter().collect::<String>())?
        };
        Glyphs::parse_pieces(&out, font, curve, &uniq, pieces)
    }

    /// load_pieces の読み方（Swift の層の列 out は字の組 uniq の順）
    pub fn parse_pieces(out: &str, font: &str, curve: usize, uniq: &[char], pieces: &[Piece]) -> Result<TextOrder, String> {
        let n = curve.max(1);
        let (frame, raw) = Glyphs::read_raw(out, n)?;
        if raw.len() != uniq.len() {
            return Err(format!("フォント {font} から字の数（{}）だけの字形を取れません（{} 字）", uniq.len(), raw.len()));
        }
        let ok = |g: &RawGlyph| g.adv.is_some_and(|a| a > 0.0) && !g.contours.is_empty();
        let by: std::collections::HashMap<char, &RawGlyph> = uniq.iter().copied().zip(raw.iter()).collect();
        // 空白の送り幅（取れなければ半角の空白の幅・それも無ければ字の枠の高さの 0.3）
        let space0 = by.get(&' ').and_then(|g| g.adv).filter(|&a| a > 0.0).or(frame.map(|(a, d)| 0.3 * (a + d))).unwrap_or(0.0);
        let mut bad: Vec<(char, usize)> = Vec::new();
        let mut miss = |c: char| match bad.iter_mut().find(|b| b.0 == c) {
            Some(b) => b.1 += 1,
            None => bad.push((c, 1)),
        };
        // 種類（1 字の字か塊の中身）と字形
        let (mut kinds, mut kr): (Vec<Piece>, Vec<RawGlyph>) = (Vec::new(), Vec::new());
        let (mut seq, mut cut) = (Vec::new(), false);
        for p in pieces {
            let (key, g) = match p {
                Piece::Char(c) if !is_text_char(*c) => continue,
                Piece::Char(c) => match by.get(c).filter(|g| ok(g)) {
                    Some(g) => (p.clone(), (*g).clone()),
                    None => {
                        miss(*c);
                        continue;
                    }
                },
                Piece::Whole(w) => {
                    let (mut x, mut body) = (0.0, String::new());
                    let mut g = RawGlyph { adv: None, contours: Vec::new() };
                    for c in w.chars().filter(|c| !c.is_control()) {
                        if c.is_whitespace() {
                            x += by.get(&c).and_then(|g| g.adv).filter(|&a| a > 0.0).unwrap_or(space0);
                            body.push(c);
                            continue;
                        }
                        let Some(r) = by.get(&c).filter(|r| ok(r)) else {
                            miss(c);
                            continue;
                        };
                        g.contours.extend(r.contours.iter().map(|cs| cs.iter().map(|q| (q.0 + x, q.1)).collect::<Vec<_>>()));
                        x += r.adv.unwrap_or(0.0);
                        body.push(c);
                    }
                    if g.contours.is_empty() {
                        continue;
                    }
                    (Piece::Whole(body.trim().to_string()), RawGlyph { adv: Some(x), ..g })
                }
                // 画像の形はもう高さ 2 に整えてある（字の枠を通さない）。表の上では輪郭なしの仮の字で場所を取る
                Piece::Image { key, label, contours, hw } => (Piece::Image { key: key.clone(), label: label.clone(), contours: contours.clone(), hw: *hw }, RawGlyph { adv: None, contours: Vec::new() }),
            };
            let same = |q: &Piece| match (q, &key) {
                (Piece::Image { key: a, .. }, Piece::Image { key: b, .. }) => a == b,
                _ => *q == key,
            };
            let k = match kinds.iter().position(same) {
                Some(k) => k,
                None if kinds.len() == 255 => {
                    cut = true;
                    break;
                }
                None => {
                    kinds.push(key);
                    kr.push(g);
                    kinds.len() - 1
                }
            };
            seq.push(k as u8);
        }
        if kinds.is_empty() {
            return Err(format!("文の順の文に、フォント {font} で置ける字がありません"));
        }
        // 印の字: 塊と画像は私用領域の字（ラベルは wholes の順）
        let mut wholes = Vec::new();
        let kc: Vec<char> = kinds
            .iter()
            .map(|k| match k {
                Piece::Char(c) => *c,
                Piece::Whole(w) | Piece::Image { label: w, .. } => {
                    wholes.push(w.clone());
                    char::from_u32(0xF0000 + wholes.len() as u32 - 1).unwrap()
                }
            })
            .collect();
        // 字と塊はフォントの枠で整え、画像は整えた形をそのまま、表の順に並べる
        let text_at: Vec<usize> = (0..kinds.len()).filter(|&i| !matches!(kinds[i], Piece::Image { .. })).collect();
        let mut g = if text_at.is_empty() {
            Glyphs { g: Vec::new(), font: font.to_string(), curve: n, chars: Vec::new(), cell: true, wide: false }
        } else {
            let kr: Vec<RawGlyph> = text_at.iter().map(|&i| kr[i].clone()).collect();
            let kc: Vec<char> = text_at.iter().map(|&i| kc[i]).collect();
            Glyphs::from_raw(frame, kr, font, n, &kc, false)?
        };
        let mut text_g = std::mem::take(&mut g.g).into_iter();
        g.g = kinds
            .iter()
            .map(|k| match k {
                Piece::Image { contours, hw, .. } => Glyph { contours: contours.clone(), hw: *hw },
                _ => text_g.next().expect("字の字形の数"),
            })
            .collect();
        g.chars = kc;
        let whole = (0..wholes.len()).map(|i| g.chars.iter().position(|&c| c as u32 == 0xF0000 + i as u32).map(|p| p as u8)).collect();
        Ok(TextOrder { glyphs: g, seq, skipped: bad, cut, whole, wholes })
    }

    /// Swift の層の列を字ごとに読む（曲線は n 等分の折れ線。F の行の上の高さと下の深さも返す）
    fn read_raw(text: &str, n: usize) -> Result<RawText, String> {
        let mut frame = None;
        let mut raw: Vec<RawGlyph> = Vec::new();
        let mut cur: Vec<(f64, f64)> = Vec::new();
        let close = |cur: &mut Vec<(f64, f64)>, g: &mut RawGlyph| {
            if cur.len() >= 3 {
                g.contours.push(std::mem::take(cur));
            } else {
                cur.clear();
            }
        };
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let Some(&op) = f.first() else { continue };
            let v: Vec<f64> = f[1..].iter().filter_map(|s| s.parse().ok()).collect();
            let bad = || format!("字の輪郭が読めません: {line}");
            let last = |cur: &Vec<(f64, f64)>| cur.last().copied().ok_or_else(bad);
            match op {
                "F" if v.len() == 2 => frame = Some((v[0], v[1])),
                "G" => {
                    if let Some(g) = raw.last_mut() {
                        close(&mut cur, g);
                    }
                    raw.push(RawGlyph { adv: None, contours: Vec::new() });
                }
                "A" if v.len() == 1 => raw.last_mut().ok_or_else(bad)?.adv = Some(v[0]),
                "M" if v.len() == 2 => {
                    let g = raw.last_mut().ok_or_else(bad)?;
                    close(&mut cur, g);
                    cur.push((v[0], v[1]));
                }
                "L" if v.len() == 2 => {
                    last(&cur)?;
                    cur.push((v[0], v[1]));
                }
                "Q" if v.len() == 4 => {
                    let p0 = last(&cur)?;
                    for i in 1..=n {
                        let t = i as f64 / n as f64;
                        let u = 1.0 - t;
                        cur.push((u * u * p0.0 + 2.0 * u * t * v[0] + t * t * v[2], u * u * p0.1 + 2.0 * u * t * v[1] + t * t * v[3]));
                    }
                }
                "C" if v.len() == 6 => {
                    let p0 = last(&cur)?;
                    for i in 1..=n {
                        let t = i as f64 / n as f64;
                        let u = 1.0 - t;
                        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                        cur.push((a * p0.0 + b * v[0] + c * v[2] + d * v[4], a * p0.1 + b * v[1] + c * v[3] + d * v[5]));
                    }
                }
                "Z" => {
                    let g = raw.last_mut().ok_or_else(bad)?;
                    close(&mut cur, g);
                }
                _ => return Err(bad()),
            }
        }
        if let Some(g) = raw.last_mut() {
            close(&mut cur, g);
        }
        Ok((frame, raw))
    }

    /// Swift の層の輪郭の列を読む（書式は platform/swift/Glyph.swift の頭）。0〜9 の字を、字の箱の真ん中に置く（F・A の行は読まない）
    pub fn parse(text: &str, font: &str, curve: usize) -> Result<Glyphs, String> {
        let n = curve.max(1);
        let (_, raw) = Glyphs::read_raw(text, n)?;
        let raw: Vec<Vec<Vec<(f64, f64)>>> = raw.into_iter().map(|g| g.contours).collect();
        if raw.len() != 10 || raw.iter().any(|g| g.is_empty()) {
            return Err(format!("フォント {font} から 0〜9 の字形を取れません"));
        }
        // 字ごとの箱と、高さの最大
        let boxes: Vec<[f64; 4]> = raw
            .iter()
            .map(|g| {
                let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
                for &(x, y) in g.iter().flatten() {
                    b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
                }
                b
            })
            .collect();
        let hmax = boxes.iter().map(|b| b[3] - b[1]).fold(0.0, f64::max);
        if !(hmax > 0.0) {
            return Err(format!("フォント {font} の数字の高さが 0 です"));
        }
        let k = 2.0 / hmax;
        let g = raw
            .iter()
            .zip(&boxes)
            .map(|(cs, b)| {
                let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
                let contours: Vec<Vec<(f64, f64)>> = cs
                    .iter()
                    .map(|c| {
                        let mut out: Vec<(f64, f64)> = Vec::with_capacity(c.len());
                        for &(x, y) in c {
                            let p = (r3((x - cx) * k), r3(-(y - cy) * k));
                            if out.last() != Some(&p) {
                                out.push(p);
                            }
                        }
                        while out.len() > 1 && out.first() == out.last() {
                            out.pop();
                        }
                        out
                    })
                    .filter(|c| c.len() >= 3)
                    .collect();
                let hw = contours.iter().flatten().map(|p| p.0.abs()).fold(0.0, f64::max);
                Glyph { contours, hw }
            })
            .collect();
        Ok(Glyphs { g, font: font.to_string(), curve: n, chars: ('0'..='9').collect(), cell: false, wide: false })
    }

    /// 文字の格子の字形（GDR-FIT-019）: 字の枠（横 0〜送り幅・縦は下の深さ〜上の高さ）の真ん中を原点にし、枠の高さを 2 に縮める（字は枠の中の位置のまま）。
    /// 空白（U+0020・U+3000）は輪郭なし・送り幅の検査から外す。ほかの字は輪郭があり、送り幅がすべて同じ
    /// 格子でない（grid が false。文字の図形 GDR-FIT-020）ときは、字ごとの送り幅の枠の真ん中を原点にし、箱が墨を含むようにする（from_raw）
    pub fn parse_chars(text: &str, font: &str, curve: usize, chars: &[char], grid: bool) -> Result<Glyphs, String> {
        let n = curve.max(1);
        let (frame, raw) = Glyphs::read_raw(text, n)?;
        if raw.len() != chars.len() {
            return Err(format!("フォント {font} から字の数（{}）だけの字形を取れません（{} 字。結合した字は使えません）", chars.len(), raw.len()));
        }
        if let Some((c, _)) = chars.iter().zip(&raw).find(|(_, g)| g.adv.is_none()) {
            return Err(format!("フォント {font} に字「{c}」がありません"));
        }
        Glyphs::from_raw(frame, raw, font, n, chars, grid)
    }

    /// 字の列から字形の表を作る（parse_chars・parse_text）
    fn from_raw(frame: Option<(f64, f64)>, raw: Vec<RawGlyph>, font: &str, n: usize, chars: &[char], grid: bool) -> Result<Glyphs, String> {
        if raw.len() != chars.len() {
            return Err(format!("フォント {font} から字の数（{}）だけの字形を取れません（{} 字。結合した字は使えません）", chars.len(), raw.len()));
        }
        let (asc, desc) = frame.ok_or_else(|| format!("フォント {font} の字の枠を取れません"))?;
        let hgt = asc + desc;
        if hgt.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return Err(format!("フォント {font} の字の枠の高さが 0 です"));
        }
        let mut adv: Option<(char, f64)> = None;
        for (&c, g) in chars.iter().zip(&raw) {
            if is_space(c) {
                continue;
            }
            if g.contours.is_empty() {
                return Err(format!("フォント {font} の字「{c}」に輪郭がありません"));
            }
            let a = g.adv.ok_or_else(|| format!("フォント {font} の字「{c}」の送り幅を取れません"))?;
            match adv {
                None => adv = Some((c, a)),
                Some((c0, a0)) if grid && (a - a0).abs() > 0.01 => {
                    return Err(format!("文字の格子の字は送り幅がすべて同じです（「{c0}」は {}・「{c}」は {}）。等幅のフォントか、全角の字だけにしてください", r3(a0), r3(a)));
                }
                _ => {}
            }
        }
        let a = adv.map(|x| x.1).ok_or("--digit-chars が空白だけです")?;
        if !grid {
            return Ok(Glyphs::free_frames(&raw, font, n, chars, asc, desc));
        }
        let k = 2.0 / hgt;
        let (cx, cy) = (a / 2.0, (asc - desc) / 2.0);
        let hw = r3(a / hgt);
        let g = raw
            .iter()
            .map(|g| {
                let contours: Vec<Vec<(f64, f64)>> = g
                    .contours
                    .iter()
                    .map(|c| {
                        let mut out: Vec<(f64, f64)> = Vec::with_capacity(c.len());
                        for &(x, y) in c {
                            let p = (r3((x - cx) * k), r3(-(y - cy) * k));
                            if out.last() != Some(&p) {
                                out.push(p);
                            }
                        }
                        while out.len() > 1 && out.first() == out.last() {
                            out.pop();
                        }
                        out
                    })
                    .filter(|c| c.len() >= 3)
                    .collect();
                Glyph { contours, hw }
            })
            .collect();
        Ok(Glyphs { g, font: font.to_string(), curve: n, chars: chars.to_vec(), cell: true, wide: a >= 750.0 })
    }

    /// 文字の図形の字形（GDR-FIT-020）: 字ごとの枠（横 0〜その字の送り幅）の真ん中を原点にし、枠の高さを 2 に縮める。
    /// 墨が上下の ±1 から出る字があれば、全部の字を同じ率でさらに縮める。箱の幅 hw は「枠の半分の幅」と「墨の端」の大きい方（箱が墨を含む）
    fn free_frames(raw: &[RawGlyph], font: &str, n: usize, chars: &[char], asc: f64, desc: f64) -> Glyphs {
        let cy = (asc - desc) / 2.0;
        let k0 = 2.0 / (asc + desc);
        let ymax = raw.iter().flat_map(|g| g.contours.iter().flatten()).map(|p| ((p.1 - cy) * k0).abs()).fold(0.0, f64::max);
        let k = k0 / ymax.max(1.0);
        let g = raw
            .iter()
            .map(|g| {
                let a = g.adv.unwrap_or(0.0);
                let cx = a / 2.0;
                let contours: Vec<Vec<(f64, f64)>> = g
                    .contours
                    .iter()
                    .map(|c| {
                        let mut out: Vec<(f64, f64)> = Vec::with_capacity(c.len());
                        for &(x, y) in c {
                            let p = (r3((x - cx) * k), r3(-(y - cy) * k));
                            if out.last() != Some(&p) {
                                out.push(p);
                            }
                        }
                        while out.len() > 1 && out.first() == out.last() {
                            out.pop();
                        }
                        out
                    })
                    .filter(|c| c.len() >= 3)
                    .collect();
                let ink = contours.iter().flatten().map(|p| p.0.abs()).fold(0.0, f64::max);
                Glyph { hw: r3(cx * k).max(ink), contours }
            })
            .collect();
        let wide = raw.iter().filter_map(|g| g.adv).fold(0.0, f64::max) >= 750.0;
        Glyphs { g, font: font.to_string(), curve: n, chars: chars.to_vec(), cell: true, wide }
    }

    /// 字 d が空白か（文字の格子の空白の字。置かない）
    pub fn is_blank(&self, d: u8) -> bool {
        self.cell && is_space(self.chars[d as usize])
    }

    /// 字形の id の頭（数字は kd・文字の格子は kc。GDR-FIT-019）
    pub fn id(&self) -> &'static str {
        if self.cell { "kc" } else { "kd" }
    }

    /// 字 d の SVG の path の d（M・L・Z の折れ線だけ）
    pub fn path(&self, d: usize) -> String {
        let mut s = String::new();
        for c in &self.g[d].contours {
            for (i, &(x, y)) in c.iter().enumerate() {
                write!(s, "{}{} {}", if i == 0 { "M" } else { "L" }, num3(x), num3(y)).unwrap();
            }
            s.push('Z');
        }
        s
    }
}

/// 小数 3 桁まで（末尾の 0 は書かない）
fn num3(v: f64) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

impl Glyphs {
    /// 字 d の墨の面積（字の高さを 2 にしたとき。非零の巻き数で 1000 本の線を数える）
    pub fn ink(&self, d: usize) -> f64 {
        let ed = edges(&self.g[d], 0.0, 0.0, 1.0, 0.0);
        let (mut xs, mut iv) = (Vec::new(), Vec::new());
        const N: usize = 1000;
        let mut a = 0.0;
        for k in 0..N {
            iv.clear();
            spans(&ed, -1.0 + 2.0 * (k as f64 + 0.5) / N as f64, &mut xs, &mut iv);
            a += iv.iter().map(|v| v.1 - v.0).sum::<f64>() * 2.0 / N as f64;
        }
        a
    }
}

/// 字 d の辺を、中心 (x, y)・大きさ s（字の高さの半分）・向き a に置いたときの辺の列 [(x0, y0, x1, y1)]
pub fn edges(g: &Glyph, x: f64, y: f64, s: f64, a: f64) -> Vec<(f64, f64, f64, f64)> {
    let (si, co) = a.sin_cos();
    let tf = |p: (f64, f64)| (x + s * (p.0 * co - p.1 * si), y + s * (p.0 * si + p.1 * co));
    let mut out = Vec::with_capacity(g.contours.iter().map(|c| c.len()).sum());
    for c in &g.contours {
        let mut prev = tf(*c.last().unwrap());
        for &p in c {
            let q = tf(p);
            out.push((prev.0, prev.1, q.0, q.1));
            prev = q;
        }
    }
    out
}

/// 高さ yc の線が、辺の列で囲まれた所（非零の巻き数）を覆う x の区間を out に足す。
/// 交わりは半開き（頂点で二重に数えない）で、巻き数が 0 から外れた所から 0 に戻る所までを 1 つの区間にまとめる（区間は重ならない）
pub fn spans(edges: &[(f64, f64, f64, f64)], yc: f64, xs: &mut Vec<(f64, i32)>, out: &mut Vec<(f64, f64)>) {
    xs.clear();
    for &(x0, y0, x1, y1) in edges {
        if (y0 <= yc) != (y1 <= yc) {
            let x = x0 + (yc - y0) * (x1 - x0) / (y1 - y0);
            xs.push((x, if y1 > y0 { 1 } else { -1 }));
        }
    }
    xs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut wn = 0;
    let mut start = 0.0;
    for &(x, d) in xs.iter() {
        let before = wn;
        wn += d;
        if before == 0 && wn != 0 {
            start = x;
        } else if before != 0 && wn == 0 && x > start {
            out.push((start, x));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square_ring() -> String {
        // 10 字とも「外の四角と、逆向きの内の四角（穴）」。曲線を 1 つ含める
        let mut s = String::new();
        for d in 0..10 {
            writeln!(s, "G {d}\nM 0 0\nL 100 0\nL 100 200\nQ 50 200 0 200\nZ\nM 25 50\nL 25 150\nL 75 150\nL 75 50\nZ").unwrap();
        }
        s
    }

    #[test]
    fn parses_and_normalizes() {
        let g = Glyphs::parse(&square_ring(), "test", 4).unwrap();
        assert_eq!(g.g.len(), 10);
        let g0 = &g.g[0];
        assert_eq!(g0.contours.len(), 2);
        assert!((g0.hw - 0.5).abs() < 1e-12);
        // 高さ 200 → 2。y は下向き（フォントの y = 0 は下の端 → +1）
        assert_eq!(g0.contours[0][0], (-0.5, 1.0));
        assert!(g.path(0).starts_with("M-0.5 1L0.5 1L0.5 -1"));
        assert!(Glyphs::parse("G 0\nM 0 0\nL 1 0\nL 0 1\nZ", "test", 4).is_err());
        assert!(Glyphs::parse("G 0\nX 1", "test", 4).is_err());
    }

    #[test]
    fn spans_use_nonzero_winding() {
        let mut xs = Vec::new();
        let mut out = Vec::new();
        // 穴（逆向き）: 外 0..10・内 3..7 → 2 つの区間
        let sq = |x0: f64, x1: f64, rev: bool| {
            let mut p = vec![(x0, 0.0), (x1, 0.0), (x1, 10.0), (x0, 10.0)];
            if rev {
                p.reverse();
            }
            Glyph { contours: vec![p], hw: 0.0 }
        };
        let both = |a: &Glyph, b: &Glyph| {
            let mut e = edges(a, 0.0, 0.0, 1.0, 0.0);
            e.extend(edges(b, 0.0, 0.0, 1.0, 0.0));
            e
        };
        spans(&both(&sq(0.0, 10.0, false), &sq(3.0, 7.0, true)), 5.0, &mut xs, &mut out);
        assert_eq!(out, vec![(0.0, 3.0), (7.0, 10.0)]);
        // 同じ向きの入れ子: 1 つの区間（偶奇なら穴になってしまう）
        out.clear();
        spans(&both(&sq(0.0, 10.0, false), &sq(3.0, 7.0, false)), 5.0, &mut xs, &mut out);
        assert_eq!(out, vec![(0.0, 10.0)]);
        // 重なる輪郭: 0..6 と 4..10 → 0..10 の 1 つ（二重に数えない）
        out.clear();
        spans(&both(&sq(0.0, 6.0, false), &sq(4.0, 10.0, false)), 5.0, &mut xs, &mut out);
        assert_eq!(out, vec![(0.0, 10.0)]);
    }

    /// 文字の格子の字形（GDR-FIT-019）: 字の枠の位置のまま・空白は送り幅の検査から外す・送り幅が違えば誤り
    #[test]
    fn parses_chars_in_frame() {
        // 枠: 上の高さ 800・下の深さ 200（高さ 1000）・送り幅 1000。＿ は下の端・ー は真ん中の横棒・全角の空白は輪郭なし（半角の幅 333）
        let sq = |x0: f64, y0: f64, x1: f64, y1: f64| format!("M {x0} {y0}\nL {x1} {y0}\nL {x1} {y1}\nL {x0} {y1}\nZ\n");
        let text = format!("F 800 200\nG ＿\nA 1000\n{}G ー\nA 1000\n{}G  \nA 333\n", sq(0.0, -200.0, 1000.0, -150.0), sq(100.0, 275.0, 900.0, 325.0));
        let g = Glyphs::parse_chars(&text, "F", 1, &['＿', 'ー', '\u{3000}'], true).unwrap();
        assert!(g.cell && g.wide && g.is_blank(2) && !g.is_blank(0));
        assert_eq!(g.id(), "kc");
        // 枠の真ん中は (500, 300)、高さを 2 に縮める: ＿ は y 0.9〜1（下向き）、ー は y −0.05〜0.05
        let ys = |d: usize| g.g[d].contours[0].iter().map(|p| p.1).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)));
        assert_eq!(ys(0), (0.9, 1.0));
        assert_eq!(ys(1), (-0.05, 0.05));
        assert!(g.g.iter().all(|x| x.hw == 1.0));
        assert!(g.g[2].contours.is_empty());
        // 送り幅の違う字は誤り
        let bad = format!("F 800 200\nG ＿\nA 1000\n{}G a\nA 600\n{}", sq(0.0, -200.0, 1000.0, -150.0), sq(0.0, 0.0, 500.0, 500.0));
        assert!(Glyphs::parse_chars(&bad, "F", 1, &['＿', 'a'], true).unwrap_err().contains("送り幅"));
        // 字の数が合わない・空白でない字に輪郭がない
        assert!(Glyphs::parse_chars(&text, "F", 1, &['＿', 'ー'], true).unwrap_err().contains("字の数"));
        let nolines = "F 800 200\nG x\nA 1000\n";
        assert!(Glyphs::parse_chars(nolines, "F", 1, &['x'], true).unwrap_err().contains("輪郭がありません"));
        // 数字の読み方は F・A の行を読み飛ばす
        assert!(Glyphs::parse("F 1 1\nG 0\nA 5\n", "F", 1).is_err());
    }

    /// 文字の図形の字形（GDR-FIT-020）: 字ごとの枠の真ん中・箱が墨を含む・墨が上下に出れば全体を縮める
    #[test]
    fn parses_free_chars() {
        let sq = |x0: f64, y0: f64, x1: f64, y1: f64| format!("M {x0} {y0}\nL {x1} {y0}\nL {x1} {y1}\nL {x0} {y1}\nZ\n");
        // 全角（送り幅 1000）と半角（500）。半角の字は自分の枠の真ん中に置かれる
        let text = format!("F 800 200\nG あ\nA 1000\n{}G !\nA 500\n{}", sq(100.0, 0.0, 900.0, 700.0), sq(200.0, 0.0, 300.0, 700.0));
        let g = Glyphs::parse_chars(&text, "F", 1, &['あ', '!'], false).unwrap();
        let xs = |d: usize| g.g[d].contours[0].iter().map(|p| p.0).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        assert_eq!(xs(1), (-0.1, 0.1));
        assert_eq!((g.g[0].hw, g.g[1].hw), (1.0, 0.5));
        // 格子では送り幅の違いは誤りのまま
        assert!(Glyphs::parse_chars(&text, "F", 1, &['あ', '!'], true).unwrap_err().contains("送り幅"));
        // 墨が横に出る字は箱を墨まで広げ、上に出る字があれば全体を縮める（墨が ±1 に入る）
        let out = format!("F 800 200\nG ─\nA 1000\n{}G ↑\nA 1000\n{}", sq(-100.0, 250.0, 1100.0, 350.0), sq(400.0, 0.0, 600.0, 1300.0));
        let g = Glyphs::parse_chars(&out, "F", 1, &['─', '↑'], false).unwrap();
        for d in 0..2 {
            let ink = g.g[d].contours.iter().flatten().fold((0.0f64, 0.0f64), |(a, b), p| (a.max(p.0.abs()), b.max(p.1.abs())));
            assert!(ink.0 <= g.g[d].hw && ink.1 <= 1.0, "{d}: {ink:?} {}", g.g[d].hw);
        }
        // 上に出る ↑ で全体を半分に縮め、─ の箱は枠の半分（0.5）でなく墨の端（0.6）
        assert_eq!((g.g[0].hw, g.g[1].hw), (0.6, 0.5));
        // フォントにない字（G だけ）は誤り
        assert!(Glyphs::parse_chars("F 800 200\nG x\n", "F", 1, &['x'], false).unwrap_err().contains("ありません"));
    }

    /// 文の順（GDR-FIT-020）: 字の組は初めて出た順・空白は黙って飛ばす・置けない字は飛ばして数える・並びは文の順
    #[test]
    fn parses_text_order() {
        assert_eq!(text_chars("がん ばれ\nがん\tば"), vec!['が', 'ん', 'ば', 'れ']);
        let sq = "M 0 0\nL 500 0\nL 500 500\nZ\n";
        // 「が」は字形あり・「😀」はフォントにない・「ん」は送り幅 0
        let out = format!("F 800 200\nG が\nA 1000\n{sq}G 😀\nG ん\nA 0\n{sq}");
        let TextOrder { glyphs: g, seq, skipped, cut, .. } = Glyphs::parse_text(&out, "F", 1, "が😀ん が", &['が', '😀', 'ん'], &[]).unwrap();
        assert!(!cut);
        assert_eq!(g.chars, vec!['が']);
        assert_eq!(seq, vec![0, 0]);
        assert_eq!(skipped, vec![('😀', 1), ('ん', 1)]);
        assert!(Glyphs::parse_text("F 800 200\nG 😀\n", "F", 1, "😀", &['😀'], &[]).err().unwrap().contains("置ける字がありません"));
        // 256 種目の字が初めて出た所で切る
        let chars: Vec<char> = (0..260u32).map(|i| char::from_u32(0x4E00 + i).unwrap()).collect();
        let text: String = chars.iter().chain(chars.iter()).collect();
        let out256: String = std::iter::once("F 800 200\n".to_string()).chain(chars.iter().map(|c| format!("G {c}\nA 1000\n{sq}"))).collect();
        let t = Glyphs::parse_text(&out256, "F", 1, &text, &chars, &[]).unwrap();
        assert!(t.cut && t.glyphs.chars.len() == 255 && t.seq.len() == 255);
    }

    /// 丸ごとの字形（GDR-FIT-022）: 字を送り幅どおり横に並べ、表の末尾に。置けない字は飛ばす・字の組の印は digit-chars に出さない
    #[test]
    fn composes_whole_glyphs() {
        let sq = |x0: f64| format!("M {x0} 0\nL {} 0\nL {} 500\nZ\n", x0 + 400.0, x0 + 400.0);
        let out = format!("F 800 200\nG (\nA 500\n{}G ω\nA 1000\n{}G ✧\nG )\nA 500\n{}", sq(0.0), sq(100.0), sq(0.0));
        let t = Glyphs::parse_text(&out, "F", 1, "(ω", &['(', 'ω', '✧', ')'], &["(ω✧)".to_string()]).unwrap();
        assert_eq!(t.seq, vec![0, 1]);
        let w = t.whole[0].unwrap() as usize;
        assert_eq!(w, t.glyphs.g.len() - 1);
        assert!(is_whole(t.glyphs.chars[w]) && !chars_label(&t.glyphs.chars).chars().any(is_whole));
        // 全体の送り幅 2000（( ω ) の 500 + 1000 + 500）の真ん中が原点: 横の比は 1 字の 2 倍
        assert_eq!(t.glyphs.g[w].hw, 2.0);
        let xs: Vec<f64> = t.glyphs.g[w].contours.iter().map(|c| c[0].0).collect();
        assert_eq!(xs, vec![-2.0, -0.8, 1.0]);
        let ink = t.glyphs.g[w].contours.iter().flatten().map(|p| p.0.abs()).fold(0.0, f64::max);
        assert!(ink <= t.glyphs.g[w].hw);
    }

    /// src の区切り（GDR-FIT-023）: 1 字と塊を初めて出た順に 1 つの表に・空白は送り幅だけ・置けない字は飛ばす・同じ塊は 1 種・255 種で切る
    #[test]
    fn pieces_table() {
        let sq = |x0: f64| format!("M {x0} 0\nL {} 0\nL {} 500\nZ\n", x0 + 400.0, x0 + 400.0);
        // 字の組: a・b・空白（送り幅 250・輪郭なし）・x（置けない）
        let out = format!("F 800 200\nG a\nA 500\n{}G b\nA 500\n{}G  \nA 250\nG x\n", sq(0.0), sq(0.0));
        let pieces = [Piece::Char('a'), Piece::Whole("a b".into()), Piece::Whole("ax".into()), Piece::Char('x'), Piece::Whole("a b".into()), Piece::Char('a')];
        let t = Glyphs::parse_pieces(&out, "F", 1, &['a', 'b', ' ', 'x'], &pieces).unwrap();
        assert_eq!(t.seq, vec![0, 1, 2, 1, 0]);
        assert_eq!(t.wholes, vec!["a b".to_string(), "a".to_string()]);
        assert_eq!(t.skipped, vec![('x', 2)]);
        assert!(!t.cut);
        assert_eq!(t.glyphs.chars[0], 'a');
        assert!(is_whole(t.glyphs.chars[1]) && is_whole(t.glyphs.chars[2]));
        // 「a b」の送り幅は 500 + 250 + 500 = 1250（字の枠の高さ 1000 で 2 にすると横の比 1.25）。b の輪郭は 750 から
        assert_eq!(t.glyphs.g[1].hw, 1.25);
        let xs: Vec<f64> = t.glyphs.g[1].contours.iter().map(|c| c[0].0).collect();
        assert_eq!(xs, vec![-1.25, 0.25]);
        // 255 種を超えたら 256 種目の部品の手前で切る
        let chars: Vec<char> = (0..256u32).map(|i| char::from_u32(0x4E00 + i).unwrap()).collect();
        let out256: String = std::iter::once("F 800 200\n".to_string()).chain(chars.iter().map(|c| format!("G {c}\nA 500\n{}", sq(0.0)))).collect();
        let mut ps: Vec<Piece> = chars.iter().map(|&c| Piece::Char(c)).collect();
        ps.insert(1, Piece::Char(chars[0]));
        let t = Glyphs::parse_pieces(&out256, "F", 1, &chars, &ps).unwrap();
        assert!(t.cut && t.glyphs.g.len() == 255 && t.seq.len() == 256);
    }

    #[test]
    fn checks_chars() {
        assert_eq!(parse_chars("／＼　").unwrap(), vec!['／', '＼', '\u{3000}']);
        assert!(parse_chars("").is_err());
        assert!(parse_chars("　 ").unwrap_err().contains("空白だけ"));
        assert!(parse_chars("／／").unwrap_err().contains("重なって"));
        assert!(parse_chars("a\tb").unwrap_err().contains("制御文字"));
        assert!(parse_chars(&"x".repeat(65)).is_err());
        assert_eq!(chars_label(&['／', ' ', '\u{3000}']), "／U+0020U+3000");
    }

    #[test]
    fn loads_font_on_apple() {
        if !crate::platform::AVAILABLE {
            return;
        }
        let g = Glyphs::load("HiraginoSans-W8", 6).unwrap();
        assert!(g.g.iter().all(|d| !d.contours.is_empty() && d.hw > 0.2 && d.hw < 1.0));
        // 0 には穴がある（輪郭が 2 つ）
        assert_eq!(g.g[0].contours.len(), 2);
        assert!(Glyphs::load("NoSuchFont-Zzz", 6).is_err());
        // 文字の格子: 作風 aa の字は HiraginoSans-W3 でどれも送り幅が同じ（全角）。空白は輪郭なし（GDR-FIT-019）
        let c: Vec<char> = "　／＼｜＿ー（）ノ丶ヽ〉〈⌒".chars().collect();
        let g = Glyphs::load_chars("HiraginoSans-W3", 6, &c, true).unwrap();
        assert!(g.wide && g.is_blank(0) && g.g[0].contours.is_empty() && g.g[1..].iter().all(|x| !x.contours.is_empty()));
        assert!(Glyphs::load_chars("HiraginoSans-W3", 6, &['／', '∨'], true).unwrap_err().contains("送り幅"));
    }
}
