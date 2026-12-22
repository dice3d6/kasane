//! 1 組の破片で何枚もの絵を描く計算（GDR-FIT-029）。破片の数・大きさ・種類・重ねる順は全部の絵で同じで、位置と向きは絵ごとに違う。
//! 絵ごとに並べ、隣り合う 2 枚の破片を組にし、重なりの重みから色を最小二乗で決める。探索（`Target::run`）は使わない。

use crate::fit::{Shape, Target};
use crate::geom::{Ellipse, Geom};
use crate::raster;
use crate::rng::{Rng, hash01, seed_for};
use std::f64::consts::PI;
use std::sync::Arc;

/// 大きさの段（大・中・小。この順に重ねる）: 数の割合・面積の和（いちばん広い絵の倍数）・長さ ÷ 幅
const CLASSES: [(usize, f64, f64); 3] = [(1000, 2.9, 1.65), (3400, 1.75, 2.3), (8000, 1.2, 2.7)];
const TOTAL: usize = 12400;

/// 決まった長さの物差し。試作で値を決めたときの絵の長い辺（画素）。長さの値はこれに対する割合で使う
const RULE: f64 = 840.0;

/// 段ごとの、色を拾うぼかしの半径（物差しの画素）
const BLUR: [f64; 3] = [7.0, 3.0, 1.0];

/// 色を決めるくり返しの数と、並べたときの色へ引き戻す強さ（物差しの画素の面積）
const ROUNDS: usize = 25;
const PULL: f64 = 25.0;

/// 組にするときの、行き先のずれの重み（色の差の二乗に対する、物差しの画素の二乗）
const FAR: f64 = 0.012;

/// 乱数の鍵（並べる・組にする・重ねる順）
const KEY_LAY: u64 = 0x7368_6172_0001;
const KEY_PAIR: u64 = 0x7368_6172_0002;
const KEY_ORDER: u64 = 0x7368_6172_0003;
const KEY_MIX: u64 = 0x7368_6172_0004;

/// 色の持ち方
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// 絵ごとに色を持つ
    Each,
    /// 表と裏の 2 色（奇数枚目の絵が表・偶数枚目が裏）
    Two,
    /// 1 色だけ
    One,
}

impl Side {
    /// 絵 k（0 から）で見える色の番号
    pub fn face(self, k: usize) -> usize {
        match self {
            Side::Each => k,
            Side::Two => k % 2,
            Side::One => 0,
        }
    }
}

/// 絵 1 枚（評価の画素の RGB）
pub struct Pic {
    pub w: usize,
    pub h: usize,
    pub px: Vec<f64>,
    /// 動画のときの、細かさと筆目を見るコマ（空なら px で見る。GDR-ANIM-060）
    pub looks: Vec<Arc<Vec<u8>>>,
}

/// 破片の置き場所（絵の左上から）と向き
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub a: f64,
}

/// 破片 1 つ
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// 半分の長さと幅
    pub rx: f64,
    pub ry: f64,
    /// 絵ごとの置き場所
    pub spots: Vec<Spot>,
    /// 色（番号は `Side::face`）
    pub colors: Vec<[f64; 3]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Cfg {
    pub n: usize,
    /// 破片の大きさの倍率
    pub size: f64,
    pub alpha: f64,
    /// 長方形（false は楕円）
    pub rect: bool,
    pub side: Side,
    /// 行き先の入り混じり（絵の長い辺の倍数）
    pub mix: f64,
    pub back: [f64; 3],
    pub seed: u64,
    pub threads: usize,
}

/// 破片の図形
pub fn geom(rect: bool, e: Ellipse) -> Geom {
    if rect { Geom::Rect(e) } else { Geom::Ellipse(e) }
}

impl Piece {
    /// 絵 k での図形
    pub fn shape(&self, k: usize, c: &Cfg) -> Shape {
        let s = self.spots[k];
        Shape { e: geom(c.rect, Ellipse { x: s.x, y: s.y, rx: self.rx, ry: self.ry, a: s.a }), color: self.colors[c.side.face(k)], delta: 0.0 }
    }
}

