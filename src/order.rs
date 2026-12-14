//! 並び（GDR-DEV-006）: 何番目に何を置くか。並びの決まり（自由・円周率・数字の列・乱数・文のビット・文の順）と
//! 文の順の尾・円周率の桁・乱数の並び・1 ラウンドに探す図形の縛り `Fixed`。字形の表と文の源は知らない。

use crate::geom::Kinds;
use std::fmt::Write;

/// 1 ラウンドに探す図形の縛り（GDR-FIT-016・GDR-FIT-021・GDR-FIT-026）: なし・この字（並びの縛り）・この文の字（文の順の字。文の字だけの縛りで探す）・
/// この種類（文の順を置き終えて・文の字の番の間に図形で埋める）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fixed {
    Free,
    Glyph(u8),
    Text(u8),
    Fill(Kinds),
}

impl Fixed {
    /// 字を決めた縛りの字（並びの字か文の字）
    pub fn glyph(self) -> Option<u8> {
        match self {
            Fixed::Glyph(d) | Fixed::Text(d) => Some(d),
            _ => None,
        }
    }
}

/// 文の字を置く時（`--digit-order-text-at`。GDR-FIT-026・GDR-FIT-027）
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum At {
    /// 頭から（今まで）
    #[default]
    Head,
    /// 補う図形の後の最後の L ラウンド
    Tail,
    /// 補う図形の間に等しく散らす
    Spread,
    /// 最後の L ラウンドに、決めた位置へ探さずに置く（文のブロック）
    Block,
}

impl At {
    pub fn parse(s: &str) -> At {
        match s {
            "tail" => At::Tail,
            "spread" => At::Spread,
            "block" => At::Block,
            _ => At::Head,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            At::Head => "head",
            At::Tail => "tail",
            At::Spread => "spread",
            At::Block => "block",
        }
    }
}

/// 並びの決まり（GDR-DEV-006）
#[derive(Clone, Debug, PartialEq)]
pub enum Rule {
    /// 自由（字も探す。`--digit-order free`）
    Free,
    /// 円周率の順（`--digit-order pi`）
    Pi,
    /// 数字の列を繰り返す（`--digit-order 0〜9 の列`）
    List,
    /// 置いてよい字から乱数で（`--digit-order random`。GDR-FIT-020）
    Random,
    /// 埋めた文のビット（GDR-IO-025）: 文のバイトの数と、時刻付きの歌詞（--video ではコマの時刻の行を埋め、並びには入れない）
    Bits { bytes: usize, lyrics: Option<crate::bits::Lyrics> },
    /// 文の順（GDR-FIT-020）: 文の字の数と、頼んだ尾（文が図形の数より短いときの残り。効くかは `len` と図形の数で決まる）
    Text { len: usize, tail: Tail },
}

/// 文の順の尾（`--digit-order-fill`。GDR-FIT-021・022）: 文が尽きた後に置くもの
#[derive(Clone, Debug, PartialEq)]
pub enum Tail {
    /// 文を頭から繰り返す（`repeat`）
    Repeat,
    /// 図形で補う（`--shape` と同じ書き方）
    Shapes(Kinds),
    /// 顔文字で補う（頭の whole 枚は丸ごと・custom は `--digit-order-fill-kaomoji` の一覧か）。並びは顔文字の分まで延びている
    Kaomoji { whole: usize, custom: bool },
}

impl Tail {
    /// metadata の `digit-order-fill` の値
    fn label(&self) -> String {
        match self {
            Tail::Repeat => "repeat".to_string(),
            Tail::Shapes(k) => k.label(),
            Tail::Kaomoji { whole, custom } => format!("kaomoji digit-order-fill-kaomoji-whole={whole} digit-order-fill-kaomoji={}", if *custom { "custom" } else { "builtin" }),
        }
    }
}

/// メーター・流れる列の数字の書き方（GDR-FIT-016）
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meter {
    /// 頭の字の後に小数点を書くか
    pub point: bool,
    /// 頭の字が整数の部分か（小数の k 桁目が列の添字 k。でなければ k 桁目が k − 1）
    pub lead: bool,
}

