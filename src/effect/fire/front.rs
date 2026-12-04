//! 野火の火の前線と熱（燃えやすさのむら・火が届く時刻の表・熱の場）。`src/effect/fire.rs` から移した（GDR-DEV-013）

use super::*;

/// 燃えやすさのゆらぎ（0〜1）: 3 段（波の長さ l・l/2・l/4、重み 1・1/2・1/4）を重ね、真ん中から広げる
pub(super) fn fuel_noise(x: f64, y: f64, l: f64, seed: u64) -> f64 {
    let v = (value_noise(x, y, l, seed, 511) + 0.5 * value_noise(x, y, l / 2.0, seed, 512) + 0.25 * value_noise(x, y, l / 4.0, seed, 513)) / 1.75;
    (0.5 + (v - 0.5) * 2.2).clamp(0.0, 1.0)
}

/// 最短の時間の山の 1 つ（時刻の小さい順に出す）
#[derive(PartialEq)]
pub(super) struct Item(f64, usize);
impl Eq for Item {}
impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// 16 方向（8 方向と桂馬の向き。GDR-ANIM-031 レビュー A-6）
pub(super) const DIRS: [(i64, i64); 16] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1), (1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)];

/// 火が届く時刻の表（升と画素）。升の値はテストで見る
#[cfg_attr(not(test), allow(dead_code))]
pub struct Front {
    pub w: usize,
    pub h: usize,
    /// 升の大きさ（画素）と数
    pub(super) cs: usize,
    pub(super) nx: usize,
    pub(super) ny: usize,
    /// 升の時刻（秒）
    pub cell: Vec<f64>,
    /// 画素の時刻（秒）
    pub tc: Vec<f64>,
    /// 実際の飛び火の数
    pub spots: usize,
    /// 伸び縮みの掛け率（生の時刻 → 秒）
    pub scale: f64,
    /// 火が付いた所と時刻（画素の座標・秒・本火か。ほかの火に先に飲まれた飛び火は入れない。GDR-ANIM-034）
    pub ignitions: Vec<(f64, f64, f64, bool)>,
}

impl Front {
    /// w×h の絵。g は火の付く所（絵の座標）・wind は風の向き（度）・total は動画の長さ（秒）
    pub fn new(w: usize, h: usize, g: (f64, f64), wind: f64, p: &Params, seed: u64, total: f64) -> Front {
        let u = w.max(h) as f64 / 1280.0;
        let cs = ((4.0 * u).round() as usize).max(1);
        let (nx, ny) = (w.div_ceil(cs).max(1), h.div_ceil(cs).max(1));
        let n = nx * ny;
        let center = |i: usize| (((i % nx) as f64 + 0.5) * cs as f64, ((i / nx) as f64 + 0.5) * cs as f64);
        // 升ごとの燃えやすさ
        let speed: Vec<f64> = (0..n)
            .map(|i| {
                let (x, y) = center(i);
                1.0 + p.fuel * (fuel_noise(x, y, p.patch * u, seed) - 0.5) * 2.0
            })
            .collect();
        let th = wind.to_radians();
        let wd = (th.cos(), -th.sin());
        // 辺ごとの風の寄与（16 方向）
        let wf: Vec<f64> = DIRS
            .iter()
            .map(|&(dx, dy)| {
                let l = ((dx * dx + dy * dy) as f64).sqrt();
                1.0 + p.bias * (dx as f64 * wd.0 + dy as f64 * wd.1) / l
            })
            .collect();
        let dijkstra = |src: &[(usize, f64)]| -> Vec<f64> {
            let mut t = vec![f64::INFINITY; n];
            let mut heap = BinaryHeap::new();
            for &(i, t0) in src {
                if t0 < t[i] {
                    t[i] = t0;
                    heap.push(Item(t0, i));
                }
            }
            while let Some(Item(ti, i)) = heap.pop() {
                if ti > t[i] {
                    continue;
                }
                let (x, y) = ((i % nx) as i64, (i / nx) as i64);
                for (k, &(dx, dy)) in DIRS.iter().enumerate() {
                    let (x2, y2) = (x + dx, y + dy);
                    if x2 < 0 || y2 < 0 || x2 >= nx as i64 || y2 >= ny as i64 {
                        continue;
                    }
                    let j = y2 as usize * nx + x2 as usize;
                    let l = ((dx * dx + dy * dy) as f64).sqrt();
                    let tj = ti + l / (0.5 * (speed[i] + speed[j]) * wf[k]);
                    if tj < t[j] {
                        t[j] = tj;
                        heap.push(Item(tj, j));
                    }
                }
            }
            t
        };
        let gx = (g.0 / cs as f64).floor().clamp(0.0, (nx - 1) as f64) as usize;
        let gy = (g.1 / cs as f64).floor().clamp(0.0, (ny - 1) as f64) as usize;
        let g0 = gy * nx + gx;
        let main = dijkstra(&[(g0, 0.0)]);
        // 飛び火: 本火だけの表から、風下で遅く届く升を選ぶ（飛び火どうしは長い辺の 15% 以上離す）。時刻は本火の 0.55 倍
        let tmax = main.iter().cloned().fold(0.0, f64::max);
        let (cx0, cy0) = center(g0);
        let far = 0.15 * w.max(h) as f64;
        let mut picked: Vec<usize> = Vec::new();
        for downwind in [true, false] {
            if picked.len() >= p.spots || tmax <= 0.0 {
                break;
            }
            let mut cand: Vec<usize> = (0..n)
                .filter(|&i| {
                    let (x, y) = center(i);
                    let down = (x - cx0) * wd.0 + (y - cy0) * wd.1 > 0.0;
                    (!downwind || down) && (0.5 * tmax..=0.9 * tmax).contains(&main[i])
                })
                .collect();
            cand.sort_by(|&a, &b| rnd(seed, a as u64, 521).total_cmp(&rnd(seed, b as u64, 521)));
            for i in cand {
                if picked.len() >= p.spots {
                    break;
                }
                let (x, y) = center(i);
                if picked.iter().all(|&j| {
                    let (a, b) = center(j);
                    (x - a).hypot(y - b) >= far
                }) && (x - cx0).hypot(y - cy0) >= far
                {
                    picked.push(i);
                }
            }
        }
        let raw = if picked.is_empty() {
            main.clone()
        } else {
            let mut src = vec![(g0, 0.0)];
            src.extend(picked.iter().map(|&i| (i, 0.55 * main[i])));
            dijkstra(&src)
        };
        // 一律に伸び縮み: いちばん遅い升が S − rough 秒、火の付く所が hold 秒
        let m = raw.iter().cloned().fold(0.0, f64::max);
        let s = (p.spread(total) - p.rough).max(0.0);
        let k = if m > 0.0 { s / m } else { 0.0 };
        let cell: Vec<f64> = raw.iter().map(|&t| p.hold + t * k).collect();
        let mut ignitions = vec![(center(g0).0, center(g0).1, p.hold, true)];
        for &i in &picked {
            if raw[i] >= 0.55 * main[i] - 1e-12 {
                ignitions.push((center(i).0, center(i).1, cell[i], false));
            }
        }
        // 画素へ双 1 次で補い、遅い側へぎざぎざを足す
        let mut tc = Vec::with_capacity(w * h);
        for y in 0..h {
            let fy = ((y as f64 + 0.5) / cs as f64 - 0.5).clamp(0.0, (ny - 1) as f64);
            let (y0, ty) = (fy.floor() as usize, fy - fy.floor());
            let y1 = (y0 + 1).min(ny - 1);
            for x in 0..w {
                let fx = ((x as f64 + 0.5) / cs as f64 - 0.5).clamp(0.0, (nx - 1) as f64);
                let (x0, tx) = (fx.floor() as usize, fx - fx.floor());
                let x1 = (x0 + 1).min(nx - 1);
                let a = cell[y0 * nx + x0] + (cell[y0 * nx + x1] - cell[y0 * nx + x0]) * tx;
                let b = cell[y1 * nx + x0] + (cell[y1 * nx + x1] - cell[y1 * nx + x0]) * tx;
                tc.push(a + (b - a) * ty + p.rough * rnd(seed, (y * w + x) as u64, 503));
            }
        }
        Front { w, h, cs, nx, ny, cell, tc, spots: picked.len(), scale: k, ignitions }
    }