/// 絵 k を破片で描く
pub fn paint(v: &[Piece], k: usize, w: usize, h: usize, c: &Cfg) -> Vec<f64> {
    let t = Target::canvas(w, h, c.alpha);
    let mut cur: Vec<f64> = (0..w * h * 3).map(|i| c.back[i % 3]).collect();
    v.iter().for_each(|p| t.apply(&mut cur, &p.shape(k, c)));
    cur
}

fn luma(c: &[f64]) -> f64 {
    0.35 * c[0] + 0.5 * c[1] + 0.15 * c[2]
}

/// 段ごとの数（余りは大きい段へ。1 枚なら大きい段だけ）
fn split(n: usize) -> [usize; 3] {
    let (b, c) = (n * CLASSES[1].0 / TOTAL, n * CLASSES[2].0 / TOTAL);
    [n - b - c, b, c]
}

/// 並べた破片 1 つ（置き場所と、そこの色）
#[derive(Clone, Copy)]
struct Laid {
    s: Spot,
    c: [f64; 3],
}

/// 構造テンソル（xx・yy・xy）を RGB の 3 つの面に入れたもの（ぼかす前）
fn tensor(px: &[f64], w: usize, h: usize) -> Vec<f64> {
    let d = ((w.max(h) as f64 / RULE).round() as usize).max(1);
    let fine = raster::box_blur(px, w, h, d as i64);
    let mut st = vec![0.0; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let at = |x: usize, y: usize| luma(&fine[(y * w + x) * 3..]);
            let gx = at((x + d).min(w - 1), y) - at(x.saturating_sub(d), y);
            let gy = at(x, (y + d).min(h - 1)) - at(x, y.saturating_sub(d));
            st[(y * w + x) * 3..][..3].copy_from_slice(&[gx * gx, gy * gy, gx * gy]);
        }
    }
    st
}

/// 1 枚の絵に、段ごとに破片を並べる。小さい段ほど細かい所に多く、向きは筆目（勾配に直角）にそろえる
fn lay(p: &Pic, counts: &[usize; 3], seed: u64) -> [Vec<Laid>; 3] {
    let (w, h) = (p.w, p.h);
    let u = w.max(h) as f64 / RULE;
    let r = |v: f64| ((v * u).round() as i64).max(1);
    // 動画は、コマごとに求めてから平均する（絵を平均すると、動く物がぼけて細かさが消える）
    let st = if p.looks.is_empty() {
        tensor(&p.px, w, h)
    } else {
        let mut sum = vec![0.0; w * h * 3];
        for f in &p.looks {
            let px: Vec<f64> = f.iter().map(|&v| v as f64).collect();
            sum.iter_mut().zip(tensor(&px, w, h)).for_each(|(a, b)| *a += b / p.looks.len() as f64);
        }
        sum
    };
    let st = raster::box_blur(&st, w, h, r(4.0));
    let mut rng = Rng::new(seed_for(seed ^ KEY_LAY, 1, 0));
    let mut k = 0;
    counts.map(|n| {
        let blur = raster::box_blur(&p.px, w, h, r(BLUR[k]));
        let gap = ((w * h) as f64 / n.max(1) as f64).sqrt() * 0.8;
        let (cw, ch) = ((w as f64 / gap) as usize + 1, (h as f64 / gap) as usize + 1);
        let mut cells: Vec<Vec<(f64, f64)>> = vec![Vec::new(); cw * ch];
        let mut out = Vec::with_capacity(n);
        let mut tries = 0usize;
        while out.len() < n {
            let (x, y) = (rng.f() * w as f64, rng.f() * h as f64);
            let i = (y as usize * w + x as usize) * 3;
            let detail = ((st[i] + st[i + 1]).sqrt() / 26.0).min(1.0);
            if rng.f() > [1.0, 0.35 + 0.65 * detail, 0.1 + 0.9 * detail][k] {
                continue;
            }
            // 間隔は、置けない回数が増えるほど緩める
            let lim = gap * [1.0, 0.75, 0.5][k] * (1.0 - tries as f64 / (n * 12) as f64).max(0.25);
            tries += 1;
            let (cx, cy) = ((x / gap) as usize, (y / gap) as usize);
            let near = (cy.saturating_sub(1)..(cy + 2).min(ch)).any(|b| (cx.saturating_sub(1)..(cx + 2).min(cw)).any(|a| cells[b * cw + a].iter().any(|q| (q.0 - x).hypot(q.1 - y) < lim)));
            if near && tries < n * 200 {
                continue;
            }
            cells[cy * cw + cx].push((x, y));
            let a = 0.5 * (2.0 * st[i + 2]).atan2(st[i] - st[i + 1]) + PI / 2.0;
            out.push(Laid { s: Spot { x, y, a }, c: [blur[i], blur[i + 1], blur[i + 2]] });
        }
        k += 1;
        out
    })
}

