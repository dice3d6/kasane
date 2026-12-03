//! 演出の台本（GDR-ANIM-040）: 1 行 = どこで（`find`・`n`・`every`）× 何を（`color`・`slow`・`hold`・`ease`・`scroll`）。
//! 台本は src が何の概念かを知らず、列の要素のラベルと番号だけを見る。知ってよいのは標準ライブラリと `src/opts.rs`
//! （語の切り方・色）だけで、並びの決まり・字形の表・UI は知らない（GDR-DEV-006 の依存の向き）。
//! 列の要素のラベルと、UI ごとの効く効果は使う側（組み立て・UI）が渡す。

use crate::opts;

/// 組み込みの台本（名前・中身）。src と既定の台本の組は束ね（`src/digit.rs`）が持つ
pub const BUILTIN: &[(&str, &str)] = &[("pi-feynman", "find=999999 color=auto slow=auto hold=auto ease=auto scroll=auto")];

/// 名前だけ予約したキー（次のスプリントで作る。§3.6）
const RESERVED: &[&str] = &["t", "cue", "scene", "speed", "zoom", "shake", "flash", "text", "se"];

/// どこで
#[derive(Clone, Debug, PartialEq)]
pub enum Where {
    /// 列の要素のラベルをつないだ中を探す（置かない字は除いた値）
    Find(String),
    /// 列の番号（1 始まり・両端を含む。終わりが None は最後まで）
    N(usize, Option<usize>),
    /// k 番目ごと
    Every(usize),
}

/// 効果の値（`auto` はその UI の近道のオプションの値）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum V<T> {
    Auto,
    Val(T),
}

/// 何を（省いたキーは None = その効果なし）
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fx {
    pub color: Option<V<[f64; 3]>>,
    pub slow: Option<V<f64>>,
    pub hold: Option<V<f64>>,
    pub ease: Option<V<f64>>,
    pub scroll: Option<V<f64>>,
}

/// 台本の 1 行
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// どこから来たか（知らせに使う。「台本.txt の 3 行目」「pi-feynman」「--parts-stream-mark」）
    pub origin: String,
    pub at: Where,
    pub fx: Fx,
    /// 自分で書いた行か（既定の台本・近道は false。効かないときに知らせるかを決める。レビュー 1 回目 A-7）
    pub user: bool,
}

/// `--parts-script` の値 1 つを読む: `none` → 空・組み込みの名前・ファイルのパス（同じ名前のファイルは `./none`）
/// 組み込みの台本の名前か none か（ファイルではない。GDR-CLI-007 の読むファイルの一覧から外す）
pub fn is_builtin(spec: &str) -> bool {
    spec == "none" || BUILTIN.iter().any(|(n, _)| *n == spec)
}

pub fn load(spec: &str) -> Result<Vec<Line>, String> {
    if spec == "none" {
        return Ok(Vec::new());
    }
    if let Some((name, body)) = BUILTIN.iter().find(|(n, _)| *n == spec) {
        return parse(body, name, false);
    }
    let b = std::fs::read(spec).map_err(|e| format!("--parts-script {spec}: {e}（組み込みの台本は {}・none）", BUILTIN.iter().map(|b| b.0).collect::<Vec<_>>().join("・")))?;
    let t = String::from_utf8(b).map_err(|_| format!("--parts-script {spec} は UTF-8 として読めません"))?;
    parse(&t, spec, true)
}

