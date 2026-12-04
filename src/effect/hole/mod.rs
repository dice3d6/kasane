//! 崩す族の黒い穴（GDR-ANIM-041）: 一度きり。描いた図形を全部使い、評価の大きさで描く。
//! blackhole-away: 写真 → 描いた絵 → ゆっくり回る黒い穴が開く → 穴に近い図形から渦を巻いて吸い込まれ、縮みながらフェードして消える → 穴が閉じ、キャンバス。
//! blackhole-build はその時間の逆（穴から図形が出てきて絵が組み上がる）。値は表から読む `--effect-hole-*`。

use super::draw;
use super::sweep::{moved, order_w};
use super::{seed_of, Fx, Opts, Rng};
use crate::fit::{Shape, Target};
use crate::movie::Screen;
use crate::opts::{Set, Spec, Ty};
use std::f64::consts::TAU;

/// 写真・移る の区切り（秒。竜巻と共通）
const PHOTO: f64 = 1.0;
const MORPH: f64 = 2.0;

/// 穴が動く形（GDR-ANIM-043）
struct Move {
    /// 組み上げる穴の中心（評価の座標）・前半の長さ（sequential）
    g2: (f64, f64),
    ta: f64,
    /// overlap（GDR-ANIM-044）の S0・E1・遅れ
    overlap: bool,
    s0: f64,
    e1: f64,
    lag: f64,
    /// うねりの幅（画素）
    amp: f64,
}

/// ある時刻の様子: 前半か後半か（後半は 1）・その半分の中の時刻（動く間は None）・穴の中心・回った角度（ラジアン）
struct St {
    /// 動画の時刻
    t: f64,
    half: usize,
    lt: Option<f64>,
    c: (f64, f64),
    rot: f64,
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub struct BlackHole<'a> {
    t: Target,
    shapes: &'a [Shape],
    photo: &'a [f64],
    canvas: Vec<f64>,
    full: Vec<f64>,
    alpha: f64,
    scr: Screen,
    p: Params,
    /// 穴の中心（評価の座標）と開いた時の半径（画素）
    g: (f64, f64),
    r0: f64,
    /// 半分ごと（動く形では前半・後半）の、図形ごとの吸い込まれ始めの時刻と渦の向き
    start: Vec<Vec<f64>>,
    dirs: Vec<f64>,
    mv: Option<Move>,
    spin: Vec<f64>,
    total: f64,
    reverse: bool,
    /// 軌跡の形（目を原点にした単位の座標。外の長方形の横が φ）
    shape: Option<Golden>,
    /// 軌跡の単位 → 画面の倍率と、線が伸び始める弧の長さ（画面の外の部分を飛ばす）
    trail_sc: f64,
    trail_from: f64,
    /// 組み上がる 2 枚目（GDR-ANIM-045）
    b: Option<Second<'a>>,
}

/// 組み上がる 2 枚目の絵（GDR-ANIM-045）
struct Second<'a> {
    shapes: &'a [Shape],
    photo: &'a [f64],
    full: Vec<f64>,
    canvas: Vec<f64>,
    spin: Vec<f64>,
    /// overlap: 戻り終わる時刻 e_j ／ sequential: 2 つ目の場所の away の吸い込まれ始め
    times: Vec<f64>,
}