/// 並び: 決まりと、置く順の数字の番号
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    /// 決まり
    pub rule: Rule,
    /// 置く順の数字（空なら数字も探す = free）
    pub seq: Vec<u8>,
    /// 図形の数（円周率の桁の数・格子ならマスの数）
    pub n: usize,
    /// 文の字を置く時（GDR-FIT-026。文の順で図形で補うときだけ head 以外になる）
    pub at: At,
}

impl Order {
    /// `--digit-order` を読む: free・pi・数字の列。n は図形の数（pi の桁の数）
    pub fn new(order: &str, n: usize) -> Result<Order, String> {
        let (rule, seq) = match order {
            "free" => (Rule::Free, Vec::new()),
            "pi" => (Rule::Pi, pi_digits(n.max(1))),
            "random" => (Rule::Random, Vec::new()),
            s if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => (Rule::List, s.bytes().map(|b| b - b'0').collect()),
            s => return Err(format!("--digit-order は free・pi・数字の列（0〜9）です: {s}")),
        };
        Ok(Order { rule, seq, n, at: At::Head })
    }

    /// 自由か（並びの縛りがなく、字も探す）
    pub fn is_free(&self) -> bool {
        self.seq.is_empty()
    }

    /// 文の順か（GDR-FIT-020）
    pub fn is_text(&self) -> bool {
        matches!(self.rule, Rule::Text { .. })
    }

    /// 並びを置き終えたら埋める図形の種類（文の順で、図形で補うと頼み、文が図形の数より短いときだけ。GDR-FIT-021）
    pub fn fill(&self) -> Option<Kinds> {
        match &self.rule {
            Rule::Text { len, tail: Tail::Shapes(k) } if *len < self.n => Some(*k),
            _ => None,
        }
    }

