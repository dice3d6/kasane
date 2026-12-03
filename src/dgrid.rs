//! 数字の格子（GDR-FIT-018）: 数字の図形を升目に並べ、1 マスに 1 字を置く（探さない）。
//! マスの割り付け・選び方に渡す値（地との差）・字の段の決め方（誤差拡散・表のディザ・等分）・動画の粒度から列の数・字を保つ。
//! 字の色は fit の評価で合わせる（このファイルは形と字だけを決める）。

/// 字の選び方（`--digit-grid-pick`。auto は呼ぶ側で 1 枚の絵は Diffuse・動画は Ordered にする）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Diffuse,
    Ordered,
    Ink,
    Delta,
}

impl Pick {
    /// 表の語を読む（auto は video で決める）
    pub fn parse(s: &str, video: bool) -> Pick {
        match s {
            "diffuse" => Pick::Diffuse,
            "ordered" => Pick::Ordered,
            "ink" => Pick::Ink,
            "delta" => Pick::Delta,
            _ if video => Pick::Ordered,
            _ => Pick::Diffuse,
        }
    }
}

/// マスの割り付け（評価の画素）。マスの番号は上の行から、行の中は左から右へ
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub cols: usize,
    pub rows: usize,
    /// 字の大きさ（字の高さの半分。0.1 単位に切り下げ）
    pub s: f64,
    /// マスの幅と高さ
    pub cw: f64,
    pub ch: f64,
    /// 格子の左上（左右・上下の余りを等分に空ける）
    pub ox: f64,
    pub oy: f64,
}

fn r1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

impl Layout {
    /// 幅 w・高さ h の絵に、列 cols のマスを割り付ける。hw は使う数字の中でいちばん広い字の箱の半分の幅（字の高さを 2 としたとき）
    pub fn new(w: usize, h: usize, cols: usize, gap: f64, hw: f64) -> Layout {
        let cols = cols.max(1);
        let s0 = w as f64 / cols as f64 / (2.0 * hw * (1.0 + gap));
        let s = ((s0 * 10.0).floor() / 10.0).max(0.1);
        let cw = 2.0 * s * hw * (1.0 + gap);
        let ch = 2.0 * s * (1.0 + gap);
        let rows = ((h as f64 / ch).floor() as usize).max(1);
        Layout { cols, rows, s, cw, ch, ox: (w as f64 - cols as f64 * cw) / 2.0, oy: (h as f64 - rows as f64 * ch) / 2.0 }
    }

    pub fn len(&self) -> usize {
        self.cols * self.rows
    }

    /// マス i の真ん中（0.1 単位。SVG に書く値と同じ）
    pub fn center(&self, i: usize) -> (f64, f64) {
        let (r, c) = (i / self.cols, i % self.cols);
        (r1(self.ox + (c as f64 + 0.5) * self.cw), r1(self.oy + (r as f64 + 0.5) * self.ch))
    }

    /// マス i が覆う画素の範囲 [x0, x1) × [y0, y1)（絵の中に切る）
    fn rect(&self, i: usize, w: usize, h: usize) -> (usize, usize, usize, usize) {
        let (r, c) = (i / self.cols, i % self.cols);
        let x0 = self.ox + c as f64 * self.cw;
        let y0 = self.oy + r as f64 * self.ch;
        let cl = |v: f64, m: usize| (v.round().max(0.0) as usize).min(m);
        (cl(x0, w), cl(x0 + self.cw, w), cl(y0, h), cl(y0 + self.ch, h))
    }
}

/// 幅 w・高さ h の絵で、マスの数が limit 以下になるいちばん大きい列の数とマスの数（2〜512 列。なければ None。GDR-ANIM-039）
pub fn max_cols(w: usize, h: usize, gap: f64, hw: f64, limit: usize) -> Option<(usize, usize)> {
    (2..=512).rev().map(|c| (c, Layout::new(w, h, c, gap, hw).len())).find(|&(_, n)| n <= limit)
}

