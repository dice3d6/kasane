//! 文の源（GDR-DEV-006）: 字の列をどこから得るか。ファイルの読み方（text・lossy・bytes・hex。GDR-FIT-021）・
//! Windows-1252・行の中の時刻（GDR-FIT-020）・組み込みの顔文字の一覧（GDR-FIT-022）。字の列を返すだけで、
//! 何番目に置くか（並び）・束ねは知らない。知らせの文は組み立て（`src/cli.rs`）が出す。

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
}
