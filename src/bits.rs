//! 文をビットにして 0/1 の数字の並びに埋める・時刻付きの歌詞（LRC）・SVG から読み戻す（GDR-IO-025）。
//! ビットは UTF-8 のバイトごとに上の桁から 8 個。文の後に区切りの 0 のバイトを付け、図形の数だけ繰り返す。

/// 文のビット（区切りの 0 のバイトまで）
pub fn bits(text: &str) -> Vec<u8> {
    let mut v = Vec::with_capacity((text.len() + 1) * 8);
    for b in text.bytes().chain([0u8]) {
        for k in (0..8).rev() {
            v.push((b >> k) & 1);
        }
    }
    v
}

/// 埋める文を整える: 頭の BOM を落とし、改行を LF にそろえ、末尾の改行を落とす。空・U+0000 は誤り
pub fn clean(text: &str) -> Result<String, String> {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text).replace("\r\n", "\n").replace('\r', "\n");
    let t = t.trim_end_matches('\n').to_string();
    if t.is_empty() {
        return Err("埋める文が空です".into());
    }
    if t.contains('\0') {
        return Err("埋める文に U+0000 があります（区切りと紛れるので使えません）".into());
    }
    Ok(t)
}

/// ファイルの中身を UTF-8 の文として読む
pub fn read_file(path: &str) -> Result<String, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let t = String::from_utf8(b).map_err(|_| format!("{path} は UTF-8 として読めません（UTF-8 で保存してください）"))?;
    clean(&t)
}

/// 時刻付きの歌詞（LRC）。行は時刻の順。文が None の行は「文なし」（その時刻から 0 の画面）
#[derive(Clone, Debug, PartialEq)]
pub struct Lyrics {
    pub lines: Vec<(f64, Option<String>)>,
    /// 時刻の印のない行の数（読まない。知らせる）
    pub skipped: usize,
}

/// `[分:秒]`・`[分:秒.xx]`・`[分:秒.xxx]`・`[分:秒:xx]` の中身を秒にする（形に合わなければ None）
fn tag_time(t: &str) -> Option<f64> {
    let (m, rest) = t.split_once(':')?;
    if m.is_empty() || !m.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (sec, frac) = match rest.find(['.', ':']) {
        Some(i) => (&rest[..i], Some(&rest[i + 1..])),
        None => (rest, None),
    };
    if sec.len() != 2 || !sec.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let s: f64 = sec.parse().ok()?;
    if s >= 60.0 {
        return None;
    }
    let f = match frac {
        None => 0.0,
        Some(f) if !f.is_empty() && f.len() <= 3 && f.bytes().all(|b| b.is_ascii_digit()) => f.parse::<f64>().ok()? / 10f64.powi(f.len() as i32),
        Some(_) => return None,
    };
    Some(m.parse::<f64>().ok()? * 60.0 + s + f)
}

