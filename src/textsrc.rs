//! 文の源（GDR-DEV-006）: 字の列をどこから得るか。ファイルの読み方（text・lossy・bytes・hex。GDR-FIT-021）・
//! Windows-1252・行の中の時刻（GDR-FIT-020）・組み込みの顔文字の一覧（GDR-FIT-022）。字の列を返すだけで、
//! 何番目に置くか（並び）・束ねは知らない。知らせの文は組み立て（`src/cli/digits.rs`）が出す。

use crate::glyph::is_text_char;
use std::fmt::Write;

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
        count += ft.text[start..].chars().filter(|&c| is_text_char(c)).count();
    }
    Ok(ft)
}

/// 文の順のファイルを text（UTF-8 の文として丸ごと）で読む（GDR-FIT-020・021）: 上限 max バイトを超えれば誤り・
/// 頭の BOM を落とし改行を LF にそろえ、時刻付きの歌詞（LRC）なら時刻の順の行に、行の中の時刻を外す。
/// 返すのは文と、時刻の印のない読まなかった行の数（知らせは組み立てが出す）
pub fn read_text(path: &str, max: usize, mib: f64) -> Result<(String, usize), String> {
    let len = std::fs::metadata(path).map_err(|e| format!("{path}: {e}"))?.len();
    if len as f64 > max as f64 {
        return Err(format!("{path} は {mib} MiB を超えます（--digit-order-file-max で上限を上げるか、--digit-order-file-as lossy なら頭から要る分だけ読みます）"));
    }
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let t = String::from_utf8(b).map_err(|_| format!("{path} は UTF-8 として読めません（--digit-order-file-as lossy・bytes・hex なら読めます）"))?;
    let t = t.strip_prefix('\u{feff}').unwrap_or(&t).replace("\r\n", "\n").replace('\r', "\n");
    let (t, skipped) = match crate::bits::Lyrics::parse(&t) {
        Some(l) => (l.all(), l.skipped),
        None => (t, 0),
    };
    Ok((strip_inline_times(&t), skipped))
}

/// 数字の列のファイル（`--digit-order-file-as digits`。GDR-ANIM-040）: 上限 max バイトを超えれば誤り・頭の BOM と
/// 空白（改行を含む）を除き、0〜9 だけの列を返す（数字でない字・空は誤り）
pub fn read_digits(path: &str, max: usize, mib: f64) -> Result<String, String> {
    let len = std::fs::metadata(path).map_err(|e| format!("{path}: {e}"))?.len();
    if len as f64 > max as f64 {
        return Err(format!("{path} は {mib} MiB を超えます（--digit-order-file-max で上限を上げます）"));
    }
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let t = String::from_utf8(b).map_err(|_| format!("{path} は UTF-8 として読めません（--digit-order-file-as digits は数字だけのファイル）"))?;
    digits_of(t.strip_prefix('\u{feff}').unwrap_or(&t)).map_err(|e| format!("{path}: {e}"))
}

/// 空白を除いた 0〜9 だけの列（数字でない字があれば、その字と何字目かの誤り）
pub fn digits_of(t: &str) -> Result<String, String> {
    let mut out = String::with_capacity(t.len());
    for (i, c) in t.chars().filter(|c| !c.is_whitespace()).enumerate() {
        if !c.is_ascii_digit() {
            return Err(format!("数字でない字 {c:?} があります（空白を除いて {} 字目。--digit-order-file-as digits は 0〜9 と空白だけ）", i + 1));
        }
        out.push(c);
    }
    if out.is_empty() {
        return Err("数字がありません".into());
    }
    Ok(out)
}

/// src の区切りの 1 つ（GDR-FIT-023）: 1 字ずつ置く字の並び・丸ごと 1 つの字形にする塊・画像のパス（行の番号付き。GDR-FIT-024）
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Chars(String),
    Whole(String),
    Image(String, usize),
}