/// 組にしている途中の破片: 絵ごとの場所と、面ごとの色の和と数
struct Group {
    v: Vec<Laid>,
    m: Vec<([f64; 3], f64)>,
}

/// 並べた破片を、隣り合う絵どうしで組にする（1 つの段）。色の違い（同じ面を使う絵の間だけ）と行き先のずれの和を、入れ替えで小さくする
fn pair(lists: Vec<Vec<Laid>>, pics: &[Pic], c: &Cfg, class: usize) -> Vec<Group> {
    let faces = (0..pics.len()).map(|k| c.side.face(k)).max().unwrap_or(0) + 1;
    let long = pics.iter().map(|p| p.w.max(p.h)).max().unwrap_or(1) as f64;
    let per = (RULE / long).powi(2) * FAR;
    let mut lists = lists.into_iter();
    let mut g: Vec<Group> = lists
        .next()
        .unwrap_or_default()
        .into_iter()
        .map(|l| {
            let mut m = vec![([0.0; 3], 0.0); faces];
            m[0] = (l.c, 1.0);
            Group { v: vec![l], m }
        })
        .collect();
    let n = g.len() as u64;
    for (z, mut q) in lists.enumerate() {
        let z = z + 1;
        let f = c.side.face(z);
        let has = n > 0 && g[0].m[f].1 > 0.0;
        if has {
            // 明るさの順に並べて始める
            let key = |u: &Group| luma(&u.m[f].0) / u.m[f].1;
            g.sort_by(|a, b| key(a).total_cmp(&key(b)));
            q.sort_by(|a, b| luma(&a.c).total_cmp(&luma(&b.c)));
        }
        let mid = |k: usize| (pics[k].w as f64 / 2.0, pics[k].h as f64 / 2.0);
        let (ma, mb) = (mid(z - 1), mid(z));
        // 破片ごとの、色と、絵の真ん中から見た行き先と、色の明るさ
        let want: Vec<([f64; 3], f64, f64, f64)> = g
            .iter()
            .enumerate()
            .map(|(i, u)| {
                let key = c.seed ^ KEY_MIX ^ ((class as u64) << 56);
                let (r, a) = (hash01(key, i as u64, z as u64 * 2).sqrt() * c.mix * long, hash01(key, i as u64, z as u64 * 2 + 1) * 2.0 * PI);
                let s = u.v[z - 1].s;
                let m = u.m[f];
                let col = m.0.map(|v| v / m.1.max(1.0));
                (col, s.x - ma.0 + r * a.cos(), s.y - ma.1 + r * a.sin(), luma(&col))
            })
            .collect();
        let mut q: Vec<(Laid, f64)> = q.into_iter().map(|l| { let y = luma(&l.c); (l, y) }).collect();
        let cost = |u: &([f64; 3], f64, f64, f64), (l, y): &(Laid, f64)| {
            let far = per * ((u.1 - l.s.x + mb.0).powi(2) + (u.2 - l.s.y + mb.1).powi(2));
            if !has {
                return far;
            }
            let d = u.3 - y;
            far + 2.0 * d * d + (0..3).map(|k| (u.0[k] - l.c[k]).powi(2)).sum::<f64>()
        };
        // 今の組の費用（入れ替えたときだけ直す）
        let mut now: Vec<f64> = want.iter().zip(&q).map(|(u, l)| cost(u, l)).collect();
        let mut rng = Rng::new(seed_for(c.seed ^ KEY_PAIR, z as u64, class as u64));
        for t in 0..if n > 1 { (n * 2500).min(60_000_000) } else { 0 } {
            let i = rng.n(n) as usize;
            // 色のあるときは、半分は明るさの近い相手と試す
            let j = if t & 1 == 1 || !has { rng.n(n) as usize } else { (i as f64 + (rng.f() - 0.5) * n as f64 * 0.1).clamp(0.0, (n - 1) as f64) as usize };
            let (a, b) = (cost(&want[i], &q[j]), cost(&want[j], &q[i]));
            if now[i] + now[j] > a + b {
                q.swap(i, j);
                (now[i], now[j]) = (a, b);
            }
        }
        for (u, (l, _)) in g.iter_mut().zip(q) {
            (0..3).for_each(|k| u.m[f].0[k] += l.c[k]);
            u.m[f].1 += 1.0;
            u.v.push(l);
        }
    }
    g
}