/// 選び方に渡す値 v（0〜1）: マスの中の絵の平均の色と地の色の距離。rank はそのコマの全部のマスの中の順位、abs は距離 ÷ 255√3
pub fn values(px: &[f64], w: usize, h: usize, lay: &Layout, ground: [f64; 3], rank: bool) -> Vec<f64> {
    let n = lay.len();
    let mut v: Vec<f64> = (0..n)
        .map(|i| {
            let (x0, x1, y0, y1) = lay.rect(i, w, h);
            let (mut a, mut k) = ([0.0f64; 3], 0.0f64);
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = (y * w + x) * 3;
                    for q in 0..3 {
                        a[q] += px[p + q];
                    }
                    k += 1.0;
                }
            }
            if k == 0.0 {
                return 0.0;
            }
            (0..3).map(|q| (a[q] / k - ground[q]).powi(2)).sum::<f64>().sqrt()
        })
        .collect();
    if rank {
        let mut idx: Vec<usize> = (0..n).collect();
        idx.sort_by(|&a, &b| v[a].total_cmp(&v[b]).then(a.cmp(&b)));
        for (k, &i) in idx.iter().enumerate() {
            v[i] = (k as f64 + 0.5) / n as f64;
        }
    } else {
        let m = 255.0 * 3f64.sqrt();
        for x in &mut v {
            *x = (*x / m).clamp(0.0, 1.0);
        }
    }
    v
}

/// Bayer 4×4 の閾値（0〜15）
const BAYER: [f64; 16] = [0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.];

/// 値 v を段（0 = 墨のいちばん少ない字 〜 levels − 1 = いちばん多い字）に分ける。Delta は呼ぶ側で扱う
pub fn levels(v: &[f64], lay: &Layout, levels: usize, pick: Pick) -> Vec<usize> {
    let top = levels.max(1) - 1;
    if top == 0 {
        return vec![0; v.len()];
    }
    let l = top as f64;
    match pick {
        Pick::Ink => v.iter().map(|&x| ((x * levels as f64).floor() as usize).min(top)).collect(),
        Pick::Ordered => (0..v.len())
            .map(|i| {
                let (r, c) = (i / lay.cols, i % lay.cols);
                let th = (BAYER[(r % 4) * 4 + c % 4] + 0.5) / 16.0;
                ((v[i] * l + th).floor().max(0.0) as usize).min(top)
            })
            .collect(),
        Pick::Diffuse | Pick::Delta => {
            // Floyd–Steinberg（上の行から、行の中は左から）
            let mut e = v.to_vec();
            let mut out = vec![0usize; v.len()];
            let (rows, cols) = (lay.rows, lay.cols);
            for r in 0..rows {
                for c in 0..cols {
                    let i = r * cols + c;
                    let q = (e[i] * l).round().clamp(0.0, l);
                    out[i] = q as usize;
                    let err = e[i] - q / l;
                    if c + 1 < cols {
                        e[i + 1] += err * 7.0 / 16.0;
                    }
                    if r + 1 < rows {
                        if c > 0 {
                            e[i + cols - 1] += err * 3.0 / 16.0;
                        }
                        e[i + cols] += err * 5.0 / 16.0;
                        if c + 1 < cols {
                            e[i + cols + 1] += err / 16.0;
                        }
                    }
                }
            }
            out
        }
    }
}

/// 使う数字を墨の面積の少ない順に並べる（同じなら小さい数字が先）
pub fn by_ink(set: &[u8], ink: impl Fn(u8) -> f64) -> Vec<u8> {
    let mut v = set.to_vec();
    v.sort_by(|&a, &b| ink(a).total_cmp(&ink(b)).then(a.cmp(&b)));
    v
}

/// 動画の粒度 g から列の数（GDR-FIT-018）。g = 0 は 0（字なし）。列 = max(下限, floor(N / 2^k))、k = round(log2(1/g) / 2)
pub fn grain_cols(n: usize, min: usize, g: f64) -> usize {
    if g <= 0.0 {
        return 0;
    }
    let k = ((1.0 / g.min(1.0)).log2() / 2.0).round().max(0.0) as u32;
    (n >> k.min(31)).max(min).min(n)
}