/// 行の頭の記号（`--digit-order-prefix-*`。GDR-FIT-023）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prefix {
    pub whole: char,
    pub image: char,
    pub escape: char,
}

/// 塊の中身: 制御文字を除き、置く字（空白は数えない）が max 字を超えたら頭から max 字で切る（切った後の終わりの空白も除く）。
/// 返すのは中身と、切ったか。置く字がなければ None
fn whole_body(s: &str, max: usize) -> Option<(String, bool)> {
    let mut out = String::new();
    let (mut n, mut cut) = (0, false);
    for c in s.trim().chars().filter(|c| !c.is_control()) {
        if is_text_char(c) {
            if n == max {
                cut = true;
                break;
            }
            n += 1;
        }
        out.push(c);
    }
    (n > 0).then(|| (out.trim_end().to_string(), cut))
}

/// src を区切る（GDR-FIT-023）: unit は line・word・image・mixed（char はここを通らない）。改行は LF・CRLF・CR。
/// line は全部の行を丸ごとの行、image は全部の行を画像の行として読む（記号は見ない）。mixed は行の頭の記号で行ごとに選ぶ。
/// 返すのは部品の列と、上限で切った塊の数
pub fn split_units(text: &str, unit: &str, max: usize, pre: Prefix) -> (Vec<Part>, usize) {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let (mut out, mut cut) = (Vec::new(), 0);
    let mut whole = |s: &str, out: &mut Vec<Part>| {
        if let Some((w, c)) = whole_body(s, max) {
            cut += c as usize;
            out.push(Part::Whole(w));
        }
    };
    if unit == "word" {
        for w in text.split(char::is_whitespace) {
            whole(w, &mut out);
        }
        return (out, cut);
    }
    for (i, line) in text.split('\n').enumerate() {
        let l = line.trim_start();
        let image = |s: &str, out: &mut Vec<Part>| {
            let p = s.trim();
            if !p.is_empty() {
                out.push(Part::Image(p.to_string(), i + 1));
            }
        };
        match unit {
            "line" => whole(l, &mut out),
            "image" => image(l, &mut out),
            _ => {
                let mut cs = l.chars();
                match cs.next() {
                    None => {}
                    Some(c) if c == pre.whole => whole(cs.as_str(), &mut out),
                    Some(c) if c == pre.image => image(cs.as_str(), &mut out),
                    Some(c) if c == pre.escape && cs.clone().next().is_some_and(|d| [pre.whole, pre.image, pre.escape].contains(&d)) => out.push(Part::Chars(cs.as_str().to_string())),
                    Some(_) => out.push(Part::Chars(l.to_string())),
                }
            }
        }
    }
    (out, cut)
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

/// 組み込みの顔文字の一覧（自作。既定のフォント HiraginoSans で全部の字が置ける。GDR-FIT-022）
pub const KAOMOJI: &[&str] = &[
    "(´・ω・`)", "(＾▽＾)", "(・∀・)", "(≧▽≦)", "(｀・ω・´)", "ヽ(・∀・)ﾉ", "(*´ω｀*)", "(^_^)", "(＞＜)", "(・_・;)",
    "＼(^o^)／", "(´∀｀)", "(￣▽￣)", "(・ω・)", "(^ω^)", "(｡･ω･｡)", "♪(´ε｀)", "(*^^*)", "(っ´ω`c)", "(￣ー￣)",
];

/// 文の並びの 1 つ（GDR-FIT-027・028）: 字・空白の続き（頭の空白の字）・改行を含む空白の続き（改行の数）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tok {
    Char(char),
    Space(char),
    Break(usize),
}