/// 絵 1 枚の、破片ごとの重み（画素の番号と、上の破片に隠れた後の重み）と、まわりの色が透ける割合
struct Weights {
    l: Vec<Vec<(u32, f32)>>,
    rest: Vec<f32>,
}

fn weights(v: &[Piece], k: usize, w: usize, h: usize, c: &Cfg) -> Weights {
    let t = Target::canvas(w, h, c.alpha);
    let mut rest = vec![1f32; w * h];
    let mut l: Vec<Vec<(u32, f32)>> = v
        .iter()
        .rev()
        .map(|q| {
            let mut o = Vec::new();
            t.cover(&q.shape(k, c).e, |i, w| {
                let (i, w) = (i / 3, (w * c.alpha) as f32);
                if rest[i] * w > 0.002 {
                    o.push((i as u32, rest[i] * w));
                }
                rest[i] *= 1.0 - w;
            });
            o
        })
        .collect();
    l.reverse();
    Weights { l, rest }
}

/// 同じ面を使う絵の組について、誤差の二乗の和が小さくなる色を求める
fn solve(v: &[Piece], ks: &[usize], pics: &[Pic], c: &Cfg, threads: usize) -> Vec<[f64; 3]> {
    let f = c.side.face(ks[0]);
    let start: Vec<[f64; 3]> = v.iter().map(|p| p.colors[f]).collect();
    let mut col = start.clone();
    let long = pics.iter().map(|p| p.w.max(p.h)).max().unwrap_or(1) as f64;
    let pull = PULL * (long / RULE).powi(2);
    let ws: Vec<Weights> = over(ks, threads, |&k| weights(v, k, pics[k].w, pics[k].h, c));
    let idx: Vec<usize> = (0..ks.len()).collect();
    for _ in 0..ROUNDS {
        // 絵ごとに、破片ごとの (重みの和・重み × 残り) を求め、絵の順に足す（スレッドの数によらない）
        let parts = over(&idx, threads, |&i| {
            let (w, p) = (&ws[i], &pics[ks[i]]);
            let mut r: Vec<f32> = p.px.iter().enumerate().map(|(j, x)| *x as f32 - w.rest[j / 3] * c.back[j % 3] as f32).collect();
            for (l, k) in w.l.iter().zip(&col) {
                let k = k.map(|x| x as f32);
                for &(j, q) in l {
                    (0..3).for_each(|z| r[j as usize * 3 + z] -= q * k[z]);
                }
            }
            w.l.iter()
                .map(|l| {
                    let mut s = [0f64; 4];
                    for &(j, q) in l {
                        s[3] += q as f64;
                        (0..3).for_each(|z| s[z] += (q * r[j as usize * 3 + z]) as f64);
                    }
                    s
                })
                .collect::<Vec<_>>()
        });
        for (i, k) in col.iter_mut().enumerate() {
            let s = parts.iter().fold([0.0; 4], |a, p| std::array::from_fn(|z| a[z] + p[i][z]));
            for z in 0..3 {
                k[z] = (k[z] + (s[z] + pull * (start[i][z] - k[z])) / (pull + s[3])).clamp(0.0, 255.0);
            }
        }
    }
    col
}

