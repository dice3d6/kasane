//! 数字の図形の字形と、円周率の桁（GDR-FIT-016）。
//! 字形は Swift の層がフォントから取った輪郭（platform/swift/Glyph.swift）を、曲線を等分の折れ線にし、
//! 10 字の箱の高さの最大が 2 になるように縮め、字ごとに箱の真ん中を原点に・y を下向きにして持つ。
//! 座標は 0.001 に丸める（SVG の path に書く数と、覆う割合を数える数を同じにする）。

use crate::opts::{Set, Spec, Ty};
use std::fmt::Write;

/// 数字の図形のオプション（表から読む。GDR-FIT-016）
pub const PREFIX: &str = "--digit-";
pub const SPECS: &[Spec] = &[
    Spec { name: "order", ty: Ty::Text("free"), help: "置く順の数字の縛り（free 数字も探す・pi 円周率 3,1,4,1,5,… の順・0〜9 の列ならそれを繰り返す。free 以外は 1 ラウンドに 1 枚だけ探す）" },
    Spec { name: "font", ty: Ty::Text("HiraginoSans-W8"), help: "字形を取るフォント（PostScript 名）" },
    Spec { name: "min", ty: Ty::Num(0.5, 100.0, 4.0), help: "字の高さの半分の下限（評価の画素。0.1 単位に切り上げる）" },
    Spec { name: "curve", ty: Ty::Num(1.0, 32.0, 6.0), help: "字の曲線を折れ線に分ける数（整数に丸める）" },
    Spec { name: "tilt", ty: Ty::Num(0.0, 180.0, 180.0), help: "字を傾けてよい幅（±度。180 で自由・0 でまっすぐ）" },
    Spec { name: "set", ty: Ty::Text("0123456789"), help: "置いてよい数字（0〜9 を 1 字以上。GDR-FIT-018）" },
    Spec { name: "grid", ty: Ty::Num(0.0, 512.0, 0.0), help: "数字の格子の列の数（0 = 使わない・2〜512。探さずに 1 マスに 1 字を置く。GDR-FIT-018）" },
    Spec { name: "grid-gap", ty: Ty::Num(0.0, 2.0, 0.15), help: "数字の格子の字の間（字の箱に対する割合）" },
    Spec { name: "grid-pick", ty: Ty::Choice(&["auto", "diffuse", "ordered", "ink", "delta"], "auto"), help: "数字の格子の字の選び方（auto 1 枚の絵は diffuse・動画は ordered・diffuse 誤差拡散のディザ・ordered 表のディザ・ink 等分の段・delta 合う字）" },
    Spec { name: "grid-norm", ty: Ty::Choice(&["rank", "abs"], "rank"), help: "選び方に渡す値（地との差）の揃え方（rank そのコマの順位・abs 差そのまま）" },
    Spec { name: "grid-min", ty: Ty::Num(1.0, 512.0, 8.0), help: "--video で粗い段の数字の格子の列の下限" },
    Spec { name: "grid-hold", ty: Ty::Num(0.0, 1.0, 0.1), help: "--video で前のコマの字を保つ度合い（0 = コマごとに選び直す・1 = 最初の字のまま）" },
    Spec { name: "message", ty: Ty::Text(""), help: "0/1 の並びに埋める文（UTF-8 のビット。GDR-IO-025）" },
    Spec { name: "message-file", ty: Ty::Text(""), help: "埋める文のファイル（UTF-8。時刻付きの歌詞 LRC なら動画のその時刻の行）" },
    Spec { name: "chars", ty: Ty::Text(""), help: "数字の代わりに置く字（1〜64 字。半角・全角の空白は何も置かない候補。--digit-grid と一緒に。文字の格子。GDR-FIT-019）" },
    Spec { name: "text", ty: Ty::Text(""), help: "数字の格子の字を行ごとのテキストに書き出すファイル（--video は最後のコマ。GDR-IO-026・GDR-IO-027）" },
    Spec { name: "message-offset", ty: Ty::Num(-600.0, 600.0, 0.0), help: "時刻付きの文を動画に合わせるずれ（秒。正の値で早く出る）" },
];

/// `--digit-order` と `--digit-set` の照らし: 円周率は 10 字全部のときだけ・数字の列の字はすべて使う数字の中
pub fn check_order(order: &str, set: &[u8]) -> Result<(), String> {
    if order == "pi" && set.len() < 10 {
        return Err("--digit-order pi は --digit-set が 10 字全部のときだけ使えます".into());
    }
    if order != "pi"
        && let Some(d) = order.bytes().map(|b| b.wrapping_sub(b'0')).find(|d| !set.contains(d))
    {
        return Err(format!("--digit-order の字 {d} が --digit-set にありません"));
    }
    Ok(())
}

