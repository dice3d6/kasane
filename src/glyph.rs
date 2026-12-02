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

/// 0〜9 の字形の表（フォントと曲線を分ける数ごとに作る。`Target` が持つ）
#[derive(Clone, Debug, PartialEq)]
pub struct Glyphs {
    pub g: Vec<Glyph>,
    pub font: String,
    pub curve: usize,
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

    /// Swift の層の輪郭の列を読む（書式は platform/swift/Glyph.swift の頭）
    pub fn parse(text: &str, font: &str, curve: usize) -> Result<Glyphs, String> {
        let n = curve.max(1);
        let mut raw: Vec<Vec<Vec<(f64, f64)>>> = Vec::new();
        let mut cur: Vec<(f64, f64)> = Vec::new();
        let close = |cur: &mut Vec<(f64, f64)>, g: &mut Vec<Vec<(f64, f64)>>| {
            if cur.len() >= 3 {
                g.push(std::mem::take(cur));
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
                "G" => {
                    if let Some(g) = raw.last_mut() {
                        close(&mut cur, g);
                    }
                    raw.push(Vec::new());
                }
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
        Ok(Glyphs { g, font: font.to_string(), curve: n })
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
    }
}