/// 線分 a–b からの距離
fn seg_dist(px: f64, py: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((px - a.0) * dx + (py - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (px - a.0 - t * dx).hypot(py - a.1 - t * dy)
}

impl<'a> BlackHole<'a> {
    /// t0 は評価の大きさの描く道具・g は穴の中心（評価の座標）
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new(name: &str, t0: &Target, shapes: &'a [Shape], photo: &'a [f64], base: [f64; 3], scr: Screen, g: (f64, f64), o: &Opts, p: Params) -> BlackHole<'a> {
        Self::with_move(name, t0, shapes, photo, base, scr, g, None, o, p)
    }

    /// g2 は blackhole-move の組み上げる穴の中心（評価の座標）
    pub fn with_move(name: &str, t0: &Target, shapes: &'a [Shape], photo: &'a [f64], base: [f64; 3], scr: Screen, g: (f64, f64), g2: Option<(f64, f64)>, o: &Opts, p: Params) -> BlackHole<'a> {
        let canvas: Vec<f64> = (0..t0.w * t0.h * 3).map(|i| base[i % 3]).collect();
        // 吸い込まれる図形は範囲・透明な所で切り抜かない
        let t = Target { w: t0.w, h: t0.h, px: Vec::new(), mask: vec![true; t0.w * t0.h], params: t0.params, palette: Vec::new(), digit: t0.digit.clone() };
        let mut full = canvas.clone();
        for s in shapes {
            t.apply_alpha(&mut full, s, t.params.alpha);
        }
        let total = o.frames().1;
        let n = shapes.len();
        let order = |g: (f64, f64)| -> Vec<f64> {
            match p.order.as_str() {
            "far" => order_w(shapes, g, p.order_size).iter().map(|q| 1.0 - q).collect(),
            "random" => {
                let mut idx: Vec<(f64, usize)> = (0..n).map(|i| (Rng(o.seed, i as u64, 173).f(), i)).collect();
                idx.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut q = vec![0.0; n];
                for (r, &(_, i)) in idx.iter().enumerate() {
                    q[i] = r as f64 / (n.max(2) - 1) as f64;
                }
                q
            }
            _ => order_w(shapes, g, p.order_size),
            }
        };
        let s0 = MORPH + p.open;
        let mv = (name == "blackhole-move").then(|| {
            let (s0, e1, lag) = p.overlap_times(total);
            let amp = if p.snake { p.snake_amp * t0.w.min(t0.h) as f64 } else { 0.0 };
            Move { g2: g2.unwrap_or((t0.w as f64 - g.0, g.1)), ta: p.move_half(total).0, overlap: p.overlap, s0, e1, lag, amp }
        });
        let span = match &mv {
            Some(m) if m.overlap => m.e1 - m.lag - m.s0,
            Some(_) => p.move_half(total).1,
            None => p.span(total),
        }
        .max(0.0);
        // 始めは少なく後で多く（accel > 1 で後に詰まる）。動く形の後半は 2 つ目の場所で計算し直す
        let sched = |q: Vec<f64>| -> Vec<f64> { q.iter().map(|q| s0 + span * q.powf(1.0 / p.accel)).collect() };
        // 渦の向き（画面の角度の増える向き。y が下向きなので、正の spin = 反時計回り = 角度が減る）
        let d0 = if p.spin < 0.0 { 1.0 } else { -1.0 };
        let (start, dirs) = match &mv {
            None => (vec![sched(order(g))], vec![d0]),
            // 後半: reverse は時間の逆でそのまま逆に回って見える。same は spin を負にした away の逆（渦も穴の向きに）
            // overlap: 吸い込みの時刻の列は 1 つ（戻り終わるのは lag 秒後）。渦は吸い込む向き・出てくる向き
            Some(m) if m.overlap => (vec![sched(order(g))], vec![d0, if p.mv_reverse { d0 } else { -d0 }]),
            Some(m) => (vec![sched(order(g)), sched(order(m.g2))], vec![d0, if p.mv_reverse { d0 } else { -d0 }]),
        };
        let spin = (0..n).map(|i| Rng(o.seed, i as u64, 137).r(-2.0, 2.0)).collect();
        let r0 = p.radius * t0.w.min(t0.h) as f64;
        // 既定は穴の回る向きと逆に巻く（spin ≥ 0 の反時計回りなら、外から内へ時計回り = 返さない）
        let (shape, trail_sc, trail_from) = if p.trail.kind == "none" {
            (None, 0.0, 0.0)
        } else {
            let mirror = (p.spin < 0.0) != p.trail.flip;
            // 穴の中心から画面のいちばん遠い角まで
            // 2 つの場所があれば大きい方
            let far_of = |g: (f64, f64)| {
                let (cx, cy) = (g.0 + scr.ox as f64, g.1 + scr.oy as f64);
                [(0.0, 0.0), (scr.fw as f64, 0.0), (0.0, scr.fh as f64), (scr.fw as f64, scr.fh as f64)].iter().map(|&(x, y)| (x - cx).hypot(y - cy)).fold(0.0, f64::max)
            };
            let far = far_of(g).max(mv.as_ref().map_or(0.0, |m| far_of(m.g2)));
            let (sc, n) = if p.trail.size.is_nan() {
                // 画面全体: 目から外の長方形の辺までのいちばん近い距離が、いちばん遠い角に届く（どう回っても覆う）
                let one = Golden::new(1, mirror);
                let m = one.grid[..4].iter().map(|&(a, b)| seg_dist(0.0, 0.0, a, b)).fold(f64::MAX, f64::min);
                let sc = 1.02 * far / m;
                // k 枚目の正方形の辺は φ^−k（単位）。穴の半径の半分まで届く数
                let need = ((sc / (0.5 * r0)).ln() / PHI.ln()).ceil() as usize + 1;
                (sc, (p.trail.squares as usize).max(need).min(40))
            } else {
                (r0 * p.trail.size / PHI, p.trail.squares as usize)
            };
            let gd = Golden::new(n, mirror);
            // 画面に届かない外の部分は、伸びる時間に数えない
            let i0 = gd.spiral.iter().position(|q| q.0.hypot(q.1) * sc <= far).unwrap_or(0);
            let from = gd.len[i0.saturating_sub(1)];
            (Some(gd), sc, from)
        };
        BlackHole { alpha: t.params.alpha, t, shapes, photo, canvas, full, scr, p, g, r0, start, spin, total, reverse: name == "blackhole-build", shape, trail_sc, trail_from, dirs, mv, b: None }
    }

    /// 組み上がる絵を 2 枚目にする（blackhole-move のとき。GDR-ANIM-045）。2 枚目の順は 2 つ目の場所の away の時刻で、
    /// overlap はその時間の逆 e_j = T − s'_j（S0 + lag〜E1）に戻り終わる
    pub fn with_second(mut self, shapes: &'a [Shape], photo: &'a [f64], base: [f64; 3], seed: u64) -> BlackHole<'a> {
        let Some(m) = &self.mv else { return self };
        let p = &self.p;
        let canvas: Vec<f64> = (0..self.t.w * self.t.h * 3).map(|i| base[i % 3]).collect();
        let mut full = canvas.clone();
        for s in shapes {
            self.t.apply_alpha(&mut full, s, self.alpha);
        }
        let n = shapes.len();
        let q: Vec<f64> = match p.order.as_str() {
            "far" => order_w(shapes, m.g2, p.order_size).iter().map(|q| 1.0 - q).collect(),
            "random" => {
                let mut idx: Vec<(f64, usize)> = (0..n).map(|i| (Rng(seed, i as u64, 179).f(), i)).collect();
                idx.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut q = vec![0.0; n];
                for (r, &(_, i)) in idx.iter().enumerate() {
                    q[i] = r as f64 / (n.max(2) - 1) as f64;
                }
                q
            }
            _ => order_w(shapes, m.g2, p.order_size),
        };
        let s0 = MORPH + p.open;
        let span = if m.overlap { m.e1 - m.lag - m.s0 } else { p.move_half(self.total).1 }.max(0.0);
        let away: Vec<f64> = q.iter().map(|q| s0 + span * q.powf(1.0 / p.accel)).collect();
        let times = if m.overlap { away.iter().map(|s| self.total - s).collect() } else { away };
        let spin = (0..n).map(|i| Rng(seed, i as u64, 139).r(-2.0, 2.0)).collect();
        // 1 枚目の吸い込まれ始めの窓を suck の割合に縮める（GDR-ANIM-046）
        let k = p.suck_of();
        for st in self.start[0].iter_mut() {
            *st = s0 + (*st - s0) * k;
        }
        self.b = Some(Second { shapes, photo, full, canvas, spin, times });
        self
    }

    /// 地（2 枚目があれば、1 枚目の地から 2 枚目の地へなめらかに移る）
    fn canvas_at(&self, t: f64) -> Vec<f64> {
        let (Some(b), Some(m)) = (&self.b, &self.mv) else { return self.canvas.clone() };
        let w = if m.overlap { smooth((t - m.s0) / (m.e1 - m.s0)) } else { smooth((t - m.ta) / self.p.mv) };
        if w <= 0.0 {
            return self.canvas.clone();
        }
        if w >= 1.0 {
            return b.canvas.clone();
        }
        self.canvas.iter().zip(&b.canvas).map(|(a, c)| a + (c - a) * w).collect()
    }

    /// 動画の時刻 t の様子
    fn state(&self, t: f64) -> St {
        let s = self.p.spin * TAU;
        let Some(m) = &self.mv else {
            let tt = if self.reverse { self.total - t } else { t };
            return St { t, half: 0, lt: Some(tt), c: self.g, rot: s * tt };
        };
        if m.overlap {
            // overlap: S0〜E1 にずっと動き、回る速さは spin × cos(π u)（reverse）
            let l = m.e1 - m.s0;
            let u = ((t - m.s0) / l).clamp(0.0, 1.0);
            let pi = std::f64::consts::PI;
            let rot = if !self.p.mv_reverse || t < m.s0 {
                s * t
            } else if t < m.e1 {
                s * (m.s0 + l * (pi * u).sin() / pi)
            } else {
                s * (m.s0 - (t - m.e1))
            };
            return St { t, half: 2, lt: Some(t), c: self.path(smooth(u)), rot };
        }
        if t < m.ta {
            return St { t, half: 0, lt: Some(t), c: self.g, rot: s * t };
        }
        if t < m.ta + self.p.mv {
            let u = (t - m.ta) / self.p.mv;
            let c = self.path(smooth(u));
            // reverse: 回る速さを spin × cos(π u) にし、動く間の回転の合計を 0 に（後半が 2 つ目の away の時間の逆とそろう）
            let rot = if self.p.mv_reverse { s * (m.ta + self.p.mv * (std::f64::consts::PI * u).sin() / std::f64::consts::PI) } else { s * t };
            return St { t, half: 0, lt: None, c, rot };
        }
        let lt = self.total - t;
        St { t, half: 1, lt: Some(lt), c: m.g2, rot: if self.p.mv_reverse { s * lt } else { s * t } }
    }

    /// 穴の道筋（進み e は 0〜1）。うねりは 2 点を結ぶ線に直角な向きの波で、両端で 0（GDR-ANIM-044）
    fn path(&self, e: f64) -> (f64, f64) {
        let Some(m) = &self.mv else { return self.g };
        let (dx, dy) = (m.g2.0 - self.g.0, m.g2.1 - self.g.1);
        let l = dx.hypot(dy);
        let (nx, ny) = if l > 1e-9 { (-dy / l, dx / l) } else { (0.0, 1.0) };
        let w = m.amp * (TAU * self.p.snake_waves * e).sin() * (std::f64::consts::PI * e).sin();
        (self.g.0 + dx * e + nx * w, self.g.1 + dy * e + ny * w)
    }

    /// 道筋を動く時間（動画の時刻）と、時刻 τ の穴の中心
    fn path_span(&self) -> Option<(f64, f64)> {
        let m = self.mv.as_ref()?;
        Some(if m.overlap { (m.s0, m.e1) } else { (m.ta, m.ta + self.p.mv) })
    }

    /// 様子の穴の半径（動く形は途中で閉じない）
    fn radius_at(&self, st: &St) -> f64 {
        if st.half == 2 {
            // overlap: 頭の 2 + open 秒で開き、終わりの 2 + open 秒で閉じる（対称）
            let t = st.lt.unwrap_or(0.0);
            return self.r0 * smooth((t - MORPH) / self.p.open).min(smooth((self.total - t - MORPH) / self.p.open));
        }
        match (st.lt, &self.mv) {
            (None, _) => self.r0,
            (Some(lt), Some(_)) => self.r0 * smooth((lt - MORPH) / self.p.open),
            (Some(lt), None) => self.radius(lt),
        }
    }

    /// 流れの時刻 tt の穴の半径
    fn radius(&self, tt: f64) -> f64 {
        let opened = smooth((tt - MORPH) / self.p.open);
        let closing = smooth((self.total - self.p.hold - tt) / self.p.close);
        self.r0 * opened.min(closing)
    }

    /// 吸い込まれ始めてから a 秒の図形 i（評価の座標）と不透明さ。消えていれば None。g は穴の中心・dir は渦の向き
    fn flying(&self, i: usize, a: f64, g: (f64, f64), dir: f64) -> Option<(Shape, f64)> {
        self.fly(&self.shapes[i], self.spin[i], a, g, dir)
    }

    /// 図形 s（回る速さ sp）が吸い込まれ始めてから a 秒の形と不透明さ
    fn fly(&self, s: &Shape, sp: f64, a: f64, g: (f64, f64), dir: f64) -> Option<(Shape, f64)> {
        let p = &self.p;
        if !(0.0..p.fade).contains(&a) {
            return None;
        }
        let c = seed_of(s);
        let u = a / p.fade;
        let (dx0, dy0) = (c.x - g.0, c.y - g.1);
        let d0 = dx0.hypot(dy0);
        let th0 = dy0.atan2(dx0);
        // 近づき方: rim_at で縁に着き（だんだん速く）、残りで中心へ
        let rim = (self.r0 * 0.95).min(d0);
        let d = if u < p.rim_at {
            let v = u / p.rim_at;
            rim + (d0 - rim) * (1.0 - v * v)
        } else {
            rim * (1.0 - (u - p.rim_at) / (1.0 - p.rim_at))
        };
        // 渦: 中へ行くほど速く回る
        let th = th0 + dir * p.swirl * TAU * u.powf(1.5);
        let (x, y) = (g.0 + d * th.cos(), g.1 + d * th.sin());
        // 縮み: shrink_time で穴の半径 × shrink_fit まで（1 まで）、中心に着くまでにさらに 0.2 倍へ
        let fit = (p.shrink_fit * self.r0 / c.size.max(1e-6)).min(1.0);
        let k = (1.0 + (fit - 1.0) * smooth(a / p.shrink_time)) * (1.0 - 0.8 * u);
        // 不透明さ: 縁までは keep までゆっくり、縁を越えて 0 へ
        let al = if u < p.rim_at { 1.0 - (1.0 - p.keep) * u / p.rim_at } else { p.keep * (1.0 - (u - p.rim_at) / (1.0 - p.rim_at)) };
        Some((moved(s, x - c.x, y - c.y, k, th - th0 + sp * a), self.alpha * al))
    }

    /// 様子の絵（評価の大きさ）。動く間はキャンバスだけ
    fn picture_at(&self, st: &St) -> Vec<f64> {
        if st.half == 2 {
            return self.picture_overlap(st.lt.unwrap_or(0.0), st.c);
        }
        match st.lt {
            None => self.canvas_at(st.t),
            Some(lt) => self.picture(lt, st.half),
        }
    }

    /// overlap の時刻 t の絵（GDR-ANIM-044）: 図形は s_i で吸い込まれ始め、e_i = s_i + lag に元の場所へ戻り終わる。
    /// 飛ぶ先・出てくる元はその時の穴の中心 c
    fn picture_overlap(&self, t: f64, c: (f64, f64)) -> Vec<f64> {
        let Some(m) = &self.mv else { return self.canvas.clone() };
        let mix = |photo: &[f64], full: &[f64], k: f64| photo.iter().zip(full).map(|(p, f)| p + (f - p) * k).collect::<Vec<f64>>();
        // 終わりは 2 枚目があればその絵と写真
        let (ephoto, efull): (&[f64], &[f64]) = match &self.b {
            Some(b) => (b.photo, &b.full),
            None => (self.photo, &self.full),
        };
        if t < PHOTO {
            return self.photo.to_vec();
        }
        if t >= self.total - PHOTO {
            return ephoto.to_vec();
        }
        if t < MORPH {
            return mix(self.photo, &self.full, smooth(t - PHOTO));
        }
        if t >= self.total - MORPH {
            return mix(ephoto, efull, smooth(self.total - PHOTO - t));
        }
        let fade = self.p.fade;
        if let Some(b) = &self.b {
            // 2 枚: 地 → 1 枚目の全部（置いた順）→ 2 枚目の全部（置いた順）。1 枚目は戻らない
            let mut cur = self.canvas_at(t);
            for (i, s) in self.shapes.iter().enumerate() {
                let si = self.start[0][i];
                if t < si {
                    self.t.apply_alpha(&mut cur, s, self.alpha);
                } else if let Some((sh, al)) = self.fly(s, self.spin[i], t - si, c, self.dirs[0]) {
                    self.t.apply_alpha(&mut cur, &sh, al);
                }
            }
            for (j, s) in b.shapes.iter().enumerate() {
                let ej = b.times[j];
                if t >= ej {
                    self.t.apply_alpha(&mut cur, s, self.alpha);
                } else if let Some((sh, al)) = self.fly(s, b.spin[j], ej - t, c, self.dirs[1]) {
                    self.t.apply_alpha(&mut cur, &sh, al);
                }
            }
            return cur;
        }
        let mut cur = self.canvas.clone();
        for (i, s) in self.shapes.iter().enumerate() {
            let (si, ei) = (self.start[0][i], self.start[0][i] + m.lag);
            if t < si || t >= ei {
                self.t.apply_alpha(&mut cur, s, self.alpha);
            } else if t < si + fade {
                if let Some((sh, al)) = self.flying(i, t - si, c, self.dirs[0]) {
                    self.t.apply_alpha(&mut cur, &sh, al);
                }
            } else if t > ei - fade
                && let Some((sh, al)) = self.flying(i, ei - t, c, self.dirs[1])
            {
                self.t.apply_alpha(&mut cur, &sh, al);
            }
        }
        cur
    }

    /// 穴が通った道の黒い筋（GDR-ANIM-044）。古い所ほど細く薄く、穴の開き具合を掛ける
    fn streak(&self, buf: &mut [u8], st: &St, t: f64) {
        let p = &self.p;
        let Some((a, b)) = self.path_span() else { return };
        if p.streak <= 0.0 || t <= a {
            return;
        }
        let k = self.radius_at(st) / self.r0;
        if k <= 0.0 {
            return;
        }
        let from = if p.streak_life > 0.0 { a.max(t - p.streak_life) } else { a };
        let to = t.min(b);
        if to <= from {
            return;
        }
        let at = |tau: f64| {
            let e = smooth((tau - a) / (b - a));
            let c = self.path(e);
            (c.0 + self.scr.ox as f64, c.1 + self.scr.oy as f64)
        };
        let n = (((to - from) * 30.0).ceil() as usize).max(1);
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let mut cov = vec![0.0f32; fw * fh];
        let (mut bx0, mut by0, mut bx1, mut by1) = (fw, fh, 0usize, 0usize);
        for j in 0..n {
            let (t0, t1) = (from + (to - from) * j as f64 / n as f64, from + (to - from) * (j + 1) as f64 / n as f64);
            let age = t - t1;
            let f = if p.streak_life > 0.0 { (1.0 - age / p.streak_life).clamp(0.0, 1.0) } else { 1.0 };
            if f <= 0.0 {
                continue;
            }
            let hw = p.streak_width * self.r0 / 2.0 * (0.4 + 0.6 * f);
            let al = p.streak * f * k;
            let (pa, pb) = (at(t0), at(t1));
            let pad = hw + 2.0;
            let x0 = (pa.0.min(pb.0) - pad).floor().max(0.0) as usize;
            let y0 = (pa.1.min(pb.1) - pad).floor().max(0.0) as usize;
            let x1 = ((pa.0.max(pb.0) + pad).ceil().max(0.0) as usize).min(fw.saturating_sub(1));
            let y1 = ((pa.1.max(pb.1) + pad).ceil().max(0.0) as usize).min(fh.saturating_sub(1));
            if x0 > x1 || y0 > y1 {
                continue;
            }
            (bx0, by0, bx1, by1) = (bx0.min(x0), by0.min(y0), bx1.max(x1), by1.max(y1));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let d = seg_dist(x as f64 + 0.5, y as f64 + 0.5, pa, pb);
                    // 縁は太さの半分でぼかす
                    let c = (((hw - d) / (0.5 * hw) + 0.5).clamp(0.0, 1.0) * al) as f32;
                    let v = &mut cov[y * fw + x];
                    if c > *v {
                        *v = c;
                    }
                }
            }
        }
        if bx0 > bx1 {
            return;
        }
        for y in by0..=by1 {
            for x in bx0..=bx1 {
                let c = cov[y * fw + x] as f64;
                if c > 0.0 {
                    draw::blend(buf, (y * fw + x) * 3, p.streak_color, c);
                }
            }
        }
    }

    /// 半分 h の流れの時刻 tt の絵（評価の大きさ）
    fn picture(&self, tt: f64, h: usize) -> Vec<f64> {
        // 後半（h = 1）は 2 枚目があればその図形・写真・地（GDR-ANIM-045）
        let (shapes, photo, full, canvas, spin, start): (&[Shape], &[f64], &[f64], &[f64], &[f64], &[f64]) = match (&self.b, h) {
            (Some(b), 1) => (b.shapes, b.photo, &b.full, &b.canvas, &b.spin, &b.times),
            _ => (self.shapes, self.photo, &self.full, &self.canvas, &self.spin, &self.start[h]),
        };
        if tt < PHOTO {
            return photo.to_vec();
        }
        if tt < MORPH {
            let k = smooth(tt - PHOTO);
            return photo.iter().zip(full).map(|(p, f)| p + (f - p) * k).collect();
        }
        let mut cur = canvas.to_vec();
        let g = if h == 0 { self.g } else { self.mv.as_ref().map_or(self.g, |m| m.g2) };
        for (i, s) in shapes.iter().enumerate() {
            if tt < start[i] {
                self.t.apply_alpha(&mut cur, s, self.alpha);
            } else if let Some((m, al)) = self.fly(s, spin[i], tt - start[i], g, self.dirs[h]) {
                self.t.apply_alpha(&mut cur, &m, al);
            }
        }
        cur
    }

    /// 軌跡を画面に描く（GDR-ANIM-042）。線は画素ごとに覆いの最大をとって 1 回で混ぜ、影は右下に 1 画素
    fn trail(&self, buf: &mut [u8], st: &St) {
        let Some(gd) = &self.shape else { return };
        let tr = &self.p.trail;
        let k = self.radius_at(st) / self.r0;
        if k <= 0.0 {
            return;
        }
        let frac = match st.lt {
            None => 1.0,
            Some(_) if tr.t_in <= 0.0 => 1.0,
            // overlap: 頭で描かれ、終わりで逆に消える（対称）
            Some(lt) if st.half == 2 => ((lt - MORPH) / tr.t_in).min((self.total - lt - MORPH) / tr.t_in).clamp(0.0, 1.0),
            Some(lt) => ((lt - MORPH) / tr.t_in).clamp(0.0, 1.0),
        };
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let (cx, cy) = (st.c.0 + self.scr.ox as f64, st.c.1 + self.scr.oy as f64);
        // 単位の座標 → 画面: φ を r0 × size に。角度は反時計回りが正（画面は y が下向きなので符号を返す）
        let sc = self.trail_sc;
        let th = -(tr.angle.to_radians() + if tr.rotate { st.rot } else { 0.0 });
        let (si, co) = th.sin_cos();
        let to = |p: (f64, f64)| (cx + sc * (p.0 * co - p.1 * si), cy + sc * (p.0 * si + p.1 * co));
        // 描く線分（線分と不透明さ）
        let mut segs: Vec<((f64, f64), (f64, f64), f64)> = Vec::new();
        let total = gd.len.last().copied().unwrap_or(0.0);
        let upto = self.trail_from + (total - self.trail_from) * frac;
        let a_sp = tr.alpha * k;
        for i in 1..gd.spiral.len() {
            if gd.len[i - 1] >= upto {
                break;
            }
            let (a, mut b) = (gd.spiral[i - 1], gd.spiral[i]);
            if gd.len[i] > upto {
                let f = (upto - gd.len[i - 1]) / (gd.len[i] - gd.len[i - 1]);
                b = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
            }
            segs.push((to(a), to(b), a_sp));
        }
        if tr.kind == "golden" {
            let a_gr = tr.alpha * tr.grid * k * frac;
            for &(a, b) in &gd.grid {
                segs.push((to(a), to(b), a_gr));
            }
        }
        if segs.is_empty() {
            return;
        }
        let hw = (tr.width * self.r0).max(1.0) / 2.0;
        // 覆い（不透明さ込み）の最大
        let mut cov = vec![0.0f32; fw * fh];
        let (mut bx0, mut by0, mut bx1, mut by1) = (fw, fh, 0usize, 0usize);
        for &(a, b, al) in &segs {
            let pad = hw + 2.0;
            let x0 = (a.0.min(b.0) - pad).floor().max(0.0) as usize;
            let y0 = (a.1.min(b.1) - pad).floor().max(0.0) as usize;
            let x1 = ((a.0.max(b.0) + pad).ceil().max(0.0) as usize).min(fw.saturating_sub(1));
            let y1 = ((a.1.max(b.1) + pad).ceil().max(0.0) as usize).min(fh.saturating_sub(1));
            if x0 > x1 || y0 > y1 {
                continue;
            }
            (bx0, by0, bx1, by1) = (bx0.min(x0), by0.min(y0), bx1.max(x1), by1.max(y1));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let d = seg_dist(x as f64 + 0.5, y as f64 + 0.5, a, b);
                    let c = ((hw + 0.5 - d).clamp(0.0, 1.0) * al) as f32;
                    let v = &mut cov[y * fw + x];
                    if c > *v {
                        *v = c;
                    }
                }
            }
        }
        if bx0 > bx1 {
            return;
        }
        // 影（右下に 1 画素）→ 線
        if tr.shadow > 0.0 {
            for y in (by0 + 1)..=(by1 + 1).min(fh - 1) {
                for x in (bx0 + 1)..=(bx1 + 1).min(fw - 1) {
                    let c = cov[(y - 1) * fw + x - 1] as f64 * tr.shadow;
                    if c > 0.0 {
                        draw::blend(buf, (y * fw + x) * 3, [0.0; 3], c);
                    }
                }
            }
        }
        for y in by0..=by1 {
            for x in bx0..=bx1 {
                let c = cov[y * fw + x] as f64;
                if c > 0.0 {
                    draw::blend(buf, (y * fw + x) * 3, tr.color, c);
                }
            }
        }
    }

    /// 穴を画面に描く（回る腕・縁の光の輪・にじみ）
    fn hole(&self, buf: &mut [u8], st: &St) {
        let r = self.radius_at(st);
        if r < 0.5 {
            return;
        }
        let p = &self.p;
        let (fw, fh) = (self.scr.fw, self.scr.fh);
        let (cx, cy) = (st.c.0 + self.scr.ox as f64, st.c.1 + self.scr.oy as f64);
        let k = r / self.r0;
        let rot = st.rot;
        let rw = (p.ring_width * r).max(0.8);
        let reach = r + (3.0 * rw).max(p.glow * r * 3.0);
        let (x0, x1) = (((cx - reach).floor().max(0.0)) as usize, ((cx + reach).ceil().min(fw as f64 - 1.0)).max(0.0) as usize);
        let (y0, y1) = (((cy - reach).floor().max(0.0)) as usize, ((cy + reach).ceil().min(fh as f64 - 1.0)).max(0.0) as usize);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                let d = dx.hypot(dy);
                if d > reach {
                    continue;
                }
                let o = (y * fw + x) * 3;
                let phi = dy.atan2(dx) + rot;
                // 穴の中（縁は 1 画素でなめらかに）
                let cover = (r - d + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let mut col = p.color;
                    if p.arms > 0.0 && p.arm_light > 0.0 {
                        let f = d / r;
                        let w = 0.5 + 0.5 * (p.arms * phi + 5.0 * f).cos();
                        let b = p.arm_light * w.powi(3) * f * (1.0 - f).max(0.0).sqrt() * 2.0;
                        for c in 0..3 {
                            col[c] += (p.ring_color[c] - col[c]) * b.min(1.0);
                        }
                    }
                    draw::blend(buf, o, col, cover);
                }
                // 縁の光の輪（明るさのむらが回る）とにじみ
                if p.ring > 0.0 {
                    let mot = 0.6 + 0.25 * (2.0 * phi + 0.7).cos() + 0.15 * (5.0 * phi + 2.1).cos();
                    let ring = (-((d - r) / rw).powi(2)).exp();
                    // にじみは縁の 1 画素でなめらかに入れる（縁を横切るコマで画素が跳ねない）
                    let glow = if p.glow > 0.0 { 0.35 * (-(d - r).max(0.0) / (p.glow * r)).exp() * (d - r + 0.5).clamp(0.0, 1.0) } else { 0.0 };
                    let a = p.ring * k * mot * (ring + glow);
                    if a > 0.002 {
                        draw::add(buf, o, p.ring_color, a.min(2.0));
                    }
                }
            }
        }
    }
}

impl Fx for BlackHole<'_> {
    fn draw(&self, buf: &mut [u8], t: f64) {
        let st = self.state(t);
        let img = self.scr.render(&self.picture_at(&st));
        buf.copy_from_slice(&img);
        self.streak(buf, &st, t);
        self.trail(buf, &st);
        self.hole(buf, &st);
    }
    fn note(&self) -> String {
        format!(
            "{}・図形 {}・穴の半径 {:.0} 画素・{:.2} 回転毎秒・消えるまで {:.1} 秒",
            if self.mv.is_some() { "黒い穴が動いて組み上げ直す" } else if self.reverse { "黒い穴から組み上がる" } else { "黒い穴に吸い込まれる" },
            self.shapes.len(),
            self.r0,
            self.p.spin,
            self.p.fade
        )
    }
}

mod params;
mod spiral;
pub use params::*;
pub use spiral::*;

#[cfg(test)]
mod tests;