/// `--digit-set` を読む: 0〜9 の字を 1 字以上（重なりは 1 つにまとめ、小さい順に）
pub fn parse_set(s: &str) -> Result<Vec<u8>, String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("--digit-set は 0〜9 の字を 1 字以上です: {s}"));
    }
    let mut v: Vec<u8> = s.bytes().map(|b| b - b'0').collect();
    v.sort();
    v.dedup();
    Ok(v)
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
    v.iter().map(|&c| if is_space(c) { format!("U+{:04X}", c as u32) } else { c.to_string() }).collect::<Vec<_>>().join("")
}

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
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

/// Swift の層の列（F の行の上の高さと下の深さ・字の列）
type RawText = (Option<(f64, f64)>, Vec<RawGlyph>);

/// Swift の層の列から読んだ 1 字（送り幅と、フォントの座標の輪郭）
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

    /// フォントから `--digit-chars` の字形を取る（文字の格子。GDR-FIT-019）
    pub fn load_chars(font: &str, curve: usize, chars: &[char]) -> Result<Glyphs, String> {
        let s: String = chars.iter().collect();
        let text = crate::platform::glyph_outline(font, &s)?;
        Glyphs::parse_chars(&text, font, curve, chars)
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
    pub fn parse_chars(text: &str, font: &str, curve: usize, chars: &[char]) -> Result<Glyphs, String> {
        let n = curve.max(1);
        let (frame, raw) = Glyphs::read_raw(text, n)?;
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
                Some((c0, a0)) if (a - a0).abs() > 0.01 => {
                    return Err(format!("文字の格子の字は送り幅がすべて同じです（「{c0}」は {}・「{c}」は {}）。等幅のフォントか、全角の字だけにしてください", r3(a0), r3(a)));
                }
                _ => {}
            }
        }
        let a = adv.map(|x| x.1).ok_or("--digit-chars が空白だけです")?;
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

/// 数字の図形の設定（`Target` が持つ。GDR-FIT-016）
#[derive(Clone, Debug, PartialEq)]
pub struct Digits {
    pub glyphs: Glyphs,
    /// 置く順の数字（空なら数字も探す = free）
    pub seq: Vec<u8>,
    /// 円周率の順か（メーターで 3 の後に小数点を書く）
    pub pi: bool,
    /// 置いてよい数字（小さい順。既定は 0〜9。GDR-FIT-018）
    pub set: Vec<u8>,
    /// 埋めた文のバイトの数（埋めていなければ 0。並び seq は文のビット。GDR-IO-025）
    pub msg_bytes: usize,
    /// 時刻付きの歌詞（--video ではコマの時刻の行を埋める。GDR-IO-025）
    pub lyrics: Option<crate::bits::Lyrics>,
}

impl Digits {
    /// `--digit-order` を読む: free・pi・数字の列。n は図形の数（pi の桁の数）
    pub fn new(glyphs: Glyphs, order: &str, n: usize) -> Result<Digits, String> {
        let seq = match order {
            "free" => Vec::new(),
            "pi" => pi_digits(n.max(1)),
            s if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => s.bytes().map(|b| b - b'0').collect(),
            s => return Err(format!("--digit-order は free・pi・数字の列（0〜9）です: {s}")),
        };
        Ok(Digits { glyphs, seq, pi: order == "pi", set: (0..10).collect(), msg_bytes: 0, lyrics: None })
    }

    /// 置いてよい数字を絞る（GDR-FIT-018）。並びの縛りの字はすべてこの中に、円周率は 10 字全部のときだけ
    pub fn with_set(mut self, set: Vec<u8>) -> Result<Digits, String> {
        check_order(if self.pi { "pi" } else { "" }, &set)?;
        if let Some(d) = self.seq.iter().find(|d| !set.contains(d)) {
            return Err(format!("--digit-order の字 {d} が --digit-set にありません"));
        }
        self.set = set;
        Ok(self)
    }

    /// 乱択の数字（置いてよい数字から。10 字全部なら今までと同じ乱数の使い方）
    pub fn pick(&self, k: usize) -> u8 {
        self.set[k]
    }

