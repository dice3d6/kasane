//! 数字の図形の字形と、円周率の桁（GDR-FIT-016）。
//! 字形は Swift の層がフォントから取った輪郭（platform/swift/Glyph.swift）を、曲線を等分の折れ線にし、
//! 10 字の箱の高さの最大が 2 になるように縮め、字ごとに箱の真ん中を原点に・y を下向きにして持つ。
//! 座標は 0.001 に丸める（SVG の path に書く数と、覆う割合を数える数を同じにする）。

use crate::opts::{Set, Spec, Ty};
use std::fmt::Write;

/// 数字の図形のオプション（表から読む。GDR-FIT-016）
pub const PREFIX: &str = "--digit-";
pub const SPECS: &[Spec] = &[
    Spec { name: "order", ty: Ty::Text("free"), help: "置く順の字の縛り（free 字も探す・random 字の組から乱数で（--seed で決まる）・pi 円周率 3,1,4,1,5,… の順・0〜9 の列ならそれを繰り返す。free 以外は 1 ラウンドに 1 枚だけ探す。--digit-chars では free・random。GDR-FIT-020）" },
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
    Spec { name: "chars", ty: Ty::Text(""), help: "数字の代わりに置く字（1〜64 字。--digit-grid と一緒なら文字の格子で、半角・全角の空白は何も置かない候補。格子でなければ字を探して置く文字の図形で、空白は置かない。GDR-FIT-019・GDR-FIT-020）" },
    Spec { name: "order-text", ty: Ty::Text(""), help: "この文の字の順に置く（文の順。字の組は文から取る。空白・改行と置けない字は飛ばす。256 種目の字の手前で切る。足りなければ --digit-order-fill。GDR-FIT-020・GDR-FIT-021）" },
    Spec { name: "order-file", ty: Ty::Text(""), help: "文の順の文のファイル（どの形式でも。読み方は --digit-order-file-as。要る字の数まで読んで切る）" },
    Spec { name: "order-file-as", ty: Ty::Choice(&["text", "lossy", "bytes", "hex"], "text"), help: "--digit-order-file の読み方（text UTF-8 の文として丸ごと（時刻付きの歌詞 LRC なら時刻の印を外して時刻の順に）・lossy UTF-8 で読めないバイトは飛ばす・bytes 1 バイトを 1 字（Windows-1252）・hex 1 バイトを 16 進の 2 字。lossy・bytes・hex は置ける字が図形の数に届くまで読む。GDR-FIT-021）" },
    Spec { name: "order-file-max", ty: Ty::Num(1.0, 4096.0, 16.0), help: "--digit-order-file を読む上限（MiB。lossy・bytes・hex はここで止め、text は超えたら誤り）" },
    Spec { name: "order-fill", ty: Ty::Text("ellipse"), help: "文の順の文が図形の数より短いとき、残りを補う図形（--shape と同じ書き方: ellipse・triangle・rect・mix。カンマで並べると図形ごとに乱数で選ぶ。repeat なら文を頭から繰り返す。kaomoji なら顔文字で補う。GDR-FIT-021・GDR-FIT-022）" },
    Spec { name: "order-fill-kaomoji", ty: Ty::Text(""), help: "顔文字で補うときの顔文字の一覧（空白で区切る。空なら組み込みの一覧）" },
    Spec { name: "order-fill-kaomoji-whole", ty: Ty::Num(0.0, 100000.0, 40.0), help: "顔文字で補う頭の何枚を、顔文字を丸ごと 1 枚の図形にするか（その後は 1 字ずつ。整数に丸める）" },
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

/// 文の順の字の組（GDR-FIT-020）: 文に出てくる字を初めて出た順に（空白・改行・制御文字は外す）
pub fn text_chars(text: &str) -> Vec<char> {
    let mut v: Vec<char> = Vec::new();
    for c in text.chars() {
        if !c.is_whitespace() && !c.is_control() && !v.contains(&c) {
            v.push(c);
        }
    }
    v
}

/// Windows-1252 の 0x80〜0x9F（決まっていない 0x81・0x8D・0x8F・0x90・0x9D は None。GDR-FIT-021）
const CP1252: [Option<char>; 32] = [
    Some('€'), None, Some('‚'), Some('ƒ'), Some('„'), Some('…'), Some('†'), Some('‡'), Some('ˆ'), Some('‰'), Some('Š'), Some('‹'), Some('Œ'), None, Some('Ž'), None,
    None, Some('‘'), Some('’'), Some('“'), Some('”'), Some('•'), Some('–'), Some('—'), Some('˜'), Some('™'), Some('š'), Some('›'), Some('œ'), None, Some('ž'), Some('Ÿ'),
];

/// 1 バイトを Windows-1252 の字に（決まっていないバイトは None）
pub fn cp1252(b: u8) -> Option<char> {
    match b {
        0x80..=0x9F => CP1252[(b - 0x80) as usize],
        _ => Some(char::from(b)),
    }
}

/// 文の順のファイルの読み手（GDR-FIT-021）: lossy・bytes・hex を少しずつ字にする。かたまりの大きさによらず同じ字の列になる
pub struct FileText {
    mode: String,
    pend: Vec<u8>,
    bom: bool,
    /// 読んだ字の列
    pub text: String,
    /// 読んだバイトの数
    pub bytes: usize,
    /// ファイルの終わりまで読んだか
    pub eof: bool,
}

impl FileText {
    pub fn new(mode: &str) -> FileText {
        FileText { mode: mode.to_string(), pend: Vec::new(), bom: mode == "lossy", text: String::new(), bytes: 0, eof: false }
    }

    /// かたまり b を字にする（last ならファイルの終わり）
    pub fn push(&mut self, b: &[u8], last: bool) {
        self.bytes += b.len();
        match self.mode.as_str() {
            "bytes" => self.text.extend(b.iter().filter_map(|&x| cp1252(x))),
            "hex" => {
                for &x in b {
                    write!(self.text, "{x:02X}").unwrap();
                }
            }
            _ => {
                self.pend.extend_from_slice(b);
                let mut i = 0;
                while i < self.pend.len() {
                    match std::str::from_utf8(&self.pend[i..]) {
                        Ok(s) => {
                            self.text.push_str(s);
                            i = self.pend.len();
                        }
                        Err(e) => {
                            let v = e.valid_up_to();
                            self.text.push_str(std::str::from_utf8(&self.pend[i..i + v]).unwrap());
                            i += v;
                            match e.error_len() {
                                // 読めないバイトは飛ばす
                                Some(bad) => i += bad,
                                // 字の途中で切れている: 次のかたまりへ持ち越す（終わりなら捨てる）
                                None if last => i = self.pend.len(),
                                None => break,
                            }
                        }
                    }
                }
                self.pend.drain(..i);
                // 頭の BOM は落とす（字が出てから 1 回だけ見る）
                if self.bom && !self.text.is_empty() {
                    if let Some(t) = self.text.strip_prefix('\u{feff}') {
                        self.text = t.to_string();
                    }
                    self.bom = false;
                }
            }
        }
        self.eof |= last;
    }
}

/// 文の順のファイルを lossy・bytes・hex で、置く字（空白・改行・制御文字でない字）が want 字に届くか、max バイトか、終わりまで読む（GDR-FIT-021）
pub fn read_text_file(path: &str, mode: &str, want: usize, max: usize, chunk: usize) -> Result<FileText, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut ft = FileText::new(mode);
    let mut buf = vec![0u8; chunk.max(1)];
    let mut count = 0usize;
    while count < want && ft.bytes < max && !ft.eof {
        let room = (max - ft.bytes).min(buf.len());
        let k = f.read(&mut buf[..room]).map_err(|e| format!("{path}: {e}"))?;
        let start = ft.text.len();
        ft.push(&buf[..k], k == 0);
        count += ft.text[start..].chars().filter(|&c| !c.is_whitespace() && !c.is_control()).count();
    }
    Ok(ft)
}

