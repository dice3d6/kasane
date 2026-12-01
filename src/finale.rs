//! 部品箱の動画の完成形（写真）に重ねる文字（GDR-ANIM-030）。何段でも重ね、段は順に遅れて出る。
//! 段ごとの大きさ・色・太さ・影・帯・脈打ちは、値をカンマで並べる（足りない段は最後の値・1 つなら全部）。

use crate::opts::{Set, Spec, Ty};

/// 既定の文言（`--parts-finale-cta`）
pub const CTA: [&str; 2] = ["詳細は説明欄に ↓", "チャンネル登録・高評価もよろしくね"];
/// 段の数の上限
pub const MAX_ROWS: usize = 8;

pub const PREFIX: &str = "--parts-finale-text-";
pub const SPECS: &[Spec] = &[
    Spec { name: "pos", ty: Ty::Choice(&["top", "center", "bottom"], "bottom"), help: "塊の場所" },
    Spec { name: "margin", ty: Ty::NumOr(0.0, 600.0, "縦長 320・横長 48"), help: "上・下のとき、画面の端からの距離（画素）" },
    Spec { name: "width", ty: Ty::Num(0.3, 1.0, 0.85), help: "自動の大きさで文字が収まる幅（画面の幅に対する倍率）" },
    Spec { name: "delay", ty: Ty::Num(0.0, 10.0, 0.8), help: "完成形の始まりから 1 段目が出るまで（秒）" },
    Spec { name: "step", ty: Ty::Num(0.0, 10.0, 1.0), help: "段が順に現れる間（秒。0 で全部いっしょに）" },
    Spec { name: "fade", ty: Ty::Num(0.0, 3.0, 0.3), help: "現れる長さ（秒）" },
    Spec { name: "read", ty: Ty::Num(0.0, 10.0, 2.0), help: "最後の段が出きってから見せる長さ（秒。足りなければ完成形を延ばす。0 で延ばさない）" },
    Spec { name: "gap", ty: Ty::Num(0.0, 2.0, 0.35), help: "段の間（文字の大きさに対する倍率）" },
    Spec { name: "pulse-speed", ty: Ty::Num(0.1, 5.0, 1.2), help: "脈打つ速さ（回/秒）" },
    Spec { name: "size", ty: Ty::Nums(0.0, 200.0, "0"), help: "段ごとの文字の大きさ（画素。0 で自動）" },
    Spec { name: "color", ty: Ty::Colors("ffffff"), help: "段ごとの文字の色" },
    Spec { name: "weight", ty: Ty::Words(&["w8", "w6"], "w8,w6"), help: "段ごとの字体（ヒラギノ角ゴの W8・W6）" },
    Spec { name: "shadow", ty: Ty::Nums(0.0, 1.0, "0.5"), help: "段ごとの影の濃さ（0 で影なし）" },
    Spec { name: "band-color", ty: Ty::Colors("e8364a,000000"), help: "段ごとの帯の色" },
    Spec { name: "band", ty: Ty::Nums(0.0, 1.0, "0.92,0.6"), help: "段ごとの帯の濃さ（0 で帯なし）" },
    Spec { name: "pulse", ty: Ty::Nums(0.0, 0.5, "0.08,0"), help: "段ごとの脈打つ大きさ（0 で動かない）" },
];

/// 塊の場所
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pos {
    Top,
    Center,
    Bottom,
}

/// 段 1 つの見た目
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub text: String,
    /// 画素（0 で自動）
    pub size: f64,
    pub color: [f64; 3],
    /// 文字の絵の太さ（700 で W8・500 で W6。Swift の層は 600 以上を W8 で描く）
    pub weight: u32,
    pub shadow: f64,
    pub band_color: [f64; 3],
    pub band: f64,
    pub pulse: f64,
}

/// 完成形の文字の設定
#[derive(Clone, Debug, PartialEq)]
pub struct FinaleText {
    pub rows: Vec<Row>,
    pub pos: Pos,
    /// None なら向きで決める（縦長 320・横長 48）
    pub margin: Option<f64>,
    pub width: f64,
    pub read: f64,
    pub delay: f64,
    pub step: f64,
    pub fade: f64,
    pub gap: f64,
    pub pulse_speed: f64,
}

