//! 図形の種類と形（GDR-FIT-006）。楕円・三角形（3 つの頂点）・長方形（楕円と同じ 5 つの数）。
//! 覆われた割合は fit/cover.rs（GDR-FIT-005）。

/// 楕円（長方形も同じ数で持つ。rx・ry は半分の幅と高さ）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse {
    pub x: f64,
    pub y: f64,
    pub rx: f64,
    pub ry: f64,
    /// 向き（ラジアン）
    pub a: f64,
}

impl Ellipse {
    /// 長方形として見たときの 4 つの角
    pub fn corners(&self) -> [(f64, f64); 4] {
        let (si, co) = self.a.sin_cos();
        [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(u, v)| {
            let (dx, dy) = (u * self.rx, v * self.ry);
            (self.x + dx * co - dy * si, self.y + dx * si + dy * co)
        })
    }
}

/// 図形の形
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Geom {
    Ellipse(Ellipse),
    Rect(Ellipse),
    Tri([(f64, f64); 3]),
    /// 字の図形（GDR-FIT-016。数字・任意の字・顔文字・塊・画像の部品。GDR-DEV-008 で Digit から名前を変えた）。e は中心・ry = 大きさ s（字の高さの半分）・
    /// rx = s × 字の箱の半分の幅・向き。d は字形の表の番号（0〜254）。
    /// 外接の箱・角・動かす・縮めるは長方形と同じ式（字を含む）。字の形は字形の表（glyph.rs）から引く
    Glyph { e: Ellipse, d: u8 },
}

/// 図形の種類
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Ellipse,
    Triangle,
    Rect,
    /// 字の図形（利用者の語は digit）
    Glyph,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Ellipse => "ellipse",
            Kind::Triangle => "triangle",
            Kind::Rect => "rect",
            Kind::Glyph => "digit",
        }
    }
}

impl Geom {
    pub fn kind(&self) -> Kind {
        match self {
            Geom::Ellipse(_) => Kind::Ellipse,
            Geom::Rect(_) => Kind::Rect,
            Geom::Tri(_) => Kind::Triangle,
            Geom::Glyph { .. } => Kind::Glyph,
        }
    }

    /// 図形の中心（楕円・長方形は中心、三角形は重心）
    pub fn center(&self) -> (f64, f64) {
        match self {
            Geom::Ellipse(e) | Geom::Rect(e) | Geom::Glyph { e, .. } => (e.x, e.y),
            Geom::Tri(p) => centroid(p),
        }
    }

    /// 平行移動し、中心のまわりに回した形（クイズの動き。GDR-IO-005）
    pub fn moved(&self, dx: f64, dy: f64, rot: f64) -> Geom {
        match *self {
            Geom::Ellipse(e) => Geom::Ellipse(Ellipse { x: e.x + dx, y: e.y + dy, a: e.a + rot, ..e }),
            Geom::Rect(e) => Geom::Rect(Ellipse { x: e.x + dx, y: e.y + dy, a: e.a + rot, ..e }),
            Geom::Glyph { e, d } => Geom::Glyph { e: Ellipse { x: e.x + dx, y: e.y + dy, a: e.a + rot, ..e }, d },
            Geom::Tri(p) => {
                let (cx, cy) = centroid(&p);
                let (si, co) = rot.sin_cos();
                Geom::Tri(p.map(|(x, y)| {
                    let (u, v) = (x - cx, y - cy);
                    (cx + u * co - v * si + dx, cy + u * si + v * co + dy)
                }))
            }
        }
    }

    /// 外接の箱 [x0, y0, x1, y1]
    pub fn bbox(&self) -> [f64; 4] {
        match self {
            Geom::Ellipse(e) => {
                let (si, co) = e.a.sin_cos();
                let hx = (e.rx * e.rx * co * co + e.ry * e.ry * si * si).sqrt();
                let hy = (e.rx * e.rx * si * si + e.ry * e.ry * co * co).sqrt();
                [e.x - hx, e.y - hy, e.x + hx, e.y + hy]
            }
            Geom::Rect(e) | Geom::Glyph { e, .. } => poly_box(&e.corners()),
            Geom::Tri(p) => poly_box(p),
        }
    }
}