/// 動画で字を保つ（GDR-FIT-018 の hold。実装で決めた形: 値の変化で見る）。
/// 前のコマと同じ割り付けのとき、新しい字が前の字と違っても、基準の値（前に字を決めたときの v）からの変化が段の幅（1 / 段の数）の h 倍以下なら前の字のまま。
/// h = 1 は最初の字のまま。字を替えたマスは基準の値を今の v にする。入れ替わった字の数を返す
pub fn hold(new: &mut [u8], v: &[f64], prev: &[u8], base: &mut [f64], levels: usize, h: f64) -> usize {
    let lim = if h >= 1.0 { f64::INFINITY } else { h / levels.max(1) as f64 };
    let mut changed = 0;
    for i in 0..new.len() {
        if new[i] != prev[i] && (v[i] - base[i]).abs() <= lim {
            new[i] = prev[i];
        }
        if new[i] != prev[i] {
            changed += 1;
            base[i] = v[i];
        }
    }
    changed
}

/// マスごとの字を決める: 並び seq があればマスの順にその字（繰り返し）、なければ選び方で。
/// order は使う数字を墨の少ない順に並べたもの。返すのは字と値 v（Delta と seq のときも v は求める。動画で字を保つのに使う）
#[allow(clippy::too_many_arguments)]
pub fn choose(t: &crate::fit::Target, cur: &[f64], lay: &Layout, order: &[u8], seq: Option<&[u8]>, pick: Pick, rank: bool, ground: [f64; 3], threads: usize) -> (Vec<u8>, Vec<f64>) {
    let v = values(&t.px, t.w, t.h, lay, ground, rank);
    let ds: Vec<u8> = match seq {
        Some(q) if !q.is_empty() => (0..lay.len()).map(|i| q[i % q.len()]).collect(),
        _ if pick == Pick::Delta => {
            // マスはスレッドで分けて評価する（結果は順に依らない）
            let blank = |d: u8| t.digit.as_ref().is_some_and(|dg| dg.glyphs.is_blank(d));
            let mut set = order.to_vec();
            // 同じ誤差なら空白 → 番号の小さい字（GDR-FIT-019）
            set.sort_by_key(|&d| (!blank(d), d));
            let best = |i: usize| {
                let (x, y) = lay.center(i);
                let mut best = (f64::INFINITY, 0u8);
                for &d in &set {
                    // 空白は Δ = 0。字は空白より BLANK_EPS 以上良いときだけ（白い地に白い字の計算の端数で字を置かない）
                    let dl = if blank(d) { 0.0 } else { t.digit_fixed(cur, x, y, lay.s, d).delta };
                    let lim = if best.0.is_finite() && blank(best.1) { best.0 - BLANK_EPS } else { best.0 };
                    if dl < lim {
                        best = (dl, d);
                    }
                }
                best.1
            };
            let n = lay.len();
            let th = threads.max(1).min(n.max(1));
            let chunk = n.div_ceil(th);
            let mut out = Vec::with_capacity(n);
            std::thread::scope(|sc| {
                let hs: Vec<_> = (0..th).map(|k| sc.spawn(move || (k * chunk..((k + 1) * chunk).min(n)).map(best).collect::<Vec<u8>>())).collect();
                for h in hs {
                    out.extend(h.join().unwrap());
                }
            });
            out
        }
        _ => levels(&v, lay, order.len(), pick).into_iter().map(|l| order[l]).collect(),
    };
    (ds, v)
}

/// 字が空白より良いとみなす Δ の差（差の 2 乗の和の単位。GDR-FIT-019）
const BLANK_EPS: f64 = 1e-3;

/// マス i の残りの差（絵と今の色の差の 2 乗の和。描いてよい画素だけ。`delta` の字の保ち方に使う）
fn cell_err(t: &crate::fit::Target, cur: &[f64], lay: &Layout, i: usize) -> f64 {
    let (x0, x1, y0, y1) = lay.rect(i, t.w, t.h);
    let mut e = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = y * t.w + x;
            if t.mask[p] {
                e += (0..3).map(|q| (t.px[p * 3 + q] - cur[p * 3 + q]).powi(2)).sum::<f64>();
            }
        }
    }
    e
}

/// 動画で `delta` の字を保つ（GDR-FIT-019。GDR-FIT-018 の決定にあった形）: 前のコマと同じ割り付けのとき、
/// 新しい字の残り（マスの差 + 字の Δ）が（1 − h）× 前の字の残り より小さいときだけ入れ替える。h ≥ 1 は最初の字のまま。入れ替わった字の数を返す
pub fn hold_delta(t: &crate::fit::Target, cur: &[f64], lay: &Layout, new: &mut [u8], prev: &[u8], h: f64) -> usize {
    let mut changed = 0;
    for i in 0..new.len() {
        if new[i] == prev[i] {
            continue;
        }
        if h >= 1.0 {
            new[i] = prev[i];
            continue;
        }
        let (x, y) = lay.center(i);
        let e = cell_err(t, cur, lay, i);
        let rn = e + t.digit_fixed(cur, x, y, lay.s, new[i]).delta;
        let rp = e + t.digit_fixed(cur, x, y, lay.s, prev[i]).delta;
        if rn < (1.0 - h) * rp {
            changed += 1;
        } else {
            new[i] = prev[i];
        }
    }
    changed
}