/// 動画のコマの色を決めるくり返しの数
const STEPS: usize = 2;

/// 動画の絵 1 本の、コマごとの色を解く道具（GDR-ANIM-060）。破片の場所は動かないので、重みは 1 回だけ求める
pub struct Tones {
    ws: Weights,
    back: [f64; 3],
    pull: f64,
    /// 破片ごとの、その場所の色を拾う 9 点（RGB の面の番号）
    near: Vec<[u32; 9]>,
    /// 破片ごとの、引き戻しを足した対角の値
    diag: Vec<f64>,
}

impl Tones {
    pub fn new(v: &[Piece], k: usize, w: usize, h: usize, c: &Cfg) -> Tones {
        let ws = weights(v, k, w, h, c);
        let u = w.max(h) as f64 / RULE;
        let pull = PULL * u * u;
        let [a, b, _] = split(v.len());
        let near = v
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let r = BLUR[(i >= a) as usize + (i >= a + b) as usize] * u;
                let at = |p: f64, d: usize, n: usize| (p + r * (d as f64 - 1.0)).clamp(0.0, n as f64 - 1.0) as usize;
                std::array::from_fn(|j| ((at(q.spots[k].y, j / 3, h) * w + at(q.spots[k].x, j % 3, w)) * 3) as u32)
            })
            .collect();
        let diag = ws.l.iter().map(|l| l.iter().map(|x| (x.1 * x.1) as f64).sum::<f64>() + pull).collect();
        Tones { ws, back: c.back, pull, near, diag }
    }

    /// 破片の色 q（の a 倍）で塗った分を、r から引く
    fn take(&self, r: &mut [f32], q: &[[f64; 3]], a: f64) {
        for (l, q) in self.ws.l.iter().zip(q) {
            let q = q.map(|x| (x * a) as f32);
            for &(j, w) in l {
                let p = &mut r[j as usize * 3..][..3];
                (0..3).for_each(|z| p[z] -= w * q[z]);
            }
        }
    }

    /// 破片ごとの、重み × r の和
    fn gather(&self, r: &[f32]) -> Vec<[f64; 3]> {
        let one = |l: &Vec<(u32, f32)>| {
            let mut s = [0f32; 3];
            for &(j, w) in l {
                let p = &r[j as usize * 3..][..3];
                (0..3).for_each(|z| s[z] += w * p[z]);
            }
            s.map(|v| v as f64)
        };
        self.ws.l.iter().map(one).collect()
    }

    /// 始めの色: 見えている所の色の和に、その場所の色を引き戻しの重さで混ぜた平均。
    /// ほとんど隠れた破片は、その場所の色になる（飛んでいる間は丸ごと見えるので、すき間の色だけでは外れる）
    fn start(&self, px: &[u8]) -> Vec<[f64; 3]> {
        let one = |(l, near): (&Vec<(u32, f32)>, &[u32; 9])| {
            let mut s: [f64; 3] = std::array::from_fn(|z| near.iter().map(|&i| px[i as usize + z] as f64).sum::<f64>() / 9.0 * self.pull);
            let mut m = self.pull;
            for &(j, w) in l {
                m += w as f64;
                (0..3).for_each(|z| s[z] += w as f64 * px[j as usize * 3 + z] as f64);
            }
            s.map(|v| v / m)
        };
        self.ws.l.iter().zip(&self.near).map(one).collect()
    }

    /// コマ px の、破片ごとの色。始めの色から、対角で割る共役勾配を STEPS 回
    pub fn solve(&self, px: &[u8]) -> Vec<[u8; 3]> {
        self.refine(px, STEPS).into_iter().map(|c| c.map(|v| v.round().clamp(0.0, 255.0) as u8)).collect()
    }

    fn refine(&self, px: &[u8], steps: usize) -> Vec<[f64; 3]> {
        let mut x = self.start(px);
        let mut r: Vec<f32> = px.iter().enumerate().map(|(j, &v)| v as f32 - self.ws.rest[j / 3] * self.back[j % 3] as f32).collect();
        self.take(&mut r, &x, 1.0);
        let mut g = self.gather(&r);
        let mut p: Vec<[f64; 3]> = g.iter().zip(&self.diag).map(|(g, d)| g.map(|v| v / d)).collect();
        let size = |g: &[[f64; 3]]| g.iter().zip(&self.diag).fold([0.0; 3], |s, (g, d)| std::array::from_fn(|z| s[z] + g[z] * g[z] / d));
        let ratio = |a: f64, b: f64| if b > 0.0 { a / b } else { 0.0 };
        let mut now = size(&g);
        for _ in 0..steps {
            r.fill(0.0);
            self.take(&mut r, &p, -1.0);
            let mut q = self.gather(&r);
            q.iter_mut().zip(&p).for_each(|(q, p)| (0..3).for_each(|z| q[z] += self.pull * p[z]));
            let pq = p.iter().zip(&q).fold([0.0; 3], |s: [f64; 3], (p, q)| std::array::from_fn(|z| s[z] + p[z] * q[z]));
            for i in 0..x.len() {
                for z in 0..3 {
                    let a = ratio(now[z], pq[z]);
                    x[i][z] += a * p[i][z];
                    g[i][z] -= a * q[i][z];
                }
            }
            let next = size(&g);
            for i in 0..p.len() {
                (0..3).for_each(|z| p[i][z] = g[i][z] / self.diag[i] + ratio(next[z], now[z]) * p[i][z]);
            }
            now = next;
        }
        x
    }
}