fn poly_box(p: &[(f64, f64)]) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for &(x, y) in p {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    b
}

/// 三角形の最小の高さ（2 × 面積 ÷ いちばん長い辺）
pub fn min_height(p: &[(f64, f64); 3]) -> f64 {
    let cross = ((p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0)).abs();
    let len = |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let longest = len(p[0], p[1]).max(len(p[1], p[2])).max(len(p[2], p[0]));
    if longest > 0.0 { cross / longest } else { 0.0 }
}

/// 三角形の重心
pub fn centroid(p: &[(f64, f64); 3]) -> (f64, f64) {
    ((p[0].0 + p[1].0 + p[2].0) / 3.0, (p[0].1 + p[1].1 + p[2].1) / 3.0)
}

/// 選んだ種類の並び（最大 3 つ。重なりなし）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kinds {
    list: [Kind; 3],
    n: usize,
}

impl Default for Kinds {
    fn default() -> Self {
        Kinds { list: [Kind::Ellipse; 3], n: 1 }
    }
}

impl Kinds {
    pub fn as_slice(&self) -> &[Kind] {
        &self.list[..self.n]
    }

    /// 楕円だけか（種類を選ぶ乱数を引かない）
    pub fn only(&self) -> Option<Kind> {
        (self.n == 1).then_some(self.list[0])
    }

    /// `ellipse,triangle` のようなカンマ区切りを読む。`mix` は 3 種の別名
    pub fn parse(s: &str) -> Result<Kinds, String> {
        let mut k = Kinds { list: [Kind::Ellipse; 3], n: 0 };
        for w in s.split(',') {
            let add: &[Kind] = match w.trim() {
                "ellipse" => &[Kind::Ellipse],
                "triangle" => &[Kind::Triangle],
                "rect" => &[Kind::Rect],
                "mix" => &[Kind::Ellipse, Kind::Triangle, Kind::Rect],
                "digit" => &[Kind::Glyph],
                other => return Err(format!("図形の種類は ellipse・triangle・rect・mix（カンマで並べられる）・digit です: {other}")),
            };
            for &a in add {
                if !k.as_slice().contains(&a) {
                    k.list[k.n] = a;
                    k.n += 1;
                }
            }
        }
        // 数字はほかの種類と並べない（GDR-FIT-016）
        if k.n > 1 && k.as_slice().contains(&Kind::Glyph) {
            return Err("数字の図形（digit）は、ほかの種類と並べられません".into());
        }
        Ok(k)
    }

    /// `<metadata>` に書く形
    pub fn label(&self) -> String {
        self.as_slice().iter().map(|k| k.name()).collect::<Vec<_>>().join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kinds() {
        assert_eq!(Kinds::parse("ellipse").unwrap(), Kinds::default());
        assert_eq!(Kinds::parse("triangle,ellipse,triangle").unwrap().as_slice(), &[Kind::Triangle, Kind::Ellipse]);
        assert_eq!(Kinds::parse("mix").unwrap().label(), "ellipse,triangle,rect");
        // 出力の語は名前が変わっても digit のまま（metadata の shape=・--shape。GDR-DEV-008）
        assert_eq!(Kinds::parse("digit").unwrap().label(), "digit");
        assert!(Kinds::parse("circle").is_err());
        assert!(Kinds::parse("").is_err());
        assert_eq!(Kinds::parse("digit").unwrap().only(), Some(Kind::Glyph));
        assert!(Kinds::parse("digit,ellipse").is_err());
    }

    #[test]
    fn heights_and_boxes() {
        let t = [(0.0, 0.0), (4.0, 0.0), (0.0, 3.0)];
        assert!((min_height(&t) - 12.0 / 5.0).abs() < 1e-12);
        assert_eq!(Geom::Tri(t).bbox(), [0.0, 0.0, 4.0, 3.0]);
        let r = Ellipse { x: 5.0, y: 5.0, rx: 2.0, ry: 1.0, a: 0.0 };
        assert_eq!(Geom::Rect(r).bbox(), [3.0, 4.0, 7.0, 6.0]);
    }
}
