//! 線の骨に付けた層を、三角形の網目でゆがめて曲げる（GDR-ANIM-050）。
//! 中心線・網目の頂点・頂点ごとの重みは時刻によらないので最初に 1 回だけ作り、コマごとには中心線を動かして頂点を混ぜる

use super::file::Bone;
use super::pose::Mat;
use crate::camera::{self, LayerImg};
use crate::opts::Set;

/// 混ぜる重みのうち、小さくて捨てるもの
const W_MIN: f64 = 1e-5;

/// 中心線の点: 場所（評価の画素）と、根元からの区間の番号と中の割合（区間 j の真ん中なら j + 0.5）
struct Spine {
    pts: Vec<(f64, f64)>,
    s: Vec<f64>,
}

/// 点を通るなめらかな線（Catmull-Rom。端の点は 2 回使う）。1 区間を step に分ける
fn spine(pts: &[(f64, f64)], k: f64, step: usize) -> Spine {
    let p = |i: isize| {
        let q = pts[i.clamp(0, pts.len() as isize - 1) as usize];
        (q.0 * k, q.1 * k)
    };
    let mut out = Spine { pts: Vec::new(), s: Vec::new() };
    for i in 0..pts.len() - 1 {
        let (a, b, c, d) = (p(i as isize - 1), p(i as isize), p(i as isize + 1), p(i as isize + 2));
        let f = |a: f64, b: f64, c: f64, d: f64, t: f64| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
        for n in 0..step {
            let t = n as f64 / step as f64;
            out.pts.push((f(a.0, b.0, c.0, d.0, t), f(a.1, b.1, c.1, d.1, t)));
            out.s.push(i as f64 + t);
        }
    }
    out.pts.push(p(pts.len() as isize - 1));
    out.s.push((pts.len() - 1) as f64);
    out
}

/// 場所 s での向きの変わり（ラジアン）。関節 j の角度は、区間 j の根元側から soft の割合の間でまっすぐ増える
fn turn(s: f64, deg: &[f64], soft: f64) -> f64 {
    deg.iter().enumerate().map(|(j, a)| a * ((s - j as f64) / soft).clamp(0.0, 1.0)).sum::<f64>().to_radians()
}

/// 網目の頂点: 止めた場所と、付く中心線の点の番号と重み（合計 1）
struct Vert {
    at: (f64, f64),
    w: Vec<(usize, f64)>,
}

/// 層 1 つの曲げの材料
pub struct Bend {
    spine: Spine,
    soft: f64,
    verts: Vec<Vert>,
    tris: Vec<[usize; 3]>,
}

/// 層 1 枚を塗る面（重みを掛けた色 3 つと重み）。コマをまたいで使い回す
#[derive(Default)]
pub struct Sheet {
    px: Vec<[f64; 4]>,
}

impl Bend {
    /// range は受け持つ区間（最初と最後。None なら全部）。その区間の中心線の点にだけ頂点を付ける
    pub fn new(bone: &Bone, range: Option<(usize, usize)>, img: &LayerImg, (w, h): (usize, usize), k: f64, set: &Set) -> Bend {
        let long = w.max(h) as f64;
        let spine = spine(&bone.pts, k, set.num("line-step") as usize);
        let (lo, hi) = range.map_or((0.0, f64::MAX), |(a, b)| (a as f64, b as f64 + 1.0));
        let used: Vec<usize> = (0..spine.s.len()).filter(|&i| (lo..=hi).contains(&spine.s[i])).collect();
        let (width2, most) = ((set.num("blend") * long).powi(2), set.num("blend-max") as usize);
        let weigh = |x: f64, y: f64| {
            let d2 = |i: usize| (x - spine.pts[i].0).powi(2) + (y - spine.pts[i].1).powi(2);
            let min = used.iter().map(|&i| d2(i)).fold(f64::MAX, f64::min);
            let mut v: Vec<(usize, f64)> = used.iter().map(|&i| (i, (-(d2(i) - min) / width2).exp())).filter(|p| p.1 >= W_MIN).collect();
            // 近い順（同じなら根元の側）に上限まで
            v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            v.truncate(most);
            let sum: f64 = v.iter().map(|p| p.1).sum();
            v.iter_mut().for_each(|p| p.1 /= sum);
            v
        };
        let g = (set.num("mesh") * long).max(set.num("mesh-min"));
        // 重みのある画素から 1 画素の内にかかるマスを全部入れる（双一次で読むと縁の外へ半画素はみ出す。細い層も落とさない）
        let (nx, ny) = ((w as f64 / g).ceil() as usize, (h as f64 / g).ceil() as usize);
        let mut on = vec![false; nx * ny];
        let cell = |v: f64, n: usize| ((v / g).floor().max(0.0) as usize).min(n - 1);
        for i in (0..w * h).filter(|&i| img.weight(i) > 0.0) {
            let (x, y) = ((i % w) as f64, (i / w) as f64);
            for cy in cell(y - 1.0, ny)..=cell(y + 2.0, ny) {
                on[cy * nx + cell(x - 1.0, nx)..=cy * nx + cell(x + 2.0, nx)].fill(true);
            }
        }
        let mut id = vec![usize::MAX; (nx + 1) * (ny + 1)];
        let (mut verts, mut tris) = (Vec::new(), Vec::new());
        for c in (0..nx * ny).filter(|&c| on[c]) {
            let (cx, cy) = (c % nx, c / nx);
            let q = [(cx, cy), (cx + 1, cy), (cx, cy + 1), (cx + 1, cy + 1)].map(|(vx, vy)| {
                let n = &mut id[vy * (nx + 1) + vx];
                if *n == usize::MAX {
                    *n = verts.len();
                    let at = (vx as f64 * g, vy as f64 * g);
                    verts.push(Vert { at, w: weigh(at.0, at.1) });
                }
                *n
            });
            tris.push([q[0], q[1], q[2]]);
            tris.push([q[1], q[3], q[2]]);
        }
        Bend { spine, soft: bone.soft.unwrap_or(set.num("soft")), verts, tris }
    }

