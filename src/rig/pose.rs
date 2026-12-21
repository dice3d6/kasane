//! 時刻の値（`key`・`wave`）と、親子の変形の計算（GDR-ANIM-049）

use super::file::{Bone, Ch, Ease, Key, Motion, Rig, Wave};

/// 平面の変形: x' = a x + b y + e、y' = c x + d y + f
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Mat {
    pub const ID: Mat = Mat { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.b * y + self.e, self.c * x + self.d * y + self.f)
    }

    /// o の後に self を掛けた変形
    pub fn after(&self, o: &Mat) -> Mat {
        let (e, f) = self.apply(o.e, o.f);
        Mat { a: self.a * o.a + self.b * o.c, b: self.a * o.b + self.b * o.d, c: self.c * o.a + self.d * o.c, d: self.c * o.b + self.d * o.d, e, f }
    }

    /// 逆の変形（倍率はどれも 0 より大きいので、必ずある）
    pub fn inverse(&self) -> Mat {
        let det = self.a * self.d - self.b * self.c;
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Mat { a, b, c, d, e: -(a * self.e + b * self.f), f: -(c * self.e + d * self.f) }
    }

    /// 点 (px, py) を軸に 倍率 → 回す（度。時計回りが正）→ ずらす
    pub fn about((px, py): (f64, f64), deg: f64, (tx, ty): (f64, f64), (sx, sy): (f64, f64)) -> Mat {
        let (s, c) = deg.to_radians().sin_cos();
        let (a, b, cc, d) = (c * sx, -s * sy, s * sx, c * sy);
        Mat { a, b, c: cc, d, e: px - (a * px + b * py) + tx, f: py - (cc * px + d * py) + ty }
    }
}

impl Key {
    /// 時刻 t の値。最初の点より前と最後の点より後は、その点の値を保つ
    pub fn at(&self, t: f64) -> f64 {
        let i = self.pts.partition_point(|p| p.0 <= t);
        if i == 0 {
            return self.pts[0].1;
        }
        let Some(&(t1, v1)) = self.pts.get(i) else { return self.pts[i - 1].1 };
        let (t0, v0) = self.pts[i - 1];
        let u = (t - t0) / (t1 - t0);
        let u = match self.ease {
            Ease::Smooth => u * u * (3.0 - 2.0 * u),
            Ease::Linear => u,
            Ease::Hold => 0.0,
        };
        v0 + (v1 - v0) * u
    }
}

impl Wave {
    /// 時刻 t の値。along は根元からの道のりの割合（0〜1。点の骨は 0）で、`lag` をその割合で配る
    pub fn at(&self, t: f64, along: f64) -> f64 {
        self.amp * (2.0 * std::f64::consts::PI * ((t - self.lag * along) / self.sec + self.phase)).sin()
    }
}

impl Motion {
    /// 骨 bone の値 ch の、時刻 t の値。角度・x・y は key（無ければ 0）に wave を足し、倍率は key（無ければ 1）に 1 + wave を掛ける
    pub fn value(&self, bone: usize, ch: Ch, t: f64, along: f64) -> f64 {
        let key = self.keys.iter().find(|k| k.bone == bone && k.ch == ch).map(|k| k.at(t));
        let wave: f64 = self.waves.iter().filter(|w| w.bone == bone && w.ch == ch).map(|w| w.at(t, along)).sum();
        if ch.is_scale() { key.unwrap_or(1.0) * (1.0 + wave) } else { key.unwrap_or(0.0) + wave }
    }

    /// コマの数（`len × fps`。`len` ちょうどのコマは作らない）
    pub fn frames(&self, fps: f64) -> usize {
        ((self.len * fps).round() as usize).max(1)
    }
}

impl Rig {
    /// 時刻 t の、骨ごとの関節の角度（度。点の骨は空）。番号なしの角度と、関節だけの角度を足す（GDR-ANIM-050）
    pub fn joints(&self, m: &Motion, t: f64) -> Vec<Vec<f64>> {
        let one = |(i, b): (usize, &Bone)| (0..b.joints()).map(|j| m.value(i, Ch::Angle, t, b.along(j)) + m.value(i, Ch::Joint(j), t, b.along(j))).collect();
        self.bones.iter().enumerate().map(one).collect()
    }

    /// 時刻 t の、骨ごとの変形（親の変形を掛けた後）。k は元の絵の画素から評価の画素への倍率。
    /// 線の骨は、根元に付いて親と一緒に動く分だけ（曲げは `bend`）
    pub fn world(&self, m: &Motion, t: f64, k: f64) -> Vec<Mat> {
        let mut out: Vec<Mat> = Vec::with_capacity(self.bones.len());
        for (i, b) in self.bones.iter().enumerate() {
            let own = if b.is_line() {
                Mat::ID
            } else {
                let v = |ch| m.value(i, ch, t, 0.0);
                let (px, py) = b.pts[0];
                Mat::about((px * k, py * k), v(Ch::Angle), (v(Ch::X) * k, v(Ch::Y) * k), (v(Ch::Sx), v(Ch::Sy)))
            };
            // 親は先の行にある（読むときに確かめている）
            out.push(b.parent.map_or(own, |p| out[p].after(&own)));
        }
        out
    }
}