/// 行ごとのテキスト（GDR-IO-026）: マスの字を行に並べ、空白の字と見えない字（visible が false）は空白（wide なら全角）。行の終わりの空白は切り、最後の行にも LF
pub fn text(lay: &Layout, ds: &[u8], chars: &[char], visible: &[bool], wide: bool) -> String {
    let sp = if wide { '\u{3000}' } else { ' ' };
    let mut out = String::new();
    for r in 0..lay.rows {
        let line: String = (0..lay.cols)
            .map(|c| {
                let i = r * lay.cols + c;
                let ch = chars[ds[i] as usize];
                if visible[i] && !crate::glyph::is_space(ch) { ch } else { sp }
            })
            .collect();
        out.push_str(line.trim_end_matches(sp));
        out.push('\n');
    }
    out
}

/// 決めた字を置く: マスごとに色を合わせ（地の色の上で。間が 0 より大きければマスは重ならない）、並べる順（上の行から、行の中は左から）に返す。
/// マスはスレッドで分けて評価する（結果は順に依らない）
/// 空白の字（文字の格子。GDR-FIT-019）のマスは None（図形を作らない）
pub fn paint(t: &crate::fit::Target, cur: &[f64], lay: &Layout, ds: &[u8], threads: usize) -> Vec<Option<crate::fit::Shape>> {
    let n = lay.len();
    let th = threads.max(1).min(n.max(1));
    let chunk = n.div_ceil(th);
    let mut out = Vec::with_capacity(n);
    std::thread::scope(|sc| {
        let hs: Vec<_> = (0..th)
            .map(|k| {
                sc.spawn(move || {
                    (k * chunk..((k + 1) * chunk).min(n))
                        .map(|i| {
                            let blank = t.digit.as_ref().is_some_and(|dg| dg.glyphs.is_blank(ds[i]));
                            let (x, y) = lay.center(i);
                            (!blank).then(|| t.digit_fixed(cur, x, y, lay.s, ds[i]))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in hs {
            out.extend(h.join().unwrap());
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// テキスト（GDR-IO-026）: 空白の字と見えない字は空白・行の終わりを切る・字のない行は空・最後にも LF
    #[test]
    fn text_rows() {
        let lay = Layout { cols: 3, rows: 3, s: 1.0, cw: 2.0, ch: 2.0, ox: 0.0, oy: 0.0 };
        let chars = ['\u{3000}', '／', '＿'];
        let ds = [1, 0, 2, 0, 0, 0, 2, 1, 1];
        let vis = [true, true, true, true, true, true, true, false, true];
        assert_eq!(text(&lay, &ds, &chars, &vis, true), "／\u{3000}＿\n\n＿\u{3000}／\n");
        assert_eq!(text(&lay, &[1, 0, 0, 0, 0, 0, 0, 0, 1], &['0', '1', '2'], &[true; 9], false), "100\n000\n001\n");
        assert_eq!(text(&lay, &[1, 0, 0, 0, 0, 0, 0, 0, 1], &[' ', '1'], &[true; 9], false), "1\n\n  1\n");
    }

    #[test]
    fn layout_fits_and_centers() {
        // 幅 100・10 列・間 0・字の箱の半分の幅 0.5 → s = 10、マスは 10×20、行 = floor(55/20) = 2、上下に 7.5 ずつ空ける
        let l = Layout::new(100, 55, 10, 0.0, 0.5);
        assert_eq!((l.cols, l.rows, l.s), (10, 2, 10.0));
        assert_eq!((l.cw, l.ch, l.ox, l.oy), (10.0, 20.0, 0.0, 7.5));
        assert_eq!(l.center(0), (5.0, 17.5));
        assert_eq!(l.center(11), (15.0, 37.5));
        // s は 0.1 単位に切り下げる（はみ出さない）
        let l = Layout::new(97, 50, 10, 0.15, 0.637);
        assert_eq!(l.s, (l.s * 10.0).round() / 10.0);
        assert!(l.cw * l.cols as f64 <= 97.0 && l.ox >= 0.0);
        assert!(l.rows as f64 * l.ch <= 50.0);
        // 高さに 1 行も入らなくても 1 行
        assert_eq!(Layout::new(100, 3, 10, 0.0, 0.5).rows, 1);
    }

    #[test]
    fn max_cols_under_limit() {
        // 縦長 540×960・間 0.05・Menlo-Bold の 0/1（0.637）: 72 列 = 5832 マス・73 列 = 6059 マス（レビューの実測）
        let (c, n) = max_cols(540, 960, 0.05, 0.637, 6000).unwrap();
        assert_eq!((c, n), (72, 5832));
        assert!(Layout::new(540, 960, c + 1, 0.05, 0.637).len() > 6000);
        assert_eq!(max_cols(540, 960, 0.05, 0.637, 1), None);
    }

    #[test]
    fn values_rank_and_abs() {
        let lay = Layout::new(4, 2, 2, 0.0, 0.5); // s = 2・マス 2×4 → 1 行
        assert_eq!((lay.cols, lay.rows), (2, 1));
        let mut px = vec![0.0; 4 * 2 * 3];
        for y in 0..2 {
            for x in 2..4 {
                for q in 0..3 {
                    px[(y * 4 + x) * 3 + q] = 255.0;
                }
            }
        }
        assert_eq!(values(&px, 4, 2, &lay, [0.0; 3], true), vec![0.25, 0.75]);
        let a = values(&px, 4, 2, &lay, [0.0; 3], false);
        assert_eq!(a[0], 0.0);
        assert!((a[1] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn levels_by_pick() {
        let lay = Layout { cols: 4, rows: 1, s: 1.0, cw: 1.0, ch: 1.0, ox: 0.0, oy: 0.0 };
        let v = [0.1, 0.4, 0.6, 0.9];
        assert_eq!(levels(&v, &lay, 2, Pick::Ink), vec![0, 0, 1, 1]);
        // 誤差拡散: 平均の濃さが保たれる（0.5 の並びは 0 と 1 が交互）
        assert_eq!(levels(&[0.5; 4], &lay, 2, Pick::Diffuse).iter().sum::<usize>(), 2);
        // 表のディザ: 0 は全部 0・1 に近いと全部 1
        assert_eq!(levels(&[0.0; 4], &lay, 2, Pick::Ordered), vec![0; 4]);
        assert_eq!(levels(&[0.999; 4], &lay, 2, Pick::Ordered), vec![1; 4]);
        // 1 段なら全部 0
        assert_eq!(levels(&v, &lay, 1, Pick::Diffuse), vec![0; 4]);
    }

    #[test]
    fn grain_cols_halves() {
        assert_eq!(grain_cols(96, 8, 0.0), 0);
        assert_eq!(grain_cols(96, 8, 1.0), 96);
        assert_eq!(grain_cols(96, 8, 0.25), 48);
        assert_eq!(grain_cols(96, 8, 1.0 / 16.0), 24);
        assert_eq!(grain_cols(100, 8, 1.0 / 64.0), 12);
        assert_eq!(grain_cols(96, 8, 0.0001), 8);
        assert_eq!(grain_cols(96, 200, 0.5), 96);
    }

    #[test]
    fn hold_keeps_small_changes() {
        let prev = [0u8, 1, 0, 1];
        let mut base = [0.5, 0.5, 0.5, 0.5];
        let v = [0.52, 0.8, 0.5, 0.5];
        let mut new = [1u8, 0, 0, 1];
        // 段 2・h 0.1 → 0.05 まで保つ
        assert_eq!(hold(&mut new, &v, &prev, &mut base, 2, 0.1), 1);
        assert_eq!(new, [0, 0, 0, 1]);
        assert_eq!(base, [0.5, 0.8, 0.5, 0.5]);
        // h = 0 はそのまま入れ替える
        let mut new = [1u8, 0, 0, 1];
        let mut base = [0.5; 4];
        assert_eq!(hold(&mut new, &v, &prev, &mut base, 2, 0.0), 2);
    }
}
