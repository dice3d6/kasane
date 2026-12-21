//! 彫刻の部品の形（`--orbit-piece`。GDR-ANIM-055）: 横を向く間だけ、図形を別の形（破片・針・ひし形）へ変えた多角形を作る。純粋な関数。
//! 形は「長い向き d・その向きの長さ a・直角の向きの長さ b」で割った枠で考える。枠の中では、中心から角度 t の縁どうしを組にして直線でつなぐ。

use crate::geom::{Geom, centroid};
use crate::opts::Set;
use crate::rng;
use std::f64::consts::PI;

/// 変わり始める角度と、破片の角を引く乱数の鍵
const KEY_START: u64 = 0x6f72_6269_7403;
const KEY_ROUGH: u64 = 0x6f72_6269_7404;

/// 楕円を多角形にするときに許す欠け（画素）と、点の数の下限・上限
const LOSS: f64 = 0.1;
const ROUND: (f64, f64) = (12.0, 128.0);

/// 辺（x0, y0, x1, y1）
pub type Edge = (f64, f64, f64, f64);

/// 変わった後の形
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Shard,
    Needle,
    Diamond,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cfg {
    pub form: Form,
    pub sharp: f64,
    pub size: f64,
    pub max: f64,
    pub rough: f64,
    /// 変わり始める角度の幅（2 つ）と、かける角度（度）
    pub change: [f64; 3],
}

impl Cfg {
    /// 表の値を読む。`keep`（形を変えない）なら None
    pub fn from(s: &Set) -> Result<Option<Cfg>, String> {
        let (form, sharp) = match s.str("piece") {
            "shard" => (Form::Shard, 2.6),
            "needle" => (Form::Needle, 11.0),
            "diamond" => (Form::Diamond, 1.6),
            _ => {
                return match ["sharp", "size", "max", "rough", "change"].iter().find(|k| s.is_given(&format!("piece-{k}"))) {
                    Some(k) => Err(format!("--orbit-piece-{k} は --orbit-piece shard・needle・diamond と一緒に使います")),
                    None => Ok(None),
                };
            }
        };
        if form != Form::Shard && s.is_given("piece-rough") {
            return Err("--orbit-piece-rough は --orbit-piece shard と一緒に使います".into());
        }
        let Ok(change) = <[f64; 3]>::try_from(s.nums("piece-change")) else {
            return Err(format!("--orbit-piece-change は 3 つの角度をカンマで並べます（変わり始める角度の幅 2 つ・かける角度。例 3,20,28）: {}", s.str("piece-change")));
        };
        if change[0] > change[1] {
            return Err(format!("--orbit-piece-change の 1 つ目は 2 つ目以下にします: {}", s.str("piece-change")));
        }
        if change[1] + change[2] > 90.0 {
            return Err(format!("--orbit-piece-change の 2 つ目と 3 つ目の和は 90 以下にします（真横までに変わり終わるように）: {}", s.str("piece-change")));
        }
        let v = s.num("piece-sharp");
        Ok(Some(Cfg { form, sharp: if v.is_nan() { sharp } else { v }, size: s.num("piece-size"), max: s.num("piece-max"), rough: s.num("piece-rough"), change }))
    }
}

/// 図形ごとの、形の変わり方（どれも元の絵の画素）
pub struct Morph {
    /// 長い向き・その向きの長さ・直角の向きの長さ
    d: f64,
    a: f64,
    b: f64,
    /// 元の形の頂点（枠の中。空なら楕円）
    from: Vec<(f64, f64)>,
    /// 変わった後の形の頂点（枠の中）と、2 つの向きの長さ
    to: Vec<(f64, f64)>,
    la: f64,
    lb: f64,
    /// 変わり始める角度（度）・裏返すときに回す角度
    start: f64,
    spin: f64,
    /// 元の形の向き（2 枚目は、正面の側で左右を裏返してある）
    front: bool,
}

fn at(t: f64) -> (f64, f64) {
    (t.cos(), t.sin())
}

fn area(v: &[(f64, f64)]) -> f64 {
    (0..v.len()).map(|i| (v[i], v[(i + 1) % v.len()])).map(|(p, q)| (p.0 * q.1 - p.1 * q.0) / 2.0).sum::<f64>().abs()
}