/// 台本の中身を読む（origin は知らせの名前。user は自分で書いた台本か）
pub fn parse(text: &str, origin: &str, user: bool) -> Result<Vec<Line>, String> {
    let mut out = Vec::new();
    for (no, words) in opts::split_lines(text).map_err(|e| format!("台本 {origin} の {e}"))? {
        let here = |e: String| format!("台本 {origin} の {no} 行目: {e}");
        let mut at: Option<Where> = None;
        let mut fx = Fx::default();
        let mut seen: Vec<&str> = Vec::new();
        for w in &words {
            let Some((k, v)) = w.text.split_once('=') else {
                return Err(here(format!("「キー=値」ではありません: {}", w.text)));
            };
            if seen.contains(&k) {
                return Err(here(format!("{k} が 2 回あります")));
            }
            if RESERVED.contains(&k) {
                return Err(here(format!("{k} は次のスプリントで作るキーです（今使えるのは find・n・every × color・slow・hold・ease・scroll）")));
            }
            match k {
                "find" | "n" | "every" => {
                    if at.is_some() {
                        return Err(here("どこで（find・n・every）は 1 行に 1 つです".into()));
                    }
                    at = Some(parse_where(k, v).map_err(&here)?);
                }
                "color" => fx.color = Some(if v == "auto" { V::Auto } else { V::Val(opts::color(v).ok_or_else(|| here(format!("color は rrggbb か auto です: {v}")))?) }),
                "slow" => fx.slow = Some(num(k, v, 0.0, 5.0).map_err(&here)?),
                "hold" => fx.hold = Some(num(k, v, 0.0, 10.0).map_err(&here)?),
                "ease" => fx.ease = Some(num(k, v, 0.0, 200.0).map_err(&here)?),
                "scroll" => fx.scroll = Some(num(k, v, 0.0, 2.0).map_err(&here)?),
                _ => return Err(here(format!("知らないキーです: {k}（どこで: find・n・every／何を: color・slow・hold・ease・scroll）"))),
            }
            seen.push(k);
        }
        let Some(at) = at else { return Err(here("どこで（find・n・every）がありません".into())) };
        if fx == Fx::default() {
            return Err(here("何を（color・slow・hold・ease・scroll）がありません".into()));
        }
        let origin = if user { format!("{origin} の {no} 行目") } else { origin.to_string() };
        out.push(Line { origin, at, fx, user });
    }
    Ok(out)
}

fn num(k: &str, v: &str, lo: f64, hi: f64) -> Result<V<f64>, String> {
    if v == "auto" {
        return Ok(V::Auto);
    }
    let x: f64 = v.parse().map_err(|_| format!("{k} の値が読めません: {v}"))?;
    if !x.is_finite() || x < lo || x > hi {
        return Err(format!("{k} は {lo}〜{hi} か auto です: {v}"));
    }
    Ok(V::Val(x))
}

fn parse_where(k: &str, v: &str) -> Result<Where, String> {
    let int = |s: &str| -> Result<usize, String> { s.parse::<usize>().ok().filter(|&x| x >= 1).ok_or(format!("{k} の番号は 1 以上の整数です: {v}")) };
    Ok(match k {
        "find" => {
            let f: String = v.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect();
            if f.is_empty() {
                return Err("find の値が空です".into());
            }
            Where::Find(f)
        }
        "n" => match v.split_once('-') {
            None => {
                let a = int(v)?;
                Where::N(a, Some(a))
            }
            Some((a, "")) => Where::N(int(a)?, None),
            Some((a, b)) => {
                let (a, b) = (int(a)?, int(b)?);
                if a > b {
                    return Err(format!("n の範囲は始め ≤ 終わりです: {v}"));
                }
                Where::N(a, Some(b))
            }
        },
        _ => Where::Every(int(v)?),
    })
}

/// 行を列の番号の区間（0 始まり・[a, e)）に解いた結果
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub line: usize,
    pub ranges: Vec<(usize, usize)>,
}

/// 行を列の番号の区間に解く。labels は列の要素ごとのラベル（図形の数まで展開した後。None は区切り = 字でない図形）。
/// `find` は labels が None（並びが自由）なら誤り。当たりが 0 の自分で書いた行は notes に知らせを足す
pub fn resolve(lines: &[Line], labels: Option<&[Option<String>]>, n: usize, notes: &mut Vec<String>) -> Result<Vec<Hit>, String> {
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let ranges = match &l.at {
            Where::Find(f) => {
                let Some(lb) = labels else {
                    return Err(format!("{}: find は並びのある列（数字の列・円周率・文の順など）で使います（今の列は自由に探すので中身が決まっていません）", l.origin));
                };
                find(&lb[..n.min(lb.len())], f)
            }
            Where::N(a, b) => {
                let e = b.map_or(n, |b| b.min(n));
                if a - 1 < e { vec![(a - 1, e)] } else { Vec::new() }
            }
            Where::Every(k) => (1..=n / k).map(|m| (m * k - 1, m * k)).collect(),
        };
        if ranges.is_empty() && l.user {
            notes.push(format!("{}: 当たる所がありません（図形 {n} 枚）", l.origin));
        }
        out.push(Hit { line: i, ranges });
    }
    Ok(out)
}