/// 置く字（空白・改行・制御文字でない字）の数
pub fn text_chars_count(text: &str) -> usize {
    text.chars().filter(|&c| !c.is_whitespace() && !c.is_control()).count()
}

/// 時刻付きの歌詞の行の中の時刻（`<分:秒.xx>`）を外す（文の順。GDR-FIT-020）
pub fn strip_inline_times(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        match tail.find('>') {
            Some(j) if tail[1..j].chars().all(|c| c.is_ascii_digit() || c == ':' || c == '.') && tail[1..j].contains(':') => rest = &tail[j + 1..],
            _ => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// 丸ごとの字形（顔文字。GDR-FIT-022）の印の字（補助の私用領域 U+F0000〜）
pub fn is_whole(c: char) -> bool {
    ('\u{F0000}'..='\u{FFFFD}').contains(&c)
}

/// 組み込みの顔文字の一覧（自作。既定のフォント HiraginoSans で全部の字が置ける。GDR-FIT-022）
pub const KAOMOJI: &[&str] = &[
    "(´・ω・`)", "(＾▽＾)", "(・∀・)", "(≧▽≦)", "(｀・ω・´)", "ヽ(・∀・)ﾉ", "(*´ω｀*)", "(^_^)", "(＞＜)", "(・_・;)",
    "＼(^o^)／", "(´∀｀)", "(￣▽￣)", "(・ω・)", "(^ω^)", "(｡･ω･｡)", "♪(´ε｀)", "(*^^*)", "(っ´ω`c)", "(￣ー￣)",
];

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
                (x > 0.0).then(|| RawGlyph { adv: Some(x), ..g })
            })
            .collect();
        let nwhole = composed.iter().filter(|c| c.is_some()).count();
        let (mut kc, mut kr, mut bad) = (Vec::new(), Vec::new(), Vec::new());
        for (&c, g) in uniq.iter().zip(raw) {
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
        let limit = 255 - nwhole.min(255);
        let cut = kc.get(limit).copied();
        kc.truncate(limit);
        kr.truncate(limit);
        let nchars = kc.len();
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
        Ok(TextOrder { glyphs: g, seq, skipped, cut: cut.is_some(), whole })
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
    /// 文の順の文の字の数（文の順でなければ 0。GDR-FIT-020）
    pub text_len: usize,
    /// 並びを置き終えたら埋める図形の種類（None なら並びを繰り返す。GDR-FIT-021）
    pub fill: Option<crate::geom::Kinds>,
}

