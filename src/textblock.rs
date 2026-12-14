//! 文のブロック（GDR-FIT-027）: 文の字を、枠の中に読む順（行は上から、行の中は左から）に並べる。純粋な関数。
//! 字の幅は字形の箱の半分の幅 hw（字の高さを 2 としたとき）、大きさ s は字の高さの半分（評価の画素）。
//! 字形も絵も知らない（並べる位置と大きさだけを返す）

/// 並べる 1 つ: 字（箱の半分の幅）・空白（空ける半分の幅）・改行（数）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item {
    Glyph(f64),
    Space(f64),
    Break(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VAlign {
    Top,
    Middle,
    Bottom,
}

/// 並べ方の設定。枠は評価の画素の [左, 上, 右, 下]。gap・leading は字の高さ（2s）に対する割合。
/// size があればその大きさ、なければ min〜max の中で全部が入るいちばん大きい大きさ（0.1 単位）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cfg {
    pub frame: [f64; 4],
    pub gap: f64,
    pub leading: f64,
    pub align: Align,
    pub valign: VAlign,
    pub size: Option<f64>,
    pub min: f64,
    pub max: f64,
}

/// 並べた結果: 大きさ・置く字の位置（字の順。頭から何字か）・置かない字の数
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    pub s: f64,
    pub place: Vec<(f64, f64)>,
    pub dropped: usize,
}

fn r1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// 1 行: 置く字の行の中の真ん中の位置と、行の幅（終わりの空白を除く）
struct Line {
    xs: Vec<f64>,
    width: f64,
}

/// 大きさ s で行に分ける。枠の幅に入らない字（行の頭でも入らない）があれば、その字の手前で止める（後は置かない）
fn lines(items: &[Item], s: f64, cfg: &Cfg) -> Vec<Line> {
    let bw = cfg.frame[2] - cfg.frame[0];
    let gap = cfg.gap * 2.0 * s;
    let mut out = vec![Line { xs: Vec::new(), width: 0.0 }];
    // 行の中の今の右の端（置いた字・空白の後ろ）と、まだ置いていない空白の幅
    let (mut x, mut pend, mut any) = (0.0f64, 0.0f64, false);
    for it in items {
        match *it {
            Item::Break(n) => {
                for _ in 0..n.max(1) {
                    out.push(Line { xs: Vec::new(), width: 0.0 });
                }
                (x, pend, any) = (0.0, 0.0, false);
            }
            // 行の頭の空白は置かない
            Item::Space(hw) => {
                if any {
                    pend += 2.0 * s * hw + gap;
                }
            }
            Item::Glyph(hw) => {
                let adv = 2.0 * s * hw;
                let start = if any { x + gap + pend } else { 0.0 };
                if any && start + adv > bw + 1e-9 {
                    out.push(Line { xs: Vec::new(), width: 0.0 });
                    (x, pend, any) = (0.0, 0.0, false);
                }
                let start = if any { x + gap + pend } else { 0.0 };
                if start + adv > bw + 1e-9 {
                    // 行の頭でも入らない
                    break;
                }
                let l = out.last_mut().unwrap();
                l.xs.push(start + adv / 2.0);
                x = start + adv;
                l.width = x;
                (pend, any) = (0.0, true);
            }
        }
    }
    // 終わりの空の行（改行だけの続き）は数えない
    while out.len() > 1 && out.last().is_some_and(|l| l.xs.is_empty()) {
        out.pop();
    }
    out
}

/// 大きさ s で置ける字の数と、行の数（枠の高さに入る行まで）
fn fit(items: &[Item], s: f64, cfg: &Cfg) -> (usize, Vec<Line>) {
    let bh = cfg.frame[3] - cfg.frame[1];
    let step = 2.0 * s * (1.0 + cfg.leading);
    let mut ls = lines(items, s, cfg);
    let rows = if 2.0 * s > bh + 1e-9 { 0 } else { (((bh - 2.0 * s) / step + 1e-9).floor() as usize) + 1 };
    ls.truncate(rows);
    while ls.last().is_some_and(|l| l.xs.is_empty()) {
        ls.pop();
    }
    (ls.iter().map(|l| l.xs.len()).sum(), ls)
}