    /// metadata の頭の `digit-order` の値（文の順は text。ほかは付けた値 given）
    pub fn meta_order<'a>(&self, given: &'a str) -> &'a str {
        if self.is_text() { "text" } else { given }
    }

    /// metadata の文の順の鍵（文そのものは書かず字の数と尾だけ）
    pub fn meta_text(&self) -> Option<String> {
        match &self.rule {
            Rule::Text { len, tail } => Some(format!(" digit-order-text={len}chars digit-order-fill={}", tail.label())),
            _ => None,
        }
    }

    /// 時刻付きの歌詞（埋めた文が歌詞で、--video でコマごとに引くとき）
    pub fn lyrics(&self) -> Option<&crate::bits::Lyrics> {
        match &self.rule {
            Rule::Bits { lyrics, .. } => lyrics.as_ref(),
            _ => None,
        }
    }

    /// metadata の埋めた文の鍵（文そのものは書かずバイトの数だけ。0 バイトなら書かない）
    pub fn meta_message(&self) -> Option<String> {
        match self.rule {
            Rule::Bits { bytes, .. } if bytes > 0 => Some(format!(" digit-message={bytes}bytes")),
            _ => None,
        }
    }

    /// メーター・流れる列の数字の書き方（円周率は「3.」と小数の桁の番号・ファインマン・ポイント）
    pub fn meter(&self) -> Meter {
        match self.rule {
            Rule::Pi => Meter { point: true, lead: true },
            _ => Meter::default(),
        }
    }

    /// 置く順を乱数で決める（置いてよい字 set から n 個。seed で決まる）
    pub fn randomize(&mut self, set: &[u8], n: usize, seed: u64) {
        let mut r = crate::rng::Rng::new(seed ^ 0x9E37_79B9_7F4A_7C15);
        self.seq = (0..n.max(1)).map(|_| set[r.n(set.len() as u64) as usize]).collect();
    }

    /// 置いた数 placed の次の縛り: 並びがなければ Free・並びの中なら Glyph（文の順の文の字なら Text）・埋める種類があり並びを置き終えたら Kind（GDR-FIT-021）。
    /// 置く時が head のときの決め方（ほかの置く時は `scheduled` と `due` でラウンドの番号から決める。GDR-FIT-026）
    pub fn fixed(&self, placed: usize) -> Fixed {
        match (self.seq.is_empty(), self.fill()) {
            (true, _) => Fixed::Free,
            (false, Some(k)) if placed >= self.seq.len() => Fixed::Fill(k),
            _ => {
                let i = placed % self.seq.len();
                let d = self.seq[i];
                // 文の順の文の字（繰り返しは全部が文。顔文字で補う字は並びの字）
                match &self.rule {
                    Rule::Text { tail: Tail::Repeat, .. } => Fixed::Text(d),
                    Rule::Text { len, .. } if i < *len => Fixed::Text(d),
                    _ => Fixed::Glyph(d),
                }
            }
        }
    }

    /// 文の字をラウンドの番号で割り当てるか（置く時が head でなく、補う図形があるとき。GDR-FIT-026）
    pub fn scheduled(&self) -> bool {
        self.at != At::Head && self.fill().is_some()
    }

    /// 文の字 k（0 始まり）の番のラウンド（1 始まり）。rounds はラウンドの数 N、文の字の数 L は並びの長さ（GDR-FIT-026）。
    /// tail・block は N − L + 1 + k、spread は ⌊(k + 0.5)·N ÷ L⌋ + 1
    pub fn due(&self, k: usize, rounds: usize) -> usize {
        let l = self.seq.len().max(1);
        match self.at {
            At::Spread => ((k as f64 + 0.5) * rounds as f64 / l as f64).floor() as usize + 1,
            _ => (rounds + 1 + k).saturating_sub(l).max(1),
        }
    }
}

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

    /// 決まりと尾の組ごとの問いの答え（GDR-DEV-006）: 自由か・頭と文の終わりの縛り・補う図形・文の順か・メーター・歌詞・metadata の 3 つの差し込み口
    #[test]
    fn answers_by_rule_and_tail() {
        let k = Kinds::parse("ellipse,rect").unwrap();
        let lrc = crate::bits::Lyrics::parse("[00:01.00]a\n").unwrap();
        let o = |rule: Rule, seq: &[u8]| Order { rule, seq: seq.to_vec(), n: 5, at: At::Head };
        let text = |len: usize, tail: Tail| Order { rule: Rule::Text { len, tail }, seq: vec![0; len.min(5)], n: 5, at: At::Head };
        let pi = Meter { point: true, lead: true };
        let none = Meter::default();
        #[rustfmt::skip]
        let rows: Vec<(&str, Order, bool, Fixed, Fixed, Option<Kinds>, bool, Meter, bool, &str, Option<&str>, Option<&str>)> = vec![
            // 名前・並び・自由か・fixed(0)・fixed(2)・補う図形・文の順か・メーター・歌詞・meta_order・meta_text・meta_message
            ("free", o(Rule::Free, &[]), true, Fixed::Free, Fixed::Free, None, false, none.clone(), false, "free", None, None),
            ("pi", o(Rule::Pi, &[3, 1, 4]), false, Fixed::Glyph(3), Fixed::Glyph(4), None, false, pi, false, "free", None, None),
            ("list", o(Rule::List, &[1, 2]), false, Fixed::Glyph(1), Fixed::Glyph(1), None, false, none.clone(), false, "free", None, None),
            ("random", o(Rule::Random, &[7, 8, 9]), false, Fixed::Glyph(7), Fixed::Glyph(9), None, false, none.clone(), false, "free", None, None),
            ("bits", o(Rule::Bits { bytes: 3, lyrics: None }, &[0, 1]), false, Fixed::Glyph(0), Fixed::Glyph(0), None, false, none.clone(), false, "free", None, Some(" digit-message=3bytes")),
            ("bits 0 バイト", o(Rule::Bits { bytes: 0, lyrics: None }, &[0]), false, Fixed::Glyph(0), Fixed::Glyph(0), None, false, none.clone(), false, "free", None, None),
            ("lyrics", o(Rule::Bits { bytes: 1, lyrics: Some(lrc) }, &[]), true, Fixed::Free, Fixed::Free, None, false, none.clone(), true, "free", None, Some(" digit-message=1bytes")),
            ("text repeat", text(2, Tail::Repeat), false, Fixed::Text(0), Fixed::Text(0), None, true, none.clone(), false, "text", Some(" digit-order-text=2chars digit-order-fill=repeat"), None),
            ("text shapes 短い", text(2, Tail::Shapes(k)), false, Fixed::Text(0), Fixed::Fill(k), Some(k), true, none.clone(), false, "text", Some(" digit-order-text=2chars digit-order-fill=ellipse,rect"), None),
            ("text shapes 長い", text(5, Tail::Shapes(k)), false, Fixed::Text(0), Fixed::Text(0), None, true, none.clone(), false, "text", Some(" digit-order-text=5chars digit-order-fill=ellipse,rect"), None),
            ("text kaomoji", text(2, Tail::Kaomoji { whole: 40, custom: false }), false, Fixed::Text(0), Fixed::Text(0), None, true, none.clone(), false, "text", Some(" digit-order-text=2chars digit-order-fill=kaomoji digit-order-fill-kaomoji-whole=40 digit-order-fill-kaomoji=builtin"), None),
            ("text kaomoji custom", text(2, Tail::Kaomoji { whole: 3, custom: true }), false, Fixed::Text(0), Fixed::Text(0), None, true, none.clone(), false, "text", Some(" digit-order-text=2chars digit-order-fill=kaomoji digit-order-fill-kaomoji-whole=3 digit-order-fill-kaomoji=custom"), None),
        ];
        for (name, od, free, f0, f2, fill, is_text, meter, lyr, mo, mt, mm) in rows {
            assert_eq!(od.is_free(), free, "{name}");
            assert_eq!(od.fixed(0), f0, "{name}");
            assert_eq!(od.fixed(2), f2, "{name}");
            assert_eq!(od.fill(), fill, "{name}");
            assert_eq!(od.is_text(), is_text, "{name}");
            assert_eq!(od.meter(), meter, "{name}");
            assert_eq!(od.lyrics().is_some(), lyr, "{name}");
            assert_eq!(od.meta_order("free"), mo, "{name}");
            assert_eq!(od.meta_text().as_deref(), mt, "{name}");
            assert_eq!(od.meta_message().as_deref(), mm, "{name}");
        }
    }

    /// 文の字の番のラウンド（GDR-FIT-026）: tail は最後の L ラウンド・spread は 1〜N で狭義に増える・head は割り当てない
    #[test]
    fn due_rounds_by_at() {
        let k = Kinds::parse("ellipse").unwrap();
        let mk = |at: At, l: usize, n: usize| Order { rule: Rule::Text { len: l, tail: Tail::Shapes(k) }, seq: vec![0; l], n, at };
        let t = mk(At::Tail, 3, 10);
        assert!(t.scheduled());
        assert_eq!((0..3).map(|i| t.due(i, 10)).collect::<Vec<_>>(), vec![8, 9, 10]);
        let b = mk(At::Block, 2, 5);
        assert_eq!((0..2).map(|i| b.due(i, 5)).collect::<Vec<_>>(), vec![4, 5]);
        for n in 2..60 {
            for l in 1..n {
                let s = mk(At::Spread, l, n);
                let r: Vec<usize> = (0..l).map(|i| s.due(i, n)).collect();
                assert!(r[0] >= 1 && r[l - 1] <= n, "{l}/{n} {r:?}");
                assert!(r.windows(2).all(|w| w[0] < w[1]), "{l}/{n} {r:?}");
            }
        }
        // head・補う図形がない（文が図形の数以上）は割り当てない
        assert!(!mk(At::Head, 3, 10).scheduled());
        assert!(!mk(At::Tail, 10, 10).scheduled());
        // 顔文字で補う並びの字は文の字でない
        let kao = Order { rule: Rule::Text { len: 1, tail: Tail::Kaomoji { whole: 0, custom: false } }, seq: vec![4, 5], n: 2, at: At::Head };
        assert_eq!((kao.fixed(0), kao.fixed(1)), (Fixed::Text(4), Fixed::Glyph(5)));
    }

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
}