    /// 絵の座標 (x, y) の時刻（秒。はみ出しは端の画素）
    pub fn time_at(&self, x: f64, y: f64) -> f64 {
        let (i, j) = ((x.max(0.0) as usize).min(self.w - 1), (y.max(0.0) as usize).min(self.h - 1));
        self.tc[j * self.w + i]
    }

    /// 升の数（テスト用）
    #[cfg(test)]
    pub(super) fn cells(&self) -> (usize, usize, usize) {
        (self.cs, self.nx, self.ny)
    }
}

/// 熱の場（GDR-ANIM-034）: 升ごとの熱を半径 r 升の箱で 2 回ぼかし、(2r + 1) 倍して 0〜1 に切る（前線のそばでおよそ 1）
pub(super) struct Heat {
    pub(super) v: Vec<f64>,
    pub(super) gw: usize,
    pub(super) gh: usize,
    pub(super) gs: f64,
}

impl Heat {
    pub(super) fn new(mut v: Vec<f64>, gw: usize, gh: usize, gs: usize, r: usize) -> Heat {
        let blur = |v: &mut Vec<f64>, n: usize, stride: usize, lines: usize, step: usize| {
            let mut tmp = vec![0.0; n];
            for l in 0..lines {
                let at = |k: usize| l * step + k * stride;
                let mut sum = 0.0;
                for k in 0..=r.min(n - 1) {
                    sum += v[at(k)];
                }
                for k in 0..n {
                    tmp[k] = sum / (2 * r + 1) as f64;
                    if k + r + 1 < n {
                        sum += v[at(k + r + 1)];
                    }
                    if k >= r {
                        sum -= v[at(k - r)];
                    }
                }
                for k in 0..n {
                    v[at(k)] = tmp[k];
                }
            }
        };
        for _ in 0..2 {
            blur(&mut v, gw, 1, gh, gw);
            blur(&mut v, gh, gw, gw, 1);
        }
        let m = (2 * r + 1) as f64;
        v.iter_mut().for_each(|x| *x = if *x * m < 1e-6 { 0.0 } else { (*x * m).min(1.0) });
        Heat { v, gw, gh, gs: gs as f64 }
    }

    /// 画素 (x, y) の値（双 1 次。外は端）
    pub(super) fn at(&self, x: f64, y: f64) -> f64 {
        let fx = (x / self.gs - 0.5).clamp(0.0, (self.gw - 1) as f64);
        let fy = (y / self.gs - 0.5).clamp(0.0, (self.gh - 1) as f64);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(self.gw - 1), (y0 + 1).min(self.gh - 1));
        let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
        let g = |x: usize, y: usize| self.v[y * self.gw + x];
        let a = g(x0, y0) + (g(x1, y0) - g(x0, y0)) * tx;
        let b = g(x0, y1) + (g(x1, y1) - g(x0, y1)) * tx;
        a + (b - a) * ty
    }
}