impl Lyrics {
    /// 時刻の印が 1 つもなければ None（全体を 1 つの文にする）
    pub fn parse(text: &str) -> Option<Lyrics> {
        let mut rows: Vec<(f64, usize, String)> = Vec::new();
        let mut skipped = 0;
        let mut any = false;
        for (k, line) in text.lines().enumerate() {
            let mut rest = line.trim_start();
            let mut times = Vec::new();
            let mut tagged = false;
            while let Some(r) = rest.strip_prefix('[') {
                let Some(e) = r.find(']') else { break };
                tagged = true;
                if let Some(t) = tag_time(&r[..e]) {
                    times.push(t);
                }
                rest = &r[e + 1..];
            }
            if times.is_empty() {
                // 印（[ar:…] など）だけの行・空の行は読まない。印のない文の行は数える
                if !tagged && !line.trim().is_empty() {
                    skipped += 1;
                }
                continue;
            }
            any = true;
            for t in times {
                rows.push((t, k, rest.trim_end().to_string()));
            }
        }
        if !any {
            return None;
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // 同じ時刻の行は書かれた順に改行でつなぐ。文のない行は文なし
        let mut lines: Vec<(f64, Option<String>)> = Vec::new();
        for (t, _, s) in rows {
            match lines.last_mut() {
                Some((lt, txt)) if *lt == t => {
                    if !s.is_empty() {
                        *txt = Some(match txt.take() {
                            Some(p) => format!("{p}\n{s}"),
                            None => s,
                        });
                    }
                }
                _ => lines.push((t, (!s.is_empty()).then_some(s))),
            }
        }
        Some(Lyrics { lines, skipped })
    }

    /// 時刻 t でいちばん最近の行の文（最初の行より前・文なしの行は None）
    pub fn at(&self, t: f64) -> Option<&str> {
        let i = self.lines.partition_point(|l| l.0 <= t);
        if i == 0 { None } else { self.lines[i - 1].1.as_deref() }
    }

    /// 文のある行をすべて時刻の順に改行でつないだ文（1 枚の絵）
    pub fn all(&self) -> String {
        self.lines.iter().filter_map(|l| l.1.as_deref()).collect::<Vec<_>>().join("\n")
    }
}

/// 制御文字（改行・タブのほか）を \x1b のような形にする
pub fn escape(s: &str) -> String {
    s.chars().map(|c| if c.is_control() && c != '\n' && c != '\t' { format!("\\x{:02x}", c as u32) } else { c.to_string() }).collect()
}

/// kasane が書いた SVG の数字（`<use href="#kdD"`）を出てくる順に読む
pub fn digits_in(svg: &str) -> Vec<u8> {
    const KEY: &str = "<use href=\"#kd";
    let mut v = Vec::new();
    let mut s = svg;
    while let Some(i) = s.find(KEY) {
        s = &s[i + KEY.len()..];
        if let Some(b) = s.bytes().next().filter(|b| b.is_ascii_digit()) {
            v.push(b - b'0');
        }
    }
    v
}

/// 読み戻し（`--digit-read`）: 戻り値は（標準出力に出す文、標準エラーに出す断り）
pub fn read_back(svg: &str) -> Result<(String, Option<String>), String> {
    let ds = digits_in(svg);
    if ds.is_empty() {
        return Err("数字の図形がありません（kasane が書いた数字の図形の SVG を渡してください）".into());
    }
    if ds.iter().any(|&d| d > 1) {
        let s: String = ds.iter().map(|d| char::from(b'0' + d)).collect();
        return Ok((s, Some("0/1 以外の字があるので数字の並びを出します".into())));
    }
    let mut bytes = Vec::new();
    let mut ended = false;
    for c in ds.as_chunks::<8>().0 {
        let b = c.iter().fold(0u8, |a, &x| (a << 1) | x);
        if b == 0 {
            ended = true;
            break;
        }
        bytes.push(b);
    }
    // 読めるところまで（途中で切れた字は落とす）
    let text = match std::str::from_utf8(&bytes) {
        Ok(t) => t.to_string(),
        Err(e) => String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned(),
    };
    if text.is_empty() && !ended {
        return Err("文として読めません".into());
    }
    let note = (!ended).then(|| "区切りがないので途中までです（文がマスに入りきらなかった見込み）".to_string());
    Ok((escape(&text), note))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_roundtrip() {
        assert_eq!(bits("A"), vec![0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
        // 図形の数だけ繰り返した並びを SVG の形にして読み戻す（日本語・2 周目の途中で切れる）
        let b = bits("かさね\nは重ね");
        let n = b.len() * 2 - 5;
        let svg: String = (0..n).map(|i| format!("<use href=\"#kd{}\" transform=\"\"/>", b[i % b.len()])).collect();
        assert_eq!(read_back(&svg).unwrap(), ("かさね\nは重ね".to_string(), None));
        // 入りきらない: 区切りの前で切れる → 途中まで（字の途中は落とす）
        let cut: String = b[..8 * 4].iter().map(|d| format!("<use href=\"#kd{d}\"/>")).collect();
        let (t, note) = read_back(&cut).unwrap();
        assert_eq!(t, "か");
        assert!(note.is_some());
        // 0/1 以外
        assert_eq!(read_back("<use href=\"#kd3\"/><use href=\"#kd1\"/>").unwrap().0, "31");
        assert!(read_back("<svg/>").is_err());
        // 制御文字は置き換える
        let esc: String = bits("a\u{1b}[2J").iter().map(|d| format!("<use href=\"#kd{d}\"/>")).collect();
        assert_eq!(read_back(&esc).unwrap().0, "a\\x1b[2J");
    }

    #[test]
    fn clean_text() {
        assert_eq!(clean("\u{feff}a\r\nb\rc\n\n").unwrap(), "a\nb\nc");
        assert!(clean("").is_err());
        assert!(clean("\n\r\n").is_err());
        assert!(clean("a\0b").is_err());
    }

    #[test]
    fn lrc_lines() {
        let t = "[ar:someone]\n[00:01.50]一行目\n[00:03]\n[00:02.250][00:05:10]くり返し\nただの行\n[01:02.3]二つ目\n[01:02.30]訳\n[00:61.00]読まない\n";
        let l = Lyrics::parse(t).unwrap();
        assert_eq!(l.skipped, 1);
        assert_eq!(
            l.lines,
            vec![
                (1.5, Some("一行目".into())),
                (2.25, Some("くり返し".into())),
                (3.0, None),
                (5.1, Some("くり返し".into())),
                (62.3, Some("二つ目\n訳".into())),
            ]
        );
        assert_eq!(l.at(0.5), None);
        assert_eq!(l.at(1.5), Some("一行目"));
        assert_eq!(l.at(2.9), Some("くり返し"));
        assert_eq!(l.at(4.0), None);
        assert_eq!(l.at(100.0), Some("二つ目\n訳"));
        assert_eq!(l.all(), "一行目\nくり返し\nくり返し\n二つ目\n訳");
        // 時刻の印がなければ None
        assert_eq!(Lyrics::parse("ただの文\n[ar:x]"), None);
    }
}
