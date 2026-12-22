//! 表から読むオプション（GDR-ANIM-028 の実装の決まり）。「名前・型と範囲・既定・説明」の 1 つの表から、
//! 引数の読み取り・範囲の検査・使い方の文を作る。部品箱の演出（`--parts-hype-*`）と、音のオプションで使う。

/// オプションの値の型と範囲・既定
pub enum Ty {
    /// 数（下限・上限・既定）
    Num(f64, f64, f64),
    /// 数（下限・上限）。既定は場合で決まる（説明の語）。付けなければ値は NaN
    NumOr(f64, f64, &'static str),
    /// 決まった語のどれか（語・既定）。`新しい語=前からの語` と書くと両方読み、値は前からの語になる（`Words` も。GDR-CLI-011）
    Choice(&'static [&'static str], &'static str),
    /// 文字（既定。空も書ける）
    Text(&'static str),
    /// 数をカンマで並べる（下限・上限・既定。段ごとの値。GDR-ANIM-030）
    Nums(f64, f64, &'static str),
    /// 数をカンマで並べる（下限・上限）。既定は場合で決まる（説明の語）。付けなければ空（GDR-ANIM-032）
    NumsOr(f64, f64, &'static str),
    /// 数か `auto` をカンマで並べる（下限・上限・既定。`auto` は場合で決まる）（GDR-IO-029）
    NumsAuto(f64, f64, &'static str),
    /// 決まった語をカンマで並べる（語・既定）
    Words(&'static [&'static str], &'static str),
    /// 色 1 つ（rrggbb。既定）
    Color(&'static str),
    /// 色をカンマで並べる（既定。空は「既定の色」）
    Colors(&'static str),
    /// 色か `auto` をカンマで並べる（段ごとの色。`auto` はその段は場合で決まる。既定）（GDR-ANIM-033）
    ColorsAuto(&'static str),
    /// 文字をカンマで決まった数だけ並べる（数・既定）。`off` は全部空
    List(usize, &'static str),
}

pub struct Spec {
    pub name: &'static str,
    pub ty: Ty,
    pub help: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Num(f64),
    Str(String),
    Colors(Vec<[f64; 3]>),
    List(Vec<String>),
}

/// 1 つの表の値（頭の名前 `--parts-hype-` などと、表の順の値）
#[derive(Clone)]
pub struct Set {
    prefix: &'static str,
    specs: &'static [Spec],
    vals: Vec<Val>,
    given: Vec<bool>,
}

/// 色 1 つ（rrggbb。# は付いていても読む）
pub fn color(v: &str) -> Option<[f64; 3]> {
    let h = v.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64;
    Some([c(0), c(2), c(4)])
}

/// 表の語 1 つの、使い方に出す語と値にする語（`新しい語=前からの語`。`=` がなければ同じ）
fn both(w: &'static str) -> (&'static str, &'static str) {
    w.split_once('=').unwrap_or((w, w))
}

/// 書いた語を、値にする語へ寄せる
fn word(ws: &[&'static str], v: &str) -> Option<&'static str> {
    ws.iter().map(|w| both(w)).find(|(new, old)| v == *new || v == *old).map(|w| w.1)
}

/// 値にする語（表の既定）を、使い方に出す語に
fn new_word(ws: &[&'static str], d: &str) -> String {
    ws.iter().map(|w| both(w)).find(|w| w.1 == d).map_or(d, |w| w.0).to_string()
}

/// 使い方と誤りの文に並べる語
fn shown(ws: &[&'static str], sep: &str) -> String {
    ws.iter().map(|w| both(w).0).collect::<Vec<_>>().join(sep)
}

fn parse(prefix: &str, s: &Spec, v: &str) -> Result<Val, String> {
    let k = format!("{prefix}{}", s.name);
    match &s.ty {
        Ty::Num(lo, hi, _) | Ty::NumOr(lo, hi, _) => {
            let x: f64 = v.trim().parse().map_err(|_| format!("{k} の値が読めません: {v}"))?;
            if !x.is_finite() || x < *lo || x > *hi {
                return Err(format!("{k} は {}〜{} です: {v}", fmt(*lo), fmt(*hi)));
            }
            Ok(Val::Num(x))
        }
        Ty::Choice(ws, _) => word(ws, v).map(|w| Val::Str(w.to_string())).ok_or_else(|| format!("{k} は {} です: {v}", shown(ws, "・"))),
        Ty::Text(_) => Ok(Val::Str(v.to_string())),
        Ty::Nums(lo, hi, _) | Ty::NumsOr(lo, hi, _) => {
            for x in v.split(',') {
                let n: f64 = x.trim().parse().map_err(|_| format!("{k} の値が読めません: {x}"))?;
                if !n.is_finite() || n < *lo || n > *hi {
                    return Err(format!("{k} は {}〜{} をカンマで並べます: {v}", fmt(*lo), fmt(*hi)));
                }
            }
            Ok(Val::Str(v.to_string()))
        }
        Ty::NumsAuto(lo, hi, _) => {
            for x in v.split(',').map(str::trim).filter(|x| *x != "auto") {
                if !x.parse::<f64>().is_ok_and(|n| n >= *lo && n <= *hi) {
                    return Err(format!("{k} は {}〜{} か auto をカンマで並べます: {v}", fmt(*lo), fmt(*hi)));
                }
            }
            Ok(Val::Str(v.to_string()))
        }
        Ty::Words(ws, _) => {
            let l: Option<Vec<&str>> = v.split(',').map(|x| word(ws, x.trim())).collect();
            l.map(|l| Val::Str(l.join(","))).ok_or_else(|| format!("{k} は {} をカンマで並べます: {v}", shown(ws, "・")))
        }
        Ty::Color(_) => color(v).map(|c| Val::Colors(vec![c])).ok_or(format!("{k} の色は rrggbb（16 進 6 桁）です: {v}")),
        Ty::Colors(_) => {
            if v.trim().is_empty() {
                return Ok(Val::Colors(Vec::new()));
            }
            v.split(',').map(|w| color(w).ok_or(format!("{k} の色は rrggbb（16 進 6 桁）をカンマで並べます: {w}"))).collect::<Result<Vec<_>, _>>().map(Val::Colors)
        }
        Ty::ColorsAuto(_) => {
            for w in v.split(',') {
                if w.trim() != "auto" && color(w).is_none() {
                    return Err(format!("{k} は色（rrggbb）か auto をカンマで並べます: {w}"));
                }
            }
            Ok(Val::Str(v.to_string()))
        }
        Ty::List(n, _) => {
            if v == "off" {
                return Ok(Val::List(vec![String::new(); *n]));
            }
            let l: Vec<String> = v.split(',').map(|x| x.trim().to_string()).collect();
            if l.len() != *n {
                return Err(format!("{k} は {n} 個の文字をカンマで並べるか off です（今は {} 個）: {v}", l.len()));
            }
            Ok(Val::List(l))
        }
    }
}

fn default(s: &Spec) -> Val {
    match &s.ty {
        Ty::Num(_, _, d) => Val::Num(*d),
        Ty::NumOr(..) => Val::Num(f64::NAN),
        Ty::NumsOr(..) => Val::Str(String::new()),
        Ty::Choice(_, d) | Ty::Text(d) | Ty::Nums(_, _, d) | Ty::NumsAuto(_, _, d) | Ty::Words(_, d) | Ty::ColorsAuto(d) => Val::Str(d.to_string()),
        Ty::Color(d) => Val::Colors(vec![color(d).expect("表の既定の色")]),
        Ty::Colors(d) => Val::Colors(if d.is_empty() { Vec::new() } else { d.split(',').map(|w| color(w).expect("表の既定の色")).collect() }),
        Ty::List(_, d) => Val::List(d.split(',').map(|x| x.to_string()).collect()),
    }
}

fn fmt(x: f64) -> String {
    format!("{x}")
}

impl std::fmt::Debug for Set {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Set").field("prefix", &self.prefix).field("vals", &self.vals).finish()
    }
}

/// 値と、指定したかどうかで比べる（表は同じもの）
impl PartialEq for Set {
    fn eq(&self, o: &Set) -> bool {
        let same = |a: &Val, b: &Val| match (a, b) {
            (Val::Num(x), Val::Num(y)) => x.to_bits() == y.to_bits(),
            _ => a == b,
        };
        self.prefix == o.prefix && self.vals.len() == o.vals.len() && self.vals.iter().zip(&o.vals).all(|(a, b)| same(a, b)) && self.given == o.given
    }
}

impl Set {
    pub fn new(prefix: &'static str, specs: &'static [Spec]) -> Set {
        Set { prefix, specs, vals: specs.iter().map(default).collect(), given: vec![false; specs.len()] }
    }

    /// 引数 a が表のオプションなら、値を読んで true。表のオプションでなければ false
    pub fn take(&mut self, a: &str, it: &mut impl Iterator<Item = String>) -> Result<bool, String> {
        let Some(name) = a.strip_prefix(self.prefix) else { return Ok(false) };
        let Some(i) = self.specs.iter().position(|s| s.name == name) else { return Ok(false) };
        if self.given[i] {
            return Err(format!("{a} が 2 回あります"));
        }
        let v = it.next().ok_or(format!("{a} に値がありません"))?;
        self.vals[i] = parse(self.prefix, &self.specs[i], &v)?;
        self.given[i] = true;
        Ok(true)
    }

    /// 作風の値を入れる（付けていない名前だけ。付けたオプション > 作風 > 表の既定。GDR-FIT-018）
    pub fn preset(&mut self, name: &str, v: &str) -> Result<(), String> {
        let i = self.specs.iter().position(|s| s.name == name).unwrap_or_else(|| panic!("表にないオプション: {name}"));
        if !self.given[i] {
            self.vals[i] = parse(self.prefix, &self.specs[i], v)?;
        }
        Ok(())
    }

    /// 値を入れて指定したことにする（ファイルから読んだ値を別の名前の値に移すとき。GDR-ANIM-040）
    pub fn force(&mut self, name: &str, v: &str) -> Result<(), String> {
        let i = self.specs.iter().position(|s| s.name == name).unwrap_or_else(|| panic!("表にないオプション: {name}"));
        self.vals[i] = parse(self.prefix, &self.specs[i], v)?;
        self.given[i] = true;
        Ok(())
    }

    /// 指定しなかったことにして既定に戻す（値を別の名前へ移した後。GDR-ANIM-040）
    pub fn clear(&mut self, name: &str) {
        let i = self.specs.iter().position(|s| s.name == name).unwrap_or_else(|| panic!("表にないオプション: {name}"));
        self.vals[i] = default(&self.specs[i]);
        self.given[i] = false;
    }

    /// 表の名前の全部（頭の名前を付けて）
    #[cfg(test)]
    pub fn names(&self) -> Vec<String> {
        self.specs.iter().map(|s| format!("{}{}", self.prefix, s.name)).collect()
    }

    /// どれかを指定したか（指定したオプションの名前）
    pub fn given(&self) -> Option<String> {
        self.given.iter().position(|&g| g).map(|i| format!("{}{}", self.prefix, self.specs[i].name))
    }

    /// その名前を指定したか
    pub fn is_given(&self, name: &str) -> bool {
        self.given[self.specs.iter().position(|s| s.name == name).unwrap_or_else(|| panic!("表にないオプション: {name}"))]
    }

    fn get(&self, name: &str) -> &Val {
        let i = self.specs.iter().position(|s| s.name == name).unwrap_or_else(|| panic!("表にないオプション: {name}"));
        &self.vals[i]
    }

    pub fn num(&self, name: &str) -> f64 {
        match self.get(name) {
            Val::Num(x) => *x,
            v => panic!("{name} は数ではありません: {v:?}"),
        }
    }

    pub fn str(&self, name: &str) -> &str {
        match self.get(name) {
            Val::Str(s) => s,
            v => panic!("{name} は文字ではありません: {v:?}"),
        }
    }

    pub fn color(&self, name: &str) -> [f64; 3] {
        self.colors(name)[0]
    }

    pub fn colors(&self, name: &str) -> &[[f64; 3]] {
        match self.get(name) {
            Val::Colors(c) => c,
            v => panic!("{name} は色ではありません: {v:?}"),
        }
    }

    /// 数をカンマで並べた値（`Nums`・`NumsOr`。付けない `NumsOr` は空）
    pub fn nums(&self, name: &str) -> Vec<f64> {
        let v = self.str(name);
        if v.trim().is_empty() {
            return Vec::new();
        }
        v.split(',').map(|x| x.trim().parse().unwrap_or_else(|_| panic!("{name} は数の並びではありません: {v}"))).collect()
    }

    /// 数か `auto` の並び（`NumsAuto`。`auto` は None）
    pub fn nums_auto(&self, name: &str) -> Vec<Option<f64>> {
        self.str(name).split(',').map(|x| x.trim().parse().ok()).collect()
    }

    /// 色か `auto` の並び（`ColorsAuto`。`auto` は None）
    pub fn colors_auto(&self, name: &str) -> Vec<Option<[f64; 3]>> {
        self.str(name).split(',').map(color).collect()
    }

    /// 語の並び（`Words`）
    pub fn words(&self, name: &str) -> Vec<String> {
        self.str(name).split(',').map(|w| w.trim().to_string()).collect()
    }

    pub fn list(&self, name: &str) -> &[String] {
        match self.get(name) {
            Val::List(l) => l,
            v => panic!("{name} は並びではありません: {v:?}"),
        }
    }

    /// 使い方の文（1 行に 1 つ。名前・値の範囲・既定・説明）
    /// 使い方の文から hide の名前を外す（隠した機能のオプション。読み方は変えない）
    pub fn usage_without(&self, hide: &[&str]) -> String {
        self.usage_of(|n| !hide.contains(&n))
    }

    pub fn usage(&self) -> String {
        self.usage_of(|_| true)
    }

    fn usage_of(&self, keep: impl Fn(&str) -> bool) -> String {
        self.specs
            .iter()
            .filter(|s| keep(s.name))
            .map(|s| {
                let (val, def) = match &s.ty {
                    Ty::Num(lo, hi, d) => (format!("{}〜{}", fmt(*lo), fmt(*hi)), fmt(*d)),
                    Ty::NumOr(lo, hi, d) => (format!("{}〜{}", fmt(*lo), fmt(*hi)), d.to_string()),
                    Ty::Choice(ws, d) => (shown(ws, "|"), new_word(ws, d)),
                    Ty::Text(d) => ("文字".into(), format!("「{d}」")),
                    Ty::Nums(lo, hi, d) | Ty::NumsOr(lo, hi, d) => (format!("{}〜{},…", fmt(*lo), fmt(*hi)), d.to_string()),
                    Ty::NumsAuto(lo, hi, d) => (format!("{}〜{}|auto,…", fmt(*lo), fmt(*hi)), d.to_string()),
                    Ty::Words(ws, d) => (format!("{},…", shown(ws, "|")), new_word(ws, d)),
                    Ty::Color(d) => ("rrggbb".into(), d.to_string()),
                    Ty::Colors(d) => ("rrggbb,…".into(), if d.is_empty() { "種類の色".into() } else { d.to_string() }),
                    Ty::ColorsAuto(d) => ("rrggbb|auto,…".into(), d.to_string()),
                    Ty::List(n, d) => (format!("{n} 個,…|off"), d.to_string()),
                };
                format!("      {}{} {val}  {}（既定 {def}）\n", self.prefix, s.name, s.help)
            })
            .collect()
    }
}

/// 書いたファイルの 1 語（台本 GDR-ANIM-040・オプションのファイル GDR-CLI-006 の語の切り方）
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    /// 頭が引用符で始まった語（`~/` を開かない。GDR-CLI-006）
    pub quoted: bool,
}

/// 書いたファイルの中身を、行ごとの語の並びに切る（GDR-ANIM-040・GDR-CLI-006 の共通の書式）。
/// 頭の BOM を除き、改行は LF・CRLF・CR。空白で区切り、`"…"` で囲んだ所は空白も字（引用符は語の途中でも始められ、
/// 行をまたがない。中の逃がしは `\"` と `\\` だけで、ほかの `\` はそのまま。`""` は空の語）。語の頭（行の頭か空白の直後で、
/// 引用符の外）の `#` から行末はコメント。語のない行は返さない。返すのは（1 始まりの行の番号, 語の並び）
pub fn split_lines(text: &str) -> Result<Vec<(usize, Vec<Word>)>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text).replace("\r\n", "\n").replace('\r', "\n");
    let mut out = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        let words = split_words(line).map_err(|e| format!("{} 行目: {e}", i + 1))?;
        if !words.is_empty() {
            out.push((i + 1, words));
        }
    }
    Ok(out)
}

/// 1 行を語に切る（`split_lines` の 1 行分）
pub fn split_words(line: &str) -> Result<Vec<Word>, String> {
    let mut out = Vec::new();
    let mut cs = line.chars().peekable();
    loop {
        while cs.peek().is_some_and(|c| c.is_whitespace()) {
            cs.next();
        }
        let Some(&c0) = cs.peek() else { break };
        if c0 == '#' {
            break;
        }
        let (mut w, mut inq, quoted) = (String::new(), false, c0 == '"');
        while let Some(&c) = cs.peek() {
            if !inq && c.is_whitespace() {
                break;
            }
            cs.next();
            match c {
                '"' => inq = !inq,
                '\\' if inq && matches!(cs.peek(), Some('"') | Some('\\')) => w.push(cs.next().unwrap()),
                _ => w.push(c),
            }
        }
        if inq {
            return Err("引用符 \" が閉じていません（引用符は行をまたぎません）".into());
        }
        out.push(Word { text: w, quoted });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 語の切り方（GDR-ANIM-040・GDR-CLI-006）
    #[test]
    fn split_words_rules() {
        let t = |l: &str| split_words(l).unwrap().into_iter().map(|w| w.text).collect::<Vec<_>>();
        assert_eq!(t("  find=999999   color=#ff3b30 # コメント"), ["find=999999", "color=#ff3b30"]);
        assert_eq!(t(r##"find="I love" x="" y=a"b c"d"##), ["find=I love", "x=", "y=ab cd"]);
        assert_eq!(t(r#""a \"q\" \\ \n""#), [r#"a "q" \ \n"#]);
        assert_eq!(t("# 行の頭のコメント"), Vec::<String>::new());
        assert_eq!(t(r##"a#b "#c""##), ["a#b", "#c"]);
        let w = split_words(r#""~/x" ~/y"#).unwrap();
        assert!(w[0].quoted && !w[1].quoted);
        assert!(split_words(r#"a "b"#).unwrap_err().contains("閉じていません"));
        let l = split_lines("\u{feff}a b\r\n\r\n# c\rd \"e\n").unwrap_err();
        assert!(l.starts_with("4 行目"), "{l}");
        let l = split_lines("\u{feff}a b\r\n\r\n# c\rd").unwrap();
        assert_eq!(l.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [1, 4]);
    }

    const T: &[Spec] = &[
        Spec { name: "a", ty: Ty::Num(0.0, 4.0, 1.0), help: "数" },
        Spec { name: "b", ty: Ty::Choice(&["x", "y"], "x"), help: "語" },
        Spec { name: "c", ty: Ty::Color("ffffff"), help: "色" },
        Spec { name: "d", ty: Ty::List(3, "p,q,r"), help: "並び" },
        Spec { name: "e", ty: Ty::Colors(""), help: "色の並び" },
    ];

    fn run(s: &str) -> Result<Set, String> {
        let mut set = Set::new("--t-", T);
        let mut it = s.split_whitespace().map(String::from);
        while let Some(a) = it.next() {
            if !set.take(&a, &mut it)? {
                return Err(format!("知らない: {a}"));
            }
        }
        Ok(set)
    }

    #[test]
    fn table() {
        // 既定の値を書いても、書かないのと同じ値
        let d = run("").unwrap();
        assert_eq!((d.num("a"), d.str("b"), d.color("c"), d.list("d").len(), d.colors("e").len()), (1.0, "x", [255.0; 3], 3, 0));
        let mut g = run("--t-a 1 --t-b x --t-c ffffff --t-d p,q,r").unwrap();
        assert!(g.given().is_some());
        g.given = d.given.clone();
        assert_eq!(g, d);
        // 読む・範囲の外・2 回・語・色・数
        assert_eq!(run("--t-a 2.5").unwrap().num("a"), 2.5);
        assert!(run("--t-a 5").unwrap_err().contains("0〜4"));
        assert!(run("--t-a 1 --t-a 2").unwrap_err().contains("2 回"));
        assert!(run("--t-b z").is_err());
        assert_eq!(run("--t-c #102030").unwrap().color("c"), [16.0, 32.0, 48.0]);
        assert!(run("--t-c red").is_err());
        assert!(run("--t-d p,q").unwrap_err().contains("3 個"));
        assert!(run("--t-d off").unwrap().list("d").iter().all(|s| s.is_empty()));
        assert_eq!(run("--t-e 000000,ffffff").unwrap().colors("e").len(), 2);
        assert!(run("--t-a").is_err());
        // 段ごとの数・語（カンマで並べる）
        const U: &[Spec] = &[Spec { name: "n", ty: Ty::Nums(0.0, 1.0, "0.5,0"), help: "" }, Spec { name: "w", ty: Ty::Words(&["w8", "w6"], "w8,w6"), help: "" }];
        let mut s = Set::new("--u-", U);
        assert_eq!(s.str("n"), "0.5,0");
        assert!(s.take("--u-n", &mut std::iter::once("0.2,1.5".to_string())).is_err());
        assert!(s.take("--u-w", &mut std::iter::once("w8,w7".to_string())).is_err());
        let mut s = Set::new("--u-", U);
        assert!(s.take("--u-n", &mut std::iter::once("0.2,0.9".to_string())).unwrap());
        assert!(s.usage().contains("0〜1,…"));
        // 表にないものは読まない
        let mut s = Set::new("--t-", T);
        assert!(!s.take("--t-zz", &mut std::iter::empty()).unwrap());
        assert!(!s.take("--other", &mut std::iter::empty()).unwrap());
        assert!(d.usage().lines().count() == T.len() && d.usage().contains("--t-a 0〜4"));
    }
}