/// 順を保って並列に計算する
pub fn over<T: Sync, R: Send>(v: &[T], threads: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let mut out = Vec::with_capacity(v.len());
    for part in v.chunks(threads.max(1)) {
        let f = &f;
        out.extend(std::thread::scope(|s| {
            let hs: Vec<_> = part.iter().map(|x| s.spawn(move || f(x))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()
        }));
    }
    out
}

/// 1 組の破片を作る。返す順が重ねる順（大きい段から）
pub fn make(pics: &[Pic], c: &Cfg) -> Vec<Piece> {
    let counts = split(c.n);
    let area = pics.iter().map(|p| p.w * p.h).max().unwrap_or(0) as f64;
    let idx: Vec<usize> = (0..pics.len()).collect();
    let mut laid = over(&idx, c.threads, |&k| lay(&pics[k], &counts, seed_for(c.seed, k as u64, 1)));
    let lists: Vec<(usize, Vec<Vec<Laid>>)> = (0..3).map(|z| (z, laid.iter_mut().map(|l| std::mem::take(&mut l[z])).collect())).collect();
    let groups = std::thread::scope(|s| {
        let hs: Vec<_> = lists.into_iter().map(|(z, l)| (s.spawn(move || pair(l, pics, c, z)), z)).collect();
        hs.into_iter().map(|(h, z)| (h.join().unwrap(), z)).collect::<Vec<_>>()
    });
    let mut v: Vec<Piece> = Vec::with_capacity(c.n);
    for (mut g, z) in groups {
        // 段の中の重ねる順は、並べた順や明るさの順から離す
        let mut rng = Rng::new(seed_for(c.seed ^ KEY_ORDER, z as u64, 0));
        for i in (1..g.len()).rev() {
            g.swap(i, rng.n(i as u64 + 1) as usize);
        }
        let (_, cover, ratio) = CLASSES[z];
        // 面積 = 4・rx・ry（長方形）か π・rx・ry（楕円）
        let ry = (area * cover / g.len().max(1) as f64 / if c.rect { 4.0 } else { PI } / ratio).sqrt() * c.size;
        v.extend(g.into_iter().map(|u| Piece { rx: ry * ratio, ry, spots: u.v.iter().map(|l| l.s).collect(), colors: u.m.iter().map(|m| m.0.map(|x| x / m.1.max(1.0))).collect() }));
    }
    let faces = v.first().map_or(0, |p| p.colors.len());
    let sets: Vec<Vec<usize>> = (0..faces).map(|f| idx.iter().copied().filter(|&k| c.side.face(k) == f).collect()).collect();
    // 面は互いに関わらない。面が多ければ面を並列に、少なければ絵を並列に
    // 動画の絵（面は絵ごと）の色は、動画のコマと同じ解き方にそろえる
    let own = |ks: &Vec<usize>| match pics[ks[0]].looks.first() {
        Some(px) => Tones::new(&v, ks[0], pics[ks[0]].w, pics[ks[0]].h, c).solve(px).into_iter().map(|x| x.map(f64::from)).collect(),
        None => solve(&v, ks, pics, c, 1),
    };
    let cols: Vec<Vec<[f64; 3]>> = if c.side == Side::Each { over(&sets, c.threads, own) } else { sets.iter().map(|ks| solve(&v, ks, pics, c, c.threads)).collect() };
    for (i, p) in v.iter_mut().enumerate() {
        p.colors = cols.iter().map(|l| l[i]).collect();
    }
    v
}

/// 絵 k の、描いた絵と元の絵の誤差（RMSE）
pub fn rmse(v: &[Piece], k: usize, p: &Pic, c: &Cfg) -> f64 {
    let cur = paint(v, k, p.w, p.h, c);
    (cur.iter().zip(&p.px).map(|(a, b)| (a - b) * (a - b)).sum::<f64>() / cur.len() as f64).sqrt()
}

/// 全部の絵の誤差
pub fn errors(v: &[Piece], pics: &[Pic], c: &Cfg) -> Vec<f64> {
    let idx: Vec<usize> = (0..pics.len()).collect();
    over(&idx, c.threads, |&k| rmse(v, k, &pics[k], c))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// なめらかな色と、円の縁のある絵
    pub(crate) fn pic(w: usize, h: usize, key: usize) -> Pic {
        let mut px = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let (u, v) = (x as f64 / w as f64, y as f64 / h as f64);
                let inside = (u - 0.3 - 0.1 * key as f64).hypot(v - 0.5) < 0.25;
                let c = if inside { [230.0, 60.0 + 30.0 * key as f64, 40.0] } else { [40.0 + 80.0 * u, 90.0 + 60.0 * v, 150.0 - 40.0 * u] };
                px.extend(c);
            }
        }
        Pic { w, h, px, looks: Vec::new() }
    }

    pub(crate) fn cfg(n: usize, side: Side) -> Cfg {
        Cfg { n, size: 1.0, alpha: 0.94, rect: true, side, mix: 0.25, back: [18.0, 18.0, 20.0], seed: 0, threads: 4 }
    }

    #[test]
    fn splits_counts() {
        for n in [1, 2, 3, 10, 12000] {
            let s = split(n);
            assert_eq!(s.iter().sum::<usize>(), n);
            assert!(s[0] >= 1);
        }
        assert_eq!(split(12400), [1000, 3400, 8000]);
    }

    #[test]
    fn one_set_draws_every_picture() {
        let pics = [pic(120, 90, 0), pic(80, 110, 1), pic(100, 100, 2)];
        for (side, faces) in [(Side::Each, 3), (Side::Two, 2), (Side::One, 1)] {
            for rect in [true, false] {
                let c = Cfg { rect, ..cfg(1500, side) };
                let v = make(&pics, &c);
                assert_eq!(v.len(), 1500);
                assert!(v.iter().all(|p| p.spots.len() == 3 && p.colors.len() == faces));
                // 大きい段から
                assert!(v.windows(2).all(|w| w[0].rx >= w[1].rx));
                for (k, e) in errors(&v, &pics, &c).into_iter().enumerate() {
                    // 色を分け合うほど悪い。どれも 1 色で塗った絵（RMSE 50 ほど）よりずっと近い
                    assert!(e < if side == Side::One { 32.0 } else { 24.0 }, "{side:?} {k}: {e}");
                }
            }
        }
    }

    #[test]
    fn same_for_any_threads() {
        let pics = [pic(60, 50, 0), pic(50, 60, 1), pic(60, 60, 2)];
        for side in [Side::Each, Side::Two, Side::One] {
            let c = cfg(400, side);
            let a = make(&pics, &Cfg { threads: 1, ..c });
            assert_eq!(a, make(&pics, &Cfg { threads: 7, ..c }));
            assert_ne!(a, make(&pics, &Cfg { seed: 1, ..c }));
        }
    }

    #[test]
    fn tiny_inputs() {
        for n in [1, 2, 5] {
            let v = make(&[pic(3, 40, 0), pic(1, 1, 1)], &cfg(n, Side::Each));
            assert_eq!(v.len(), n);
            assert!(v.iter().all(|p| p.rx.is_finite() && p.rx > 0.0 && p.colors.iter().flatten().all(|x| (0.0..=255.0).contains(x))));
        }
    }

    /// 入り混じりを大きくすると、隣どうしだった破片が離れた所へ行く
    #[test]
    fn mix_scatters() {
        let pics = [pic(100, 100, 0), pic(100, 100, 1)];
        let far = |mix: f64| {
            let v = make(&pics, &Cfg { mix, ..cfg(600, Side::Each) });
            v.iter().map(|p| (p.spots[0].x - p.spots[1].x).hypot(p.spots[0].y - p.spots[1].y)).sum::<f64>() / 600.0
        };
        let (a, b) = (far(0.0), far(0.4));
        assert!(a < 6.0 && b > 15.0, "{a} {b}");
    }

    /// 動画のコマの色: くり返しなしより悪くない・隠れた破片はその場所の色から離れない・元の解き方に近い
    #[test]
    fn tones_of_a_frame() {
        let p = pic(120, 90, 1);
        let c = Cfg { n: 400, size: 1.0, alpha: 0.94, rect: true, side: Side::Each, mix: 0.2, back: [18.0; 3], seed: 5, threads: 3 };
        let mut v = make(std::slice::from_ref(&p), &c);
        let base = rmse(&v, 0, &p, &c);
        let t = Tones::new(&v, 0, 120, 90, &c);
        let px: Vec<u8> = p.px.iter().map(|x| x.round() as u8).collect();
        let mut err = |col: &[[f64; 3]]| {
            v.iter_mut().zip(col).for_each(|(q, k)| q.colors[0] = *k);
            rmse(&v, 0, &p, &c)
        };
        let (e0, e2) = (err(&t.refine(&px, 0)), err(&t.refine(&px, STEPS)));
        assert!(e2 <= e0 && e2 < base * 1.1, "{e0} {e2} {base}");
        let col = t.solve(&px);
        let mut hidden = 0;
        for (i, l) in t.ws.l.iter().enumerate() {
            if l.iter().map(|x| x.1).sum::<f32>() < 0.2 * t.pull as f32 {
                hidden += 1;
                for z in 0..3 {
                    let near = t.near[i].iter().map(|&j| px[j as usize + z] as f64).sum::<f64>() / 9.0;
                    assert!((col[i][z] as f64 - near).abs() < 40.0, "{i}: {} {near}", col[i][z]);
                }
            }
        }
        assert!(hidden > 0);
    }

    /// 細かさを見るコマが px の 1 枚だけなら、並べ方は絵と同じ。2 枚なら両方の細かい所に置く
    #[test]
    fn looks_of_a_video() {
        let p = pic(60, 60, 0);
        let px: Vec<u8> = p.px.iter().map(|x| x.round() as u8).collect();
        let f: Vec<f64> = px.iter().map(|&x| x as f64).collect();
        let n = split(300);
        let at = |looks: Vec<Arc<Vec<u8>>>| lay(&Pic { w: 60, h: 60, px: f.clone(), looks }, &n, 9).concat().iter().map(|l| l.s).collect::<Vec<_>>();
        let a = Arc::new(px);
        assert_eq!(at(vec![]), at(vec![a.clone()]));
        assert_ne!(at(vec![]), at(vec![a, Arc::new(pic(60, 60, 2).px.iter().map(|x| x.round() as u8).collect())]));
    }
}