impl Digits {
    /// `--digit-order` を読む: free・pi・数字の列。n は図形の数（pi の桁の数）
    pub fn new(glyphs: Glyphs, order: &str, n: usize) -> Result<Digits, String> {
        let seq = match order {
            "free" => Vec::new(),
            "pi" => pi_digits(n.max(1)),
            "random" => Vec::new(),
            s if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => s.bytes().map(|b| b - b'0').collect(),
            s => return Err(format!("--digit-order は free・pi・数字の列（0〜9）です: {s}")),
        };
        Ok(Digits { glyphs, seq, pi: order == "pi", set: (0..10).collect(), msg_bytes: 0, lyrics: None, text_len: 0, fill: None })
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

    /// 置く順を乱数で決める（置いてよい字から n 個。seed で決まる）
    pub fn randomize(&mut self, n: usize, seed: u64) {
        let mut r = crate::fit::Rng::new(seed ^ 0x9E37_79B9_7F4A_7C15);
        self.seq = (0..n.max(1)).map(|_| self.set[r.n(self.set.len() as u64) as usize]).collect();
    }

    /// 乱択の数字（置いてよい数字から。10 字全部なら今までと同じ乱数の使い方）
    pub fn pick(&self, k: usize) -> u8 {
        self.set[k]
    }

    /// 置いた数 placed の次の縛り: 並びがなければ Free・並びの中なら Glyph・埋める種類があり並びを置き終えたら Kind（GDR-FIT-021）
    pub fn fixed(&self, placed: usize) -> crate::fit::Fixed {
        use crate::fit::Fixed;
        match (self.seq.is_empty(), self.fill) {
            (true, _) => Fixed::Free,
            (false, Some(k)) if placed >= self.seq.len() => Fixed::Fill(k),
            _ => Fixed::Glyph(self.seq[placed % self.seq.len()]),
        }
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
        assert_eq!(strip_inline_times("<00:01.20>がん<00:02.00>ばれ <a>"), "がんばれ <a>");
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
        // 文の字を置き終えたら、埋める種類（並びの縛りの後）
        let mut d = Digits::new(g.clone(), "free", 5).unwrap();
        d.seq = vec![0, 0];
        assert_eq!(d.fixed(1), crate::fit::Fixed::Glyph(0));
        assert_eq!(d.fixed(2), crate::fit::Fixed::Glyph(0));
        let k = crate::geom::Kinds::parse("ellipse,rect").unwrap();
        d.fill = Some(k);
        assert_eq!(d.fixed(2), crate::fit::Fixed::Fill(k));
        // 乱数の並びは種で決まる
        let mut d = Digits::new(g.clone(), "random", 5).unwrap().with_set(vec![0]).unwrap();
        d.randomize(5, 1);
        assert_eq!(d.seq, vec![0; 5]);
        let mut a = Digits::new(Glyphs { chars: ('0'..='9').collect(), ..g.clone() }, "random", 50).unwrap();
        a.set = vec![0, 1];
        let mut b = a.clone();
        a.randomize(50, 7);
        b.randomize(50, 7);
        assert_eq!(a.seq, b.seq);
        b.randomize(50, 8);
        assert_ne!(a.seq, b.seq);
        assert!(a.seq.contains(&0) && a.seq.contains(&1));
    }

    /// ファイルの読み方（GDR-FIT-021）: かたまりの大きさによらない・Windows-1252・hex・止める所
    #[test]
    fn reads_file_text() {
        // lossy: 多バイトの字が境目にまたがる・壊れたバイト・頭の BOM・終わりが字の途中
        let data: Vec<u8> = [&b"\xEF\xBB\xBF"[..], "がん".as_bytes(), b"\xFF\xC3", "ばれ!".as_bytes(), &"あ".as_bytes()[..2]].concat();
        let run = |mode: &str, chunk: usize| {
            let mut ft = FileText::new(mode);
            for c in data.chunks(chunk) {
                ft.push(c, false);
            }
            ft.push(&[], true);
            ft.text
        };
        for chunk in [1, 2, 3, 4096] {
            assert_eq!(run("lossy", chunk), "がんばれ!", "{chunk}");
        }
        // bytes: Windows-1252（0x89 は ‰・決まっていない 0x81 は飛ばす）。hex: 大文字の 2 字
        let mut b = FileText::new("bytes");
        b.push(b"\x89PNG\x81\xE9", true);
        assert_eq!(b.text, "‰PNGé");
        let mut h = FileText::new("hex");
        h.push(b"\x89P", true);
        assert_eq!(h.text, "8950");
        // 置く字が届いたら止める・上限で止める
        let dir = std::env::temp_dir().join(format!("kasane_reads_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.bin");
        std::fs::write(&f, vec![b'x'; 100_000]).unwrap();
        let p = f.to_str().unwrap();
        let ft = read_text_file(p, "bytes", 10, 1 << 20, 4).unwrap();
        assert!(ft.bytes <= 12 && !ft.eof, "{}", ft.bytes);
        let ft = read_text_file(p, "hex", 10, 1 << 20, 1).unwrap();
        assert_eq!(ft.bytes, 5);
        std::fs::write(&f, vec![0u8; 100_000]).unwrap();
        let ft = read_text_file(p, "bytes", 10, 4096, 1024).unwrap();
        assert!(ft.bytes == 4096 && text_chars(&ft.text).is_empty());
        std::fs::remove_dir_all(&dir).ok();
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
    fn builtin_kaomoji_place_on_apple() {
        // 組み込みの顔文字の字は、既定のフォントで全部置ける（GDR-FIT-022）
        if !cfg!(target_vendor = "apple") {
            return;
        }
        let font = defaults().str("font").to_string();
        let t = Glyphs::load_text(&font, 6, &KAOMOJI.concat()).unwrap();
        assert!(t.skipped.is_empty(), "{:?}", t.skipped);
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