/// 文を字・空白・改行に分ける（`--digit-order-space`。GDR-FIT-027）: 空白（Unicode の空白。改行を含む）の続きは 1 つに数え、
/// 改行（LF・CRLF・CR）があれば Break(改行の数)・なければ Space(頭の空白の字。タブなどは半角の空白)。文の頭と終わりの空白は除く。
/// 制御文字（空白でないもの）は字にしない
pub fn tokens(text: &str) -> Vec<Tok> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = Vec::new();
    let mut run: Option<(char, usize)> = None;
    for c in text.chars() {
        if c.is_whitespace() {
            let nl = (c == '\n') as usize;
            run = Some(match run {
                Some((h, n)) => (h, n + nl),
                None => (if c == '\u{3000}' { c } else { ' ' }, nl),
            });
            continue;
        }
        if c.is_control() {
            continue;
        }
        if let Some((h, n)) = run.take()
            && !out.is_empty()
        {
            out.push(if n > 0 { Tok::Break(n) } else { Tok::Space(h) });
        }
        out.push(Tok::Char(c));
    }
    out
}

#[cfg(test)]
mod tests {
    /// 数字の列のファイルの中身（GDR-ANIM-040）
    #[test]
    fn digits_of_strips_space() {
        assert_eq!(super::digits_of("27182\n81828 45\r\n").unwrap(), "271828182845");
        assert!(super::digits_of("2.718").unwrap_err().contains("'.'"));
        assert!(super::digits_of(" \n").is_err());
    }

    use super::*;

    /// src の区切り（GDR-FIT-023）: line・word・mixed の行の頭の記号・逃がし・上限・CRLF
    #[test]
    fn splits_units() {
        let pre = Prefix { whole: '=', image: '@', escape: '\\' };
        let w = |s: &str| Part::Whole(s.into());
        let c = |s: &str| Part::Chars(s.into());
        assert_eq!(split_units("  (・∀・) \r\n\n I love\tyou \r=x", "line", 16, pre), (vec![w("(・∀・)"), w("I loveyou"), w("=x")], 0));
        assert_eq!(split_units("a  bb\u{3000}ccc\n", "word", 2, pre), (vec![w("a"), w("bb"), w("cc")], 1));
        let (v, _) = split_units("きみ\n =(・∀・) \n@ icons/a.png \n\\=は\n\\(^o^)/\n\\\\x\n==^.^=\n=\n@\n  \n#c", "mixed", 16, pre);
        assert_eq!(v, vec![c("きみ"), w("(・∀・)"), Part::Image("icons/a.png".into(), 3), c("=は"), c("\\(^o^)/"), c("\\x"), w("=^.^="), c("#c")]);
        assert_eq!(split_units("@a\n=b", "image", 16, pre).0, vec![Part::Image("@a".into(), 1), Part::Image("=b".into(), 2)]);
        // 記号の字を変える
        let p2 = Prefix { whole: '*', image: '&', escape: '!' };
        assert_eq!(split_units("*ab\n=cd\n!*e", "mixed", 16, p2).0, vec![w("ab"), c("=cd"), c("*e")]);
        // 上限は置く字の数（空白は数えない）
        assert_eq!(split_units("a b c d", "line", 3, pre), (vec![w("a b c")], 1));
    }

    #[test]
    fn strips_inline_times() {
        assert_eq!(strip_inline_times("<00:01.20>がん<00:02.00>ばれ <a>"), "がんばれ <a>");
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
        assert!(ft.bytes == 4096 && crate::glyph::text_chars(&ft.text).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 文を字・空白・改行に分ける（GDR-FIT-027）: 空白の続きは 1 つ・改行の数・頭と終わりは除く・CRLF と CR
    #[test]
    fn tokens_split() {
        use Tok::*;
        assert_eq!(tokens("  あ  い\u{3000}\u{3000}う\r\n\r\nえ\rお \n"), vec![Char('あ'), Space(' '), Char('い'), Space('\u{3000}'), Char('う'), Break(2), Char('え'), Break(1), Char('お')]);
        assert_eq!(tokens("a\tb\u{7}c"), vec![Char('a'), Space(' '), Char('b'), Char('c')]);
        assert!(tokens(" \n ").is_empty());
    }
}