    /// 関節の角度 deg（度）で曲げ、その後に親の変形 world を掛けたときの、点 at（重み w の頂点）の場所を出す関数
    fn mover(&self, deg: &[f64], world: Mat) -> impl Fn(&Vert) -> (f64, f64) + '_ {
        // 動かした後の中心線: 根元は動かず、隣の点までの向きを回しながら足していく
        let sp = &self.spine;
        let mut moved = vec![sp.pts[0]];
        for i in 1..sp.pts.len() {
            let (s, c) = turn((sp.s[i - 1] + sp.s[i]) / 2.0, deg, self.soft).sin_cos();
            let (dx, dy) = (sp.pts[i].0 - sp.pts[i - 1].0, sp.pts[i].1 - sp.pts[i - 1].1);
            let q = moved[i - 1];
            moved.push((q.0 + dx * c - dy * s, q.1 + dx * s + dy * c));
        }
        let rot: Vec<(f64, f64)> = sp.s.iter().map(|&s| turn(s, deg, self.soft).sin_cos()).collect();
        move |v: &Vert| {
            let (mut x, mut y) = (0.0, 0.0);
            for &(i, w) in &v.w {
                let (dx, dy) = (v.at.0 - sp.pts[i].0, v.at.1 - sp.pts[i].1);
                let (s, c) = rot[i];
                x += w * (moved[i].0 + dx * c - dy * s);
                y += w * (moved[i].1 + dx * s + dy * c);
            }
            world.apply(x, y)
        }
    }

    /// 曲げた層を out に重ねる。裏返った三角形は塗らず、その数を返す
    pub fn draw(&self, img: &LayerImg, deg: &[f64], world: Mat, (w, h): (usize, usize), sheet: &mut Sheet, out: &mut [f64]) -> usize {
        let at: Vec<(f64, f64)> = self.verts.iter().map(self.mover(deg, world)).collect();
        sheet.px.clear();
        sheet.px.resize(w * h, [0.0; 4]);
        let mut folded = 0;
        for t in &self.tris {
            let [a, b, c] = t.map(|i| at[i]);
            let [sa, sb, sc] = t.map(|i| self.verts[i].at);
            let det = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
            if det <= 0.0 {
                folded += 1;
                continue;
            }
            let span = |p: f64, q: f64, r: f64, n: usize| ((p.min(q).min(r) - 0.5).ceil().clamp(0.0, n as f64) as usize, ((p.max(q).max(r) - 0.5).floor() + 1.0).clamp(0.0, n as f64) as usize);
            let ((x0, x1), (y0, y1)) = (span(a.0, b.0, c.0, w), span(a.1, b.1, c.1, h));
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f64 + 0.5 - a.0, y as f64 + 0.5 - a.1);
                    let u = (px * (c.1 - a.1) - (c.0 - a.0) * py) / det;
                    let v = ((b.0 - a.0) * py - px * (b.1 - a.1)) / det;
                    if u < -1e-9 || v < -1e-9 || u + v > 1.0 + 1e-9 {
                        continue;
                    }
                    let (sx, sy) = (sa.0 + u * (sb.0 - sa.0) + v * (sc.0 - sa.0), sa.1 + u * (sb.1 - sa.1) + v * (sc.1 - sa.1));
                    if sx < -0.5 || sy < -0.5 || sx > w as f64 + 0.5 || sy > h as f64 + 0.5 {
                        continue;
                    }
                    let (col, wt) = camera::read4(img, w, h, sx - 0.5, sy - 0.5);
                    // 自分に折り重なった所は、重みの大きいほうを残す（透明な縁が、下の不透明な所に穴を開けない）
                    let o = &mut sheet.px[y * w + x];
                    if wt > 0.0 && wt >= o[3] {
                        *o = [col[0], col[1], col[2], wt];
                    }
                }
            }
        }
        for (o, s) in out.as_chunks_mut::<3>().0.iter_mut().zip(&sheet.px).filter(|(_, s)| s[3] > 0.0) {
            for k in 0..3 {
                o[k] = o[k] * (1.0 - s[3]) + s[k];
            }
        }
        folded
    }

    /// 点 (x, y)（評価の画素）の動いた先（確かめ用。いちばん近い頂点の重みで動かす）
    #[cfg(test)]
    pub fn moved(&self, deg: &[f64], x: f64, y: f64) -> (f64, f64) {
        let d = |v: &Vert| (v.at.0 - x).powi(2) + (v.at.1 - y).powi(2);
        let near = self.verts.iter().min_by(|a, b| d(a).total_cmp(&d(b))).unwrap();
        self.mover(deg, Mat::ID)(&Vert { at: (x, y), w: near.w.clone() })
    }

    #[cfg(test)]
    pub fn size(&self) -> (usize, usize) {
        (self.verts.len(), self.verts.iter().map(|v| v.w.len()).max().unwrap_or(0))
    }
}