    /// 置いた数 placed の次に置く数字（free なら None）
    pub fn next(&self, placed: usize) -> Option<u8> {
        (!self.seq.is_empty()).then(|| self.seq[placed % self.seq.len()])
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

/// 円周率の最初の n 桁（3, 1, 4, 1, 5, …。小数点なし）。Machin の式 π = 16·atan(1/5) − 4·atan(1/239) を 10^9 進の固定小数で求める
pub fn pi_digits(n: usize) -> Vec<u8> {
    const B: u64 = 1_000_000_000;
    let limbs = n / 9 + 4; // 保護の桁（27 桁ほど）
    // a[0] が整数の部分、a[1..] が小数の 9 桁ずつ
    fn div(a: &mut [u64], d: u64, from: usize) {
        let mut r = 0u64;
        for v in a[from..].iter_mut() {
            let cur = r * B + *v;
            *v = cur / d;
            r = cur % d;
        }
    }
    fn add(a: &mut [u64], b: &[u64], sub: bool) {
        let mut c = 0i64;
        for i in (0..a.len()).rev() {
            let mut v = a[i] as i64 + if sub { -(b[i] as i64) } else { b[i] as i64 } + c;
            c = 0;
            if v < 0 {
                v += B as i64;
                c = -1;
            } else if v >= B as i64 {
                v -= B as i64;
                c = 1;
            }
            a[i] = v as u64;
        }
    }
    let atan_inv = |x: u64| {
        let mut sum = vec![0u64; limbs];
        let mut term = vec![0u64; limbs];
        term[0] = 1;
        div(&mut term, x, 0);
        let mut t = vec![0u64; limbs];
        let mut k = 0u64;
        let mut lead = 0;
        loop {
            while lead < limbs && term[lead] == 0 {
                lead += 1;
            }
            if lead == limbs {
                break;
            }
            t[..lead].fill(0);
            t[lead..].copy_from_slice(&term[lead..]);
            div(&mut t, 2 * k + 1, lead);
            add(&mut sum, &t, k % 2 == 1);
            div(&mut term, x * x, lead);
            k += 1;
        }
        sum
    };
    let (a5, a239) = (atan_inv(5), atan_inv(239));
    let mul = |a: &[u64], m: u64| {
        let mut out = vec![0u64; limbs];
        let mut c = 0u64;
        for i in (0..limbs).rev() {
            let v = a[i] * m + c;
            out[i] = v % B;
            c = v / B;
        }
        out[0] += c * B;
        out
    };
    let mut pi = mul(&a5, 16);
    add(&mut pi, &mul(&a239, 4), true);
    let mut s = pi[0].to_string();
    for v in &pi[1..] {
        write!(s, "{v:09}").unwrap();
    }
    s.bytes().take(n).map(|b| b - b'0').collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pi_matches_known_digits() {
        let known = "3141592653589793238462643383279502884197169399375105820974944592307816406286208998628034825342117067";
        let d: String = pi_digits(100).iter().map(|v| (b'0' + v) as char).collect();
        assert_eq!(d, known);
        // 長く求めても頭は変わらない（保護の桁が足りている）
        let long = pi_digits(5000);
        assert_eq!(long.len(), 5000);
        assert_eq!(&long[..100], &pi_digits(100)[..]);
        // 小数 762 桁目からの「999999」（ファインマン・ポイント）
        assert_eq!(&long[762..768], &[9, 9, 9, 9, 9, 9]);
    }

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
        let g = Glyphs::parse_chars(&text, "F", 1, &['＿', 'ー', '\u{3000}']).unwrap();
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
        assert!(Glyphs::parse_chars(&bad, "F", 1, &['＿', 'a']).unwrap_err().contains("送り幅"));
        // 字の数が合わない・空白でない字に輪郭がない
        assert!(Glyphs::parse_chars(&text, "F", 1, &['＿', 'ー']).unwrap_err().contains("字の数"));
        let nolines = "F 800 200\nG x\nA 1000\n";
        assert!(Glyphs::parse_chars(nolines, "F", 1, &['x']).unwrap_err().contains("輪郭がありません"));
        // 数字の読み方は F・A の行を読み飛ばす
        assert!(Glyphs::parse("F 1 1\nG 0\nA 5\n", "F", 1).is_err());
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
        let g = Glyphs::load_chars("HiraginoSans-W3", 6, &c).unwrap();
        assert!(g.wide && g.is_blank(0) && g.g[0].contours.is_empty() && g.g[1..].iter().all(|x| !x.contours.is_empty()));
        assert!(Glyphs::load_chars("HiraginoSans-W3", 6, &['／', '∨']).unwrap_err().contains("送り幅"));
    }
}