/// 段ごとの値: カンマで並べた値を段に割り当てる（足りない段は最後の値・余りは使わない。レビュー A-1）
fn per_row<T: Copy>(v: &str, n: usize, parse: impl Fn(&str) -> Result<T, String>) -> Result<Vec<T>, String> {
    let vals: Vec<T> = v.split(',').map(|x| parse(x.trim())).collect::<Result<_, _>>()?;
    let last = vals.len() - 1;
    Ok((0..n).map(|i| vals[i.min(last)]).collect())
}

fn num(x: &str) -> Result<f64, String> {
    x.parse().map_err(|_| format!("値が読めません: {x}"))
}

/// 段ごとの色（表で確かめ済みの並び。空なら誤り）
fn colors(s: &Set, name: &str, n: usize) -> Result<Vec<[f64; 3]>, String> {
    let c = s.colors(name);
    if c.is_empty() {
        return Err(format!("--parts-finale-text-{name} に色がありません"));
    }
    Ok((0..n).map(|i| c[i.min(c.len() - 1)]).collect())
}

impl FinaleText {
    /// 段の文字（`|` で分けた後）と表の値から作る
    pub fn from(texts: &[String], s: &Set) -> Result<FinaleText, String> {
        let rows: Vec<String> = texts.iter().flat_map(|t| t.split('|').map(|x| x.trim().to_string())).collect();
        if rows.iter().any(|r| r.is_empty()) {
            return Err("--parts-finale-text に空の段があります".into());
        }
        if rows.len() > MAX_ROWS {
            return Err(format!("--parts-finale-text の段は {MAX_ROWS} つまでです（今は {}）", rows.len()));
        }
        let n = rows.len().max(1);
        let size = per_row(s.str("size"), n, num)?;
        let color = colors(s, "color", n)?;
        let weight = per_row(s.str("weight"), n, |x| Ok(if x == "w6" { 500u32 } else { 700u32 }))?;
        let shadow = per_row(s.str("shadow"), n, num)?;
        let band_color = colors(s, "band-color", n)?;
        let band = per_row(s.str("band"), n, num)?;
        let pulse = per_row(s.str("pulse"), n, num)?;
        Ok(FinaleText {
            rows: rows.into_iter().enumerate().map(|(i, text)| Row { text, size: size[i], color: color[i], weight: weight[i], shadow: shadow[i], band_color: band_color[i], band: band[i], pulse: pulse[i] }).collect(),
            pos: match s.str("pos") {
                "top" => Pos::Top,
                "center" => Pos::Center,
                _ => Pos::Bottom,
            },
            margin: Some(s.num("margin")).filter(|m| !m.is_nan()),
            width: s.num("width"),
            read: s.num("read"),
            delay: s.num("delay"),
            step: s.num("step"),
            fade: s.num("fade"),
            gap: s.num("gap"),
            pulse_speed: s.num("pulse-speed"),
        })
    }