/// 並べる（GDR-FIT-027）
pub fn layout(items: &[Item], cfg: &Cfg) -> Laid {
    let total = items.iter().filter(|i| matches!(i, Item::Glyph(_))).count();
    let s = match cfg.size {
        Some(s) => s,
        None => {
            // 0.1 単位で、全部が入るいちばん大きい大きさ（入らなければ下限）
            let lo = (cfg.min * 10.0).ceil() as i64;
            let hi_s = cfg.max.min((cfg.frame[3] - cfg.frame[1]) / 2.0);
            let hi = (hi_s * 10.0).floor() as i64;
            let ok = |t: i64| fit(items, t as f64 / 10.0, cfg).0 == total;
            if hi < lo || !ok(lo) {
                lo as f64 / 10.0
            } else {
                // ok(lo) は真。真の範囲の上の端を探す（大きくなるほど入りにくい）
                let (mut a, mut b) = (lo, hi + 1);
                while b - a > 1 {
                    let m = (a + b) / 2;
                    if ok(m) { a = m } else { b = m }
                }
                a as f64 / 10.0
            }
        }
    };
    let s = r1(s);
    let (n, ls) = fit(items, s, cfg);
    let step = 2.0 * s * (1.0 + cfg.leading);
    let h = if ls.is_empty() { 0.0 } else { 2.0 * s + (ls.len() - 1) as f64 * step };
    let [x0, y0, x1, y1] = cfg.frame;
    let top = match cfg.valign {
        VAlign::Top => y0,
        VAlign::Middle => y0 + (y1 - y0 - h) / 2.0,
        VAlign::Bottom => y1 - h,
    };
    let mut place = Vec::with_capacity(n);
    for (i, l) in ls.iter().enumerate() {
        let left = match cfg.align {
            Align::Left => x0,
            Align::Center => x0 + (x1 - x0 - l.width) / 2.0,
            Align::Right => x1 - l.width,
        };
        let y = top + s + i as f64 * step;
        for &cx in &l.xs {
            place.push((r1(left + cx), r1(y)));
        }
    }
    Laid { s, place, dropped: total - n }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(w: f64, h: f64) -> Cfg {
        Cfg { frame: [0.0, 0.0, w, h], gap: 0.0, leading: 0.0, align: Align::Left, valign: VAlign::Top, size: Some(5.0), min: 1.0, max: f64::INFINITY }
    }

    /// 字の幅 10（hw 1・s 5）の字を、幅 30 の枠に: 3 字で折り返す・改行で行を改める・空の行・行の頭の空白は置かない
    #[test]
    fn wraps_breaks_and_spaces() {
        let g = Item::Glyph(1.0);
        let c = cfg(30.0, 100.0);
        let l = layout(&[g, g, g, g, Item::Break(2), Item::Space(0.5), g], &c);
        assert_eq!(l.place, vec![(5.0, 5.0), (15.0, 5.0), (25.0, 5.0), (5.0, 15.0), (5.0, 35.0)]);
        assert_eq!(l.dropped, 0);
        // 空白は幅 5 を空ける。入らなければ空白ごと次の行へ
        let l = layout(&[g, Item::Space(0.5), g, g], &c);
        assert_eq!(l.place, vec![(5.0, 5.0), (20.0, 5.0), (5.0, 15.0)]);
    }

    /// 揃え（中央・右・下・真ん中）と字の間・行の間
    #[test]
    fn aligns() {
        let g = Item::Glyph(1.0);
        let mut c = cfg(40.0, 40.0);
        c.align = Align::Center;
        c.valign = VAlign::Middle;
        c.gap = 0.1; // 字の高さ 10 の 0.1 = 1
        let l = layout(&[g, g], &c);
        // 行の幅 21・左 9.5・高さ 10 の行が真ん中
        assert_eq!(l.place, vec![(14.5, 20.0), (25.5, 20.0)]);
        c.align = Align::Right;
        c.valign = VAlign::Bottom;
        c.leading = 0.5;
        let l = layout(&[g, Item::Break(1), g], &c);
        assert_eq!(l.place, vec![(35.0, 20.0), (35.0, 35.0)]);
    }

    /// 自動の大きさ: 全部が入るいちばん大きい大きさ（0.1 単位）・上限・入らなければ下限で並べて落とす・枠より広い字から後は置かない
    #[test]
    fn auto_size_and_drop() {
        let g = Item::Glyph(1.0);
        let mut c = cfg(30.0, 10.0);
        c.size = None;
        // 3 字を幅 30・高さ 10 に: 1 行なら s 5
        assert_eq!(layout(&[g, g, g], &c).s, 5.0);
        // 6 字: 1 行に入る s は 2.5（2 行は高さが足りない）
        assert_eq!(layout(&[g; 6], &c).s, 2.5);
        c.max = 3.0;
        assert_eq!(layout(&[g, g, g], &c).s, 3.0);
        // 下限 4 で入らない → 4 で並べ、入らない字を落とす
        c.max = f64::INFINITY;
        c.min = 4.0;
        let l = layout(&[g; 6], &c);
        assert_eq!((l.s, l.place.len(), l.dropped), (4.0, 3, 3));
        // 枠より広い字（hw 4 → 幅 40）から後は置かない
        let l = layout(&[g, Item::Glyph(4.0), g], &cfg(30.0, 100.0));
        assert_eq!((l.place.len(), l.dropped), (1, 2));
    }
}