/// 原点を囲む出っ張りだけの多角形の、角度 t の向きの縁までの長さ
fn ray(v: &[(f64, f64)], t: f64) -> f64 {
    let (c, s) = at(t);
    let mut far = f64::INFINITY;
    for i in 0..v.len() {
        let (p, q) = (v[i], v[(i + 1) % v.len()]);
        let (ex, ey) = (q.0 - p.0, q.1 - p.1);
        // 縁の外向きの向き（回る向きによらず、原点から遠ざかるほう）
        let (nx, ny) = (ey, -ex);
        let h = nx * p.0 + ny * p.1;
        let (nx, ny, h) = if h < 0.0 { (-nx, -ny, -h) } else { (nx, ny, h) };
        let k = nx * c + ny * s;
        if k > 1e-12 {
            far = far.min(h / k);
        }
    }
    far
}

impl Morph {
    /// i は置いた順・front は 1 枚目か・half は楕円と長方形を裏返すときに半周足すか
    pub fn new(g: &Geom, i: usize, front: bool, half: bool, seed: u64, c: &Cfg) -> Morph {
        let r = |key: u64, k: u64| rng::hash01(seed ^ key, i as u64, k * 2 + !front as u64);
        let (d, a, b, from, size) = match g {
            Geom::Tri(p) => {
                let m = centroid(p);
                let v = p.map(|q| (q.0 - m.0, q.1 - m.1));
                let far = v.iter().copied().fold((0.0, 0.0), |x: (f64, f64), y| if y.0.hypot(y.1) > x.0.hypot(x.1) { y } else { x });
                let d = far.1.atan2(far.0);
                let (co, si) = at(d);
                let l = v.map(|q| (q.0 * co + q.1 * si, q.1 * co - q.0 * si));
                let a = far.0.hypot(far.1).max(1e-9);
                let b = l.iter().map(|q| q.1.abs()).fold(1e-9, f64::max);
                (d, a, b, l.map(|q| (q.0 / a, q.1 / b)).to_vec(), area(&v))
            }
            Geom::Ellipse(e) | Geom::Rect(e) | Geom::Glyph { e, .. } => {
                let (a, b, d) = if e.rx >= e.ry { (e.rx, e.ry, e.a) } else { (e.ry, e.rx, e.a + PI / 2.0) };
                let round = matches!(g, Geom::Ellipse(_));
                (d, a, b, if round { Vec::new() } else { vec![(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] }, a * b * if round { PI } else { 4.0 })
            }
        };
        let to: Vec<(f64, f64)> = match c.form {
            Form::Shard => {
                let j = |k: u64| (45.0 + 80.0 * c.rough * (r(KEY_ROUGH, k) - 0.5)).to_radians();
                vec![at(0.0), at(PI - j(0)), at(PI + j(1))]
            }
            _ => vec![(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)],
        };
        let lb = (size * c.size * c.size / area(&to) / c.sharp).sqrt();
        // 正面の側での向き。真裏の側では左右が裏返った向きになるように回す
        let d = if front { d } else { PI - d };
        let spin = match g {
            // 三角形は近いほうへ回す
            Geom::Tri(_) => {
                let near = (PI - 2.0 * d).rem_euclid(2.0 * PI);
                if near > PI { near - 2.0 * PI } else { near }
            }
            // 楕円と長方形は、形を変えないときと同じ回し方（まだ変わっていない間は `place` で描くので、合わせておく）
            Geom::Ellipse(e) | Geom::Rect(e) | Geom::Glyph { e, .. } => {
                let turn = if front { -2.0 * e.a } else { 2.0 * e.a };
                turn + if half { PI } else { 0.0 }
            }
        };
        Morph { d, a, b, from, to, la: lb * c.sharp, lb, start: c.change[0] + (c.change[1] - c.change[0]) * r(KEY_START, 0), spin, front }
    }

    /// 形の変わった割合（th は正面から数えた角度。0〜180 度）
    pub fn progress(&self, th: f64, c: &Cfg) -> f64 {
        super::smooth((th.min(180.0 - th) - self.start) / c.change[2].max(1e-9))
    }

    /// 中心 at・元の大きさの k 倍で置いた形の辺。m は変わった割合・u は裏返しの進み・cap は la の上限（元の絵の画素）
    pub fn edges(&self, center: (f64, f64), k: f64, th: f64, m: f64, u: f64, cap: f64) -> Vec<Edge> {
        // 元の形は、真裏の側では裏返した形。90 度では変わり終わっているので、替わり目は見えない
        let flip = if self.front == (th < 90.0) { 1.0 } else { -1.0 };
        let from: Vec<(f64, f64)> = if m < 1.0 { self.from.iter().map(|p| (p.0, p.1 * flip)).collect() } else { Vec::new() };
        let s = (cap / self.la).min(1.0);
        let (la, lb) = (self.la * s, self.lb * s);
        let dir = |v: &[(f64, f64)]| v.iter().map(|p| p.1.atan2(p.0).rem_euclid(2.0 * PI)).collect::<Vec<f64>>();
        let mut t = if m > 0.0 { dir(&self.to) } else { Vec::new() };
        let mut round = 1.0;
        if m < 1.0 {
            if from.is_empty() {
                let n = (PI / (1.0 - (LOSS / (self.a * k)).min(1.0)).acos()).ceil().clamp(ROUND.0, ROUND.1) as usize;
                t.extend((0..n).map(|i| i as f64 / n as f64 * 2.0 * PI));
                // 多角形は円の内側に欠けるので、面積が合うように点を少し外へ出す
                let w = 2.0 * PI / n as f64;
                round = (w / w.sin()).sqrt();
            } else {
                t.extend(dir(&from));
            }
            t.sort_by(f64::total_cmp);
            t.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        }
        let (co, si) = at(self.d + self.spin * u);
        let p: Vec<(f64, f64)> = t
            .iter()
            .map(|&t| {
                let f = if m >= 1.0 || from.is_empty() { round } else { ray(&from, t) } * (1.0 - m);
                let g = if m > 0.0 { ray(&self.to, t) * m } else { 0.0 };
                let (x, y) = (t.cos() * (self.a * f + la * g) * k, t.sin() * (self.b * f + lb * g) * k);
                (center.0 + x * co - y * si, center.1 + x * si + y * co)
            })
            .collect();
        (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(p, q)| (p.0, p.1, q.0, q.1)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Ellipse;

    fn cfg(form: Form, sharp: f64) -> Cfg {
        Cfg { form, sharp, size: 1.0, max: 1.0, rough: 0.75, change: [0.0, 20.0, 30.0] }
    }

    fn shapes() -> [Geom; 4] {
        let e = Ellipse { x: 0.0, y: 0.0, rx: 4.0, ry: 9.0, a: 0.7 };
        [Geom::Ellipse(e), Geom::Rect(e), Geom::Tri([(0.0, -9.0), (7.0, 5.0), (-7.0, 4.0)]), Geom::Tri([(0.0, 0.0), (30.0, 1.0), (31.0, 0.0)])]
    }

    fn points(e: &[Edge]) -> Vec<(f64, f64)> {
        e.iter().map(|q| (q.0, q.1)).collect()
    }

    fn size_of(g: &Geom) -> f64 {
        match g {
            Geom::Tri(p) => area(p),
            Geom::Ellipse(e) => PI * e.rx * e.ry,
            Geom::Rect(e) | Geom::Glyph { e, .. } => 4.0 * e.rx * e.ry,
        }
    }

    /// 変わり終わった形は、元と同じ面積・決めた長さの比。上限を超えたら形を保って縮む
    #[test]
    fn keeps_area_and_ratio() {
        for g in shapes() {
            for form in [Form::Shard, Form::Needle, Form::Diamond] {
                for i in 0..20 {
                    let c = cfg(form, 7.0);
                    let p = Morph::new(&g, i, true, false, 5, &c);
                    let e = points(&p.edges((0.0, 0.0), 2.0, 90.0, 1.0, 0.0, 1e9));
                    assert_eq!(e.len(), if form == Form::Shard { 3 } else { 4 });
                    assert!((area(&e) / (size_of(&g) * 4.0) - 1.0).abs() < 1e-9);
                    assert!((p.la / p.lb - 7.0).abs() < 1e-9);
                    let s = points(&p.edges((0.0, 0.0), 1.0, 90.0, 1.0, 0.0, p.la / 2.0));
                    assert!((area(&s) / size_of(&g) - 0.25).abs() < 1e-9);
                }
            }
        }
    }

    /// 変わる前の形は元の形（楕円は点が足りない分だけ小さい）で、真裏の側では左右の裏返し。途中もつぶれない
    #[test]
    fn starts_from_the_shape() {
        for g in shapes() {
            let m = match &g {
                Geom::Tri(p) => centroid(p),
                _ => (0.0, 0.0),
            };
            let want: Vec<(f64, f64)> = match &g {
                Geom::Tri(p) => p.to_vec(),
                Geom::Rect(e) => vec![(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().map(|(x, y)| (x * e.rx * e.a.cos() - y * e.ry * e.a.sin(), x * e.rx * e.a.sin() + y * e.ry * e.a.cos())).collect(),
                _ => Vec::new(),
            };
            for (front, half) in [(true, false), (true, true), (false, false), (false, true)] {
                let c = cfg(Form::Shard, 3.0);
                let p = Morph::new(&g, 3, front, half, 5, &c);
                for (th, u) in [(0.0, 0.0), (180.0, 1.0)] {
                    let e = points(&p.edges((0.0, 0.0), 1.0, th, 0.0, u, 1e9));
                    let r = area(&e) / size_of(&g);
                    assert!((r - 1.0).abs() < if want.is_empty() { 0.02 } else { 1e-9 }, "{r}");
                    // 1 枚目の真裏と、2 枚目の正面は裏返し
                    let sx = if front == (th < 90.0) { 1.0 } else { -1.0 };
                    for q in &want {
                        let (x, y) = ((q.0 - m.0) * sx, q.1 - m.1);
                        assert!(e.iter().any(|v| (v.0 - x).hypot(v.1 - y) < 1e-6), "{g:?} {front} {half} {th} {e:?}");
                    }
                }
                for k in 1..10 {
                    let e = points(&p.edges((0.0, 0.0), 1.0, 30.0, k as f64 / 10.0, 0.0, 1e9));
                    assert!(area(&e) > size_of(&g) * 0.5, "{g:?} {k}");
                }
                // 90 度の両側で同じ形
                let (x, y) = (p.edges((0.0, 0.0), 1.0, 90.0 - 1e-9, 1.0, 0.4, 1e9), p.edges((0.0, 0.0), 1.0, 90.0, 1.0, 0.4, 1e9));
                assert_eq!(x, y);
            }
        }
    }

    /// どの進みでも、点は有限で中心のまわりを 1 回だけまわる（丸い形・細い形・端の値でも）
    #[test]
    fn never_breaks() {
        let e = |rx: f64, ry: f64| Ellipse { x: 0.0, y: 0.0, rx, ry, a: 1.1 };
        let s3 = 3f64.sqrt();
        let mut v = shapes().to_vec();
        v.extend([Geom::Ellipse(e(5.0, 5.0)), Geom::Ellipse(e(400.0, 0.6)), Geom::Rect(e(5.0, 5.0)), Geom::Rect(e(0.6, 300.0)), Geom::Tri([(0.0, -2.0), (s3, 1.0), (-s3, 1.0)])]);
        for g in v {
            for (form, sharp, rough) in [(Form::Shard, 1.0, 0.0), (Form::Shard, 60.0, 1.0), (Form::Shard, 2.6, 1.0), (Form::Needle, 60.0, 0.0), (Form::Diamond, 1.0, 0.0)] {
                for i in 0..12 {
                    let p = Morph::new(&g, i, i % 2 == 0, false, 9, &Cfg { rough, ..cfg(form, sharp) });
                    for th in [10.0, 170.0] {
                        for m in [0.0, 1e-9, 0.3, 0.5, 0.9, 1.0] {
                            let q = points(&p.edges((0.0, 0.0), 1.0, th, m, 0.0, 1e9));
                            // 枠の向きに戻して、角度の増え方を見る
                            let mut turn = 0.0;
                            for k in 0..q.len() {
                                let (a, b) = (q[k], q[(k + 1) % q.len()]);
                                assert!(a.0.is_finite() && a.1.is_finite());
                                let d = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1);
                                turn += d;
                            }
                            assert!((turn - 2.0 * PI).abs() < 1e-6, "{g:?} {form:?} {sharp} {m} {turn}");
                        }
                    }
                }
            }
        }
    }
}