    /// 段ごとの文字の大きさ（自動なら、画面の幅の 0.9 倍に収まる大きさと、短い辺に対する上限の小さいほう）
    pub fn sizes(&self, sw: usize, sh: usize) -> Vec<f64> {
        let short = sw.min(sh) as f64;
        self.rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                if r.size > 0.0 {
                    return r.size;
                }
                let units: f64 = r.text.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum::<f64>().max(1.0);
                (sw as f64 * self.width / units).min(short * if i == 0 { 0.085 } else { 0.055 })
            })
            .collect()
    }

    /// 段ごとの帯の上の端と高さ（画面の座標）。塊は全部の段で場所を決める
    pub fn layout(&self, sw: usize, sh: usize) -> Vec<(f64, f64)> {
        let fs = self.sizes(sw, sh);
        let hs: Vec<f64> = fs.iter().map(|f| f * 1.8).collect();
        let gaps: Vec<f64> = (1..fs.len()).map(|i| self.gap * fs[i - 1].max(fs[i])).collect();
        let total: f64 = hs.iter().sum::<f64>() + gaps.iter().sum::<f64>();
        let margin = self.margin.unwrap_or(if sh > sw { 320.0 } else { 48.0 });
        let mut y = match self.pos {
            Pos::Top => margin,
            Pos::Center => (sh as f64 - total) / 2.0,
            Pos::Bottom => sh as f64 - margin - total,
        };
        let mut out = Vec::new();
        for (i, h) in hs.iter().enumerate() {
            out.push((y, *h));
            y += h + gaps.get(i).copied().unwrap_or(0.0);
        }
        out
    }

    /// i 段目が現れ始める、完成形の始まりからの秒
    pub fn start(&self, i: usize) -> f64 {
        self.delay + i as f64 * self.step
    }

    /// 完成形の始まりから、最後の段を読み終えるまでの秒（読む時間を含む）
    pub fn need(&self) -> f64 {
        self.start(self.rows.len().saturating_sub(1)) + self.fade + self.read
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(args: &[(&str, &str)]) -> Set {
        let mut s = Set::new(PREFIX, SPECS);
        for (k, v) in args {
            let mut it = std::iter::once(v.to_string());
            assert!(s.take(&format!("{PREFIX}{k}"), &mut it).unwrap());
        }
        s
    }

    #[test]
    fn rows() {
        let t = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // 既定の見た目: 1 段目は赤い帯で脈打つ太字、2 段目以降は暗い帯で動かない（足りない段は最後の値）
        let f = FinaleText::from(&t(&CTA), &set(&[])).unwrap();
        assert_eq!(f.rows.len(), 2);
        assert_eq!((f.rows[0].band_color, f.rows[0].pulse, f.rows[0].weight), ([232.0, 54.0, 74.0], 0.08, 700));
        assert_eq!((f.rows[1].band_color, f.rows[1].pulse, f.rows[1].weight), ([0.0; 3], 0.0, 500));
        // 1 段だけでも既定の 2 つ並びの値が通る（余りは使わない）
        assert!(FinaleText::from(&t(&["a"]), &set(&[])).is_ok());
        let g = FinaleText::from(&t(&["a|b", "c"]), &set(&[])).unwrap();
        assert_eq!(g.rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), vec!["a", "b", "c"]);
        assert_eq!(g.rows[2].band, 0.6);
        // 段ごとの値・1 つなら全部・段より多いと誤り・空の段・9 段は誤り
        let h = FinaleText::from(&t(&["a", "b"]), &set(&[("size", "64,40"), ("color", "ffd84a")])).unwrap();
        assert_eq!((h.rows[0].size, h.rows[1].size, h.rows[1].color), (64.0, 40.0, [255.0, 216.0, 74.0]));
        assert!(FinaleText::from(&t(&["a"]), &set(&[("size", "64,40")])).is_ok());
        assert!(FinaleText::from(&t(&["a||b"]), &set(&[])).is_err());
        assert!(FinaleText::from(&t(&["1|2|3|4|5|6|7|8|9"]), &set(&[])).is_err());

        // 置き方: 下の端から margin（縦長 320・横長 48）・段は上から順に重ならない・塊は全部の段で決まる
        let l = f.layout(720, 1280);
        let last = l.last().unwrap();
        assert!((last.0 + last.1 - (1280.0 - 320.0)).abs() < 1e-9);
        let lw = f.layout(1280, 720);
        assert!((lw.last().unwrap().0 + lw.last().unwrap().1 - (720.0 - 48.0)).abs() < 1e-9);
        assert!(l.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0));
        let top = FinaleText { pos: Pos::Top, margin: Some(120.0), ..f.clone() }.layout(720, 1280);
        assert!((top[0].0 - 120.0).abs() < 1e-9);
        // 自動の大きさ: 1 段目のほうが大きく、画面の幅に収まる
        let fs = f.sizes(720, 1280);
        let units = |t: &str| t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum::<f64>();
        assert!(fs[0] > fs[1] && fs.iter().zip(&f.rows).all(|(s, r)| s * units(&r.text) <= 720.0 * 0.85 + 1e-9));
        assert_eq!((f.start(0), f.start(1)), (0.8, 1.8));
        assert!((f.need() - (1.8 + 0.3 + 2.0)).abs() < 1e-9);
    }
}