/// ラベルの列の中を左から重ならないように探す: 要素の境目で始まり要素の境目で終わる当たりだけ（GDR-ANIM-040）
pub fn find(labels: &[Option<String>], f: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < labels.len() {
        let mut acc = String::new();
        let mut j = i;
        let mut hit = false;
        while j < labels.len() {
            let Some(s) = &labels[j] else { break };
            acc.push_str(s);
            j += 1;
            if acc == f {
                hit = true;
                break;
            }
            if acc.len() >= f.len() || !f.starts_with(acc.as_str()) {
                break;
            }
        }
        if hit {
            out.push((i, j));
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lab(s: &str) -> Vec<Option<String>> {
        s.chars().map(|c| (c != '_').then(|| c.to_string())).collect()
    }

    /// 書式と誤り
    #[test]
    fn parse_lines() {
        let l = parse("find=999999 color=auto slow=0.3 # c\nn=101-110 color=#ffd60a\nevery=500 hold=1\nn=763- ease=auto\n", "t.txt", true).unwrap();
        assert_eq!(l.len(), 4);
        assert_eq!(l[0].at, Where::Find("999999".into()));
        assert_eq!(l[0].fx.color, Some(V::Auto));
        assert_eq!(l[0].fx.slow, Some(V::Val(0.3)));
        assert_eq!(l[0].fx.hold, None);
        assert_eq!(l[1].at, Where::N(101, Some(110)));
        assert_eq!(l[1].fx.color, Some(V::Val([255.0, 214.0, 10.0])));
        assert_eq!(l[2].at, Where::Every(500));
        assert_eq!(l[3].at, Where::N(763, None));
        assert_eq!(l[1].origin, "t.txt の 2 行目");
        let e = |t: &str, m: &str| {
            let r = parse(t, "t.txt", true).unwrap_err();
            assert!(r.contains(m), "{t}: {r}");
        };
        e("color=ff0000", "どこで");
        e("n=3", "何を");
        e("n=3 find=1 color=auto", "1 行に 1 つ");
        e("n=3 color=auto color=auto", "2 回");
        e("n=0 color=auto", "1 以上");
        e("n=5-3 color=auto", "始め ≤ 終わり");
        e("every=0 color=auto", "1 以上");
        e("n=3 zoom=2", "次のスプリント");
        e("n=3 t=1", "次のスプリント");
        e("n=3 blink=1", "知らないキー");
        e("n=3 slow=9", "0〜5");
        e("n=3 color=red", "rrggbb");
        e("find=\" \" color=auto", "空");
        e("n=3 color=auto\ncolor=auto x", "2 行目");
        assert!(load("pi-feynman").unwrap()[0].fx.slow.is_some());
        assert!(load("none").unwrap().is_empty());
        assert!(load("./ない台本.txt").unwrap_err().contains("pi-feynman"));
    }

    /// find は要素の境目にそろう当たりだけ・重ならない・区切りをまたがない
    #[test]
    fn find_rules() {
        assert_eq!(find(&lab("1999999999999"), "999999"), [(1, 7), (7, 13)]);
        assert_eq!(find(&lab("12_12"), "12"), [(0, 2), (3, 5)]);
        assert_eq!(find(&lab("1_2"), "12"), Vec::<(usize, usize)>::new());
        let mixed: Vec<Option<String>> = vec![Some("届".into()), Some("け".into()), Some("(・∀・)".into()), Some("(´∀｀)".into())];
        assert_eq!(find(&mixed, "届け(・∀・)"), [(0, 3)]);
        assert_eq!(find(&mixed, "∀"), Vec::<(usize, usize)>::new());
        assert_eq!(find(&mixed, "(・∀・)(´∀｀)"), [(2, 4)]);
    }

    /// 列の番号に解く
    #[test]
    fn resolve_lines() {
        let l = parse("n=3-5 color=auto\nn=8- color=auto\nevery=4 color=auto\nn=20 color=auto\nfind=77 color=auto", "t", true).unwrap();
        let mut notes = Vec::new();
        let h = resolve(&l, Some(&lab("1234567777")), 10, &mut notes).unwrap();
        assert_eq!(h[0].ranges, [(2, 5)]);
        assert_eq!(h[1].ranges, [(7, 10)]);
        assert_eq!(h[2].ranges, [(3, 4), (7, 8)]);
        assert!(h[3].ranges.is_empty());
        assert_eq!(h[4].ranges, [(6, 8), (8, 10)]);
        assert_eq!(notes.len(), 1);
        assert!(resolve(&l, None, 10, &mut notes).unwrap_err().contains("find"));
        // 既定の台本は当たりが 0 でも黙る
        let mut notes = Vec::new();
        resolve(&load("pi-feynman").unwrap(), Some(&lab("31415")), 5, &mut notes).unwrap();
        assert!(notes.is_empty());
    }
}
