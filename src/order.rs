//! 並び（GDR-DEV-006）: 何番目に何を置くか。並びの決まり（自由・円周率・数字の列・乱数・文のビット・文の順）と
//! 文の順の尾・円周率の桁・乱数の並び・1 ラウンドに探す図形の縛り `Fixed`。字形の表と文の源は知らない。

use crate::geom::Kinds;
use std::fmt::Write;

/// 1 ラウンドに探す図形の縛り（GDR-FIT-016・GDR-FIT-021）: なし・この字（並びの縛り）・この種類（文の順を置き終えて図形で埋める）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fixed {
    Free,
    Glyph(u8),
    Fill(Kinds),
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
}

/// メーター・流れる列の数字の書き方（GDR-FIT-016）
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meter {
    /// 頭の字の後に小数点を書くか
    pub point: bool,
    /// 頭の字が整数の部分か（小数の k 桁目が列の添字 k。でなければ k 桁目が k − 1）
    pub lead: bool,
    /// 既定の印の桁（小数の桁の番号の範囲。円周率はファインマン・ポイント 762〜767）
    pub mark: Vec<(usize, usize)>,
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
    /// 文の順の文の字の数（文の順でなければ 0。GDR-FIT-020）
    pub text_len: usize,
    /// 並びを置き終えたら埋める図形の種類（None なら並びを繰り返す。GDR-FIT-021）
    pub fill: Option<Kinds>,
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
        Ok(Order { rule, seq, n, text_len: 0, fill: None })
    }

    /// 自由か（並びの縛りがなく、字も探す）
    pub fn is_free(&self) -> bool {
        self.seq.is_empty()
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
            Rule::Pi => Meter { point: true, lead: true, mark: vec![(762, 767)] },
            _ => Meter::default(),
        }
    }

    /// 置く順を乱数で決める（置いてよい字 set から n 個。seed で決まる）
    pub fn randomize(&mut self, set: &[u8], n: usize, seed: u64) {
        let mut r = crate::fit::Rng::new(seed ^ 0x9E37_79B9_7F4A_7C15);
        self.seq = (0..n.max(1)).map(|_| set[r.n(set.len() as u64) as usize]).collect();
    }

    /// 置いた数 placed の次の縛り: 並びがなければ Free・並びの中なら Glyph・埋める種類があり並びを置き終えたら Kind（GDR-FIT-021）
    pub fn fixed(&self, placed: usize) -> Fixed {
        match (self.seq.is_empty(), self.fill) {
            (true, _) => Fixed::Free,
            (false, Some(k)) if placed >= self.seq.len() => Fixed::Fill(k),
            _ => Fixed::Glyph(self.seq[placed % self.seq.len()]),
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
