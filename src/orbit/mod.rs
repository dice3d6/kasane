//! 彫刻 `--orbit`（GDR-ANIM-052・055）: 2 枚の絵の図形を、重ねた順に奥行きへ並べ、カメラが回り込む動画。
//! 正面では 1 枚目、真裏では 2 枚目の絵にぴったり重なる。長さの単位は評価の画素で、表の値は絵の長い辺の倍数。
//! 座標は絵の真ん中が原点。x は右・y は下・z は正面のカメラの側。

use crate::fit::{Params, Shape, Target};
use crate::geom::{Ellipse, Geom, centroid};
use crate::movie::{self, FrameCfg, Open, Screen, Sink};
use crate::opts::{Set, Spec, Ty};
use crate::rng;
use std::f64::consts::PI;

mod piece;

/// オプションの頭の名前
pub const PREFIX: &str = "--orbit-";

/// `-n` も作風の枚数も無いときの図形の数
pub const DEFAULT_SHAPES: usize = 15000;

/// 動画のコマ毎秒（`movie` の出口と同じ）
const FPS: f64 = 30.0;

/// 裏返し始める角度を引く乱数の鍵（1 枚目・2 枚目で別）と、裏返す向きの鍵
const KEY_START: u64 = 0x6f72_6269_7401;
const KEY_WAY: u64 = 0x6f72_6269_7402;

/// オプションの表（GDR-ANIM-052・055 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "to", ty: Ty::Text(""), help: "真裏の絵（必ず書く。入力の縦横比に真ん中で切り抜き、同じ設定で描く）" },
    Spec { name: "to-n", ty: Ty::NumOr(1.0, 1.0e6, "入力と同じ"), help: "2 枚目の図形の数（-q の倍率はかからない）" },
    Spec { name: "to-shape", ty: Ty::Text(""), help: "2 枚目の図形の種類（--shape と同じ書き方。digit は使えない。空なら入力と同じ）" },
    Spec { name: "hold", ty: Ty::Num(0.0, 30.0, 1.5), help: "正面・真裏で止まる長さ（秒）" },
    Spec { name: "turn", ty: Ty::Num(0.5, 60.0, 5.5), help: "半周にかける長さ（秒）" },
    Spec { name: "way", ty: Ty::Choice(&["loop", "once"], "loop"), help: "1 周して頭につながる・真裏で終わる" },
    Spec { name: "dir", ty: Ty::Choice(&["right", "left"], "right"), help: "カメラが回り込む向き（right は絵の右側へ）" },
    Spec { name: "depth", ty: Ty::Num(0.1, 3.0, 1.125), help: "奥行き（絵の長い辺の倍数）" },
    Spec { name: "camera", ty: Ty::Num(1.0, 20.0, 2.75), help: "カメラの距離（絵の長い辺の倍数。depth より大きく。小さいほど遠近が強い）" },
    Spec { name: "pitch", ty: Ty::Num(0.0, 45.0, 10.0), help: "横を向く間に見下ろす角度（度）" },
    Spec { name: "big", ty: Ty::Num(0.005, 1.0, 0.0475), help: "横を向く間の図形の大きさの上限（絵の長い辺の倍数。1 で縮めない）" },
    Spec { name: "flip", ty: Ty::Nums(0.0, 180.0, "25,115,40"), help: "図形ごとに裏返し始める角度の幅（2 つ）と、裏返すのにかける角度（度）" },
    Spec { name: "ease", ty: Ty::Num(0.0, 1.0, 0.8), help: "出だしと止まりのゆるさ（0 で一定の速さ）" },
    Spec { name: "order", ty: Ty::Num(0.0, 6.0, 2.0), help: "重ねる順を、元の順から本当の奥行きの順へ移す遅さ（0 ですぐ移す。小さいと、回り始めと止まる直前に大きい図形の前後が入れ替わって色が跳ねる）" },
    Spec { name: "back", ty: Ty::Color("121214"), help: "まわりの色（2 枚目の地の色）" },
    Spec { name: "piece", ty: Ty::Choice(&["keep", "shard", "needle", "diamond"], "keep"), help: "横を向く間の部品の形（keep 元のまま・shard ふぞろいな三角の破片・needle 両端のとがった針・diamond ひし形。needle と diamond はとがり具合の既定だけが違う）。正面と真裏の絵は変わらない" },
    Spec { name: "piece-sharp", ty: Ty::NumOr(1.0, 60.0, "破片 2.6・針 11・ひし形 1.6"), help: "部品のとがり具合（長い向き ÷ 直角の向き。大きいほど細く鋭い。面積は変えない）" },
    Spec { name: "piece-size", ty: Ty::Num(0.1, 4.0, 1.0), help: "変えた形の大きさの倍率" },
    Spec { name: "piece-max", ty: Ty::Num(0.005, 1.0, 0.1), help: "変えた形の、中心から先までの長さの上限（絵の長い辺の倍数。超えたら形を保って縮める）" },
    Spec { name: "piece-rough", ty: Ty::Num(0.0, 1.0, 0.75), help: "破片のふぞろいさ（0 で全部が同じ三角。shard だけ）" },
    Spec { name: "piece-change", ty: Ty::Nums(0.0, 90.0, "3,20,28"), help: "図形ごとに変わり始める角度の幅（2 つ。正面・真裏から数えた度）と、変わるのにかける角度（度）" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 表から読んだ値（`to`・`to-n`・`to-shape` は入口が読む）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cfg {
    pub hold: f64,
    pub turn: f64,
    pub once: bool,
    pub left: bool,
    pub depth: f64,
    pub camera: f64,
    pub pitch: f64,
    pub big: f64,
    pub flip: [f64; 3],
    pub ease: f64,
    pub order: f64,
    pub back: [f64; 3],
    /// 横を向く間の形（None は元のまま）
    pub piece: Option<piece::Cfg>,
}

impl Cfg {
    /// 表の値を読み、組の数・順と、カメラが図形の中に入らないことを確かめる
    pub fn from(s: &Set) -> Result<Cfg, String> {
        let f = s.nums("flip");
        let Ok(flip) = <[f64; 3]>::try_from(f) else {
            return Err(format!("--orbit-flip は 3 つの角度をカンマで並べます（始める角度の幅 2 つ・かける角度。例 25,115,40）: {}", s.str("flip")));
        };
        if flip[0] > flip[1] {
            return Err(format!("--orbit-flip の 1 つ目は 2 つ目以下にします: {}", s.str("flip")));
        }
        if flip[1] + flip[2] > 180.0 {
            return Err(format!("--orbit-flip の 2 つ目と 3 つ目の和は 180 以下にします（真裏までに裏返し終わるように）: {}", s.str("flip")));
        }
        let (depth, camera) = (s.num("depth"), s.num("camera"));
        if camera <= depth {
            return Err(format!("--orbit-camera（{camera}）は --orbit-depth（{depth}）より大きくします（カメラが図形の中に入る）"));
        }
        Ok(Cfg { hold: s.num("hold"), turn: s.num("turn"), once: s.str("way") == "once", left: s.str("dir") == "left", depth, camera, pitch: s.num("pitch"), big: s.num("big"), flip, ease: s.num("ease"), order: s.num("order"), back: s.color("back"), piece: piece::Cfg::from(s)? })
    }
}

/// 1 コマの向き
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// 止まっている正面・真裏（その側の絵は計算を通さず元の値で描く）
    Front,
    Back,
    /// 途中（度。0 より大きく 360 より小さい。180 は除く）
    Turn(f64),
}

/// コマごとの向き。loop は最後の次が頭につながる。止まる長さが 0 でも、正面と真裏は 1 コマずつ通る
pub fn views(c: &Cfg) -> Vec<View> {
    let hold = ((c.hold * FPS).round() as usize).max(1);
    let turn = ((c.turn * FPS).round() as usize).max(1);
    let half = |from: f64| (1..turn).map(move |i| i as f64 / turn as f64).map(move |u| View::Turn(from + 180.0 * (u - c.ease * (2.0 * PI * u).sin() / (2.0 * PI))));
    let mut v = vec![View::Front; hold];
    v.extend(half(0.0));
    v.extend(std::iter::repeat_n(View::Back, hold));
    if !c.once {
        v.extend(half(180.0));
    }
    v
}

/// 奥行きに置いた図形 1 つ
struct Piece {
    /// 元の図形（置いた絵の座標のまま。止まっているときに描く）
    s: Shape,
    /// 中心（2 枚目は左右を裏返した位置）と奥行き。遠近の分を先に縮めてある
    x: f64,
    y: f64,
    z: f64,
    /// 先に縮めた倍率と、縮めた後の、中心からいちばん遠い点までの長さ
    q: f64,
    long: f64,
    /// 裏返し始める角度（度）・裏返しで半周足すか
    start: f64,
    half: bool,
    /// 横を向く間に変わる形（`--orbit-piece`）
    form: Option<piece::Morph>,
}

/// 奥行きに並べた 2 枚の絵。前の n_front 個が 1 枚目
pub struct Scene {
    v: Vec<Piece>,
    n_front: usize,
    w: f64,
    h: f64,
    long: f64,
    cfg: Cfg,
    alpha: f64,
}

/// 中心からいちばん遠い点まで
fn reach(g: &Geom) -> f64 {
    match g {
        Geom::Ellipse(e) => e.rx.max(e.ry),
        Geom::Rect(e) | Geom::Glyph { e, .. } => e.rx.hypot(e.ry),
        Geom::Tri(p) => {
            let c = centroid(p);
            p.iter().map(|q| (q.0 - c.0).hypot(q.1 - c.1)).fold(0.0, f64::max)
        }
    }
}

/// なめらかに 0 から 1 へ
fn smooth(t: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    u * u * u * (u * (6.0 * u - 15.0) + 10.0)
}

impl Scene {
    /// a は 1 枚目・b は 2 枚目の、置いた順の図形（どちらも w×h の評価の画素）
    pub fn new(a: &[Shape], b: &[Shape], w: usize, h: usize, alpha: f64, seed: u64, cfg: Cfg) -> Scene {
        let (wf, hf) = (w as f64, h as f64);
        let long = wf.max(hf);
        let mut v = Vec::with_capacity(a.len() + b.len());
        for (side, l) in [a, b].into_iter().enumerate() {
            let sg = if side == 0 { 1.0 } else { -1.0 };
            for (i, s) in l.iter().enumerate() {
                let z = (i + 1) as f64 / l.len() as f64 * cfg.depth * long / 2.0;
                let q = (cfg.camera * long - z) / (cfg.camera * long);
                let (cx, cy) = s.e.center();
                let r = |key: u64| rng::hash01(seed ^ key, i as u64, side as u64);
                let half = r(KEY_WAY) < 0.5;
                v.push(Piece {
                    s: *s,
                    x: sg * (cx - wf / 2.0) * q,
                    y: (cy - hf / 2.0) * q,
                    z: sg * z,
                    q,
                    long: reach(&s.e) * q,
                    start: cfg.flip[0] + (cfg.flip[1] - cfg.flip[0]) * r(KEY_START),
                    half,
                    form: cfg.piece.as_ref().map(|c| piece::Morph::new(&s.e, i, side == 0, half, seed, c)),
                });
            }
        }
        Scene { v, n_front: a.len(), w: wf, h: hf, long, cfg, alpha }
    }

    /// 1 コマを描く。cur は t の大きさの絵で、まわりの色で塗ってから描く。org は絵の左上の、画面での場所
    fn draw(&self, t: &Target, cur: &mut [f64], view: View, org: (f64, f64)) {
        for p in cur.as_chunks_mut::<3>().0 {
            p.copy_from_slice(&self.cfg.back);
        }
        // 回した角度の cos・sin と、正面から数えた角度（帰りは同じ道を戻る）
        let (co, si, th) = match view {
            View::Front => (1.0, 0.0, 0.0),
            View::Back => (-1.0, 0.0, 180.0),
            View::Turn(d) => {
                let r = d.to_radians();
                (r.cos(), if self.cfg.left { -r.sin() } else { r.sin() }, if d > 180.0 { 360.0 - d } else { d })
            }
        };
        let (sp, cp) = (self.cfg.pitch.to_radians() * si.abs()).sin_cos();
        let cam = self.cfg.camera * self.long;
        // 重ねる順: はじめに置いた大きい図形は、2 枚とも真ん中のほとんど同じ奥行きにある。本当の奥行きで並べると、少し回しただけで
        // 前後が入れ替わって色が跳ねる。順を決めるときだけ、横と縦の位置による奥行きの差を sin^order に比例して効かせ、入れ替わりを
        // 大きく回る間に散らす（正面・真裏では元の順・真横では本当の奥行きの順）
        let late = si.abs().powf(self.cfg.order);
        let mut o: Vec<(f64, usize)> = self.v.iter().enumerate().map(|(i, p)| (p.z * co * cp + late * (p.x * si * cp - p.y * sp), i)).collect();
        // 奥から順に（同じなら番号の順）
        o.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, i) in o {
            let p = &self.v[i];
            let front = i < self.n_front;
            let g = if view == View::Front && front || view == View::Back && !front {
                p.s.e.moved(org.0, org.1, 0.0)
            } else {
                let (x, z) = (p.x * co - p.z * si, p.x * si + p.z * co);
                // 見下ろす: 手前の物ほど下に、上にある物ほど近くに見える
                let (y, z) = (p.y * cp + z * sp, z * cp - p.y * sp);
                let k = cam / (cam - z);
                // 横を向く間だけ、大きい図形を縮める
                let f = 1.0 + ((self.cfg.big * self.long / p.long).min(1.0) - 1.0) * si * si;
                let u = smooth((th - p.start) / self.cfg.flip[2].max(1e-9));
                let at = (org.0 + self.w / 2.0 + x * k, org.1 + self.h / 2.0 + y * k);
                if let (Some(c), Some(form)) = (&self.cfg.piece, &p.form) {
                    let m = form.progress(th, c);
                    // 三角形は裏返し方が違う（`place` は鏡の位置へ動かし、こちらは回す）ので、裏返している間は変わる前でも辺で描く
                    if m > 0.0 || matches!(p.s.e, Geom::Tri(_)) && u > 0.0 && u < 1.0 {
                        // 長さの上限は、遠近（k）の前の長さで比べる
                        let ed = form.edges(at, p.q * k * f, th, m, u, c.max * self.long / (p.q * f));
                        t.apply_edges_alpha(cur, &ed, p.s.color, self.alpha);
                        continue;
                    }
                }
                place(p, front, at, p.q * k * f, u)
            };
            let c = p.s.color;
            t.cover(&g, |i, w| {
                for q in 0..3 {
                    cur[i + q] += self.alpha * w * (c[q] - cur[i + q]);
                }
            });
        }
    }
}

/// 図形を、中心 c・大きさ k 倍で置く。u は裏返しの進み（0 = 正面の向き・1 = 真裏の向き）
fn place(p: &Piece, front: bool, c: (f64, f64), k: f64, u: f64) -> Geom {
    // 正面から見た傾き。2 枚目は左右を裏返してある
    let e2 = |e: &Ellipse| {
        let d = if front { e.a } else { -e.a };
        let to = -d + if p.half { PI } else { 0.0 };
        Ellipse { x: c.0, y: c.1, rx: e.rx * k, ry: e.ry * k, a: d + (to - d) * u }
    };
    match &p.s.e {
        Geom::Ellipse(e) => Geom::Ellipse(e2(e)),
        Geom::Rect(e) => Geom::Rect(e2(e)),
        Geom::Glyph { e, d } => Geom::Glyph { e: e2(e), d: *d },
        Geom::Tri(v) => {
            // 三角形は回しても鏡の形にならないので、重心を通る縦の線について頂点を鏡の位置へ動かす
            let m = centroid(v);
            let sx = (1.0 - 2.0 * u) * if front { 1.0 } else { -1.0 };
            Geom::Tri(v.map(|(x, y)| (c.0 + (x - m.0) * sx * k, c.1 + (y - m.1) * k)))
        }
    }
}

fn target(w: usize, h: usize, alpha: f64) -> Target {
    Target { w, h, px: Vec::new(), mask: vec![true; w * h], params: Params { alpha, ..Params::default() }, palette: Vec::new(), digit: None }
}

/// 2 枚目だけを正面から見た絵（w×h の評価の画素。8 bit に丸める）。1 枚目を探すときの下地にして、裏の絵の透けを打ち消す
pub fn under(b: &[Shape], w: usize, h: usize, alpha: f64, seed: u64, cfg: Cfg) -> Vec<f64> {
    let mut cur = vec![0.0; w * h * 3];
    Scene::new(&[], b, w, h, alpha, seed, cfg).draw(&target(w, h, alpha), &mut cur, View::Front, (0.0, 0.0));
    cur.iter().map(|v| v.round().clamp(0.0, 255.0)).collect()
}

/// 動画を書く。比を指定した画面の余白は `back` の色で、絵の縁からはみ出した図形もそこに見える
pub fn write<S: Sink>(sc: &Scene, scr: &Screen, aspect: bool, fc: &FrameCfg, open: impl Open<S>) -> Result<S::Out, String> {
    let (w, h, org) = if aspect { (scr.fw, scr.fh, (scr.ox as f64, scr.oy as f64)) } else { (scr.w, scr.h, (0.0, 0.0)) };
    let t = target(w, h, sc.alpha);
    let vs = views(&sc.cfg);
    // 止まっているコマは 1 回描いて写す
    let still = |v: View| {
        let mut cur = vec![0.0; w * h * 3];
        sc.draw(&t, &mut cur, v, org);
        movie::frame(&cur, w, h).0
    };
    let (front, back) = std::thread::scope(|s| {
        let f = s.spawn(|| still(View::Front));
        let b = still(View::Back);
        (f.join().unwrap(), b)
    });
    let mut mov = open(scr.fw, scr.fh, vs.len()).map_err(|e| e.to_string())?;
    let per = (w * h * 27 + sc.v.len() * 32) as u64;
    let mut works: Vec<(Vec<f64>, Vec<u8>)> = (0..movie::frame_workers(fc, per, vs.len()).0).map(|_| (vec![0.0; w * h * 3], Vec::new())).collect();
    movie::push_frames(
        &mut mov,
        vs.len(),
        &mut works,
        |(cur, out), f| {
            match vs[f] {
                View::Front => out.clone_from(&front),
                View::Back => out.clone_from(&back),
                v => {
                    sc.draw(&t, cur, v, org);
                    *out = movie::frame(cur, w, h).0;
                }
            }
            Ok(())
        },
        |w| &w.1,
    )?;
    mov.finish().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(s: &str) -> Result<Cfg, String> {
        let mut d = defaults();
        let mut it = s.split_whitespace().map(String::from);
        while let Some(a) = it.next() {
            assert!(d.take(&a, &mut it)?);
        }
        Cfg::from(&d)
    }

    fn some(kind: usize, n: usize, w: f64, h: f64, key: u64) -> Vec<Shape> {
        let r = |i: usize, k: u64| rng::hash01(key, i as u64, k);
        (0..n)
            .map(|i| {
                let e = Ellipse { x: r(i, 0) * w, y: r(i, 1) * h, rx: 2.0 + r(i, 2) * 14.0, ry: 1.0 + r(i, 3) * 5.0, a: r(i, 4) * PI };
                let g = match kind {
                    0 => Geom::Ellipse(e),
                    1 => Geom::Rect(e),
                    _ => Geom::Tri([(e.x, e.y - e.rx), (e.x + e.rx, e.y + e.ry), (e.x - e.ry, e.y + e.ry)]),
                };
                Shape { e: g, color: [r(i, 5) * 255.0, r(i, 6) * 255.0, r(i, 7) * 255.0], delta: 0.0 }
            })
            .collect()
    }

    /// 図形を元のまま順に重ねた絵
    fn flat(l: &[Shape], base: &[f64], w: usize, h: usize) -> Vec<f64> {
        let mut cur = base.to_vec();
        let t = target(w, h, 0.5);
        l.iter().for_each(|s| t.apply(&mut cur, s));
        cur
    }

    fn far(a: &[f64], b: &[f64]) -> f64 {
        a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max)
    }

    fn mean(a: &[f64], b: &[f64]) -> f64 {
        a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() / a.len() as f64
    }

    #[test]
    fn checks_values() {
        assert!(cfg("").is_ok());
        let err = |s: &str, k: &str| {
            let e = cfg(s).unwrap_err();
            assert!(e.contains(k), "{s}: {e}");
        };
        err("--orbit-camera 1.1", "より大きく");
        err("--orbit-flip 25,115", "3 つ");
        err("--orbit-flip 90,20,40", "1 つ目は 2 つ目以下");
        err("--orbit-flip 25,150,40", "180 以下");
        err("--orbit-pitch 50", "0〜45");
        assert!(cfg("").unwrap().piece.is_none() && cfg("--orbit-piece shard --orbit-piece-rough 0").unwrap().piece.is_some());
        err("--orbit-piece star", "keep・shard・needle・diamond");
        err("--orbit-piece-sharp 5", "一緒に使います");
        err("--orbit-piece keep --orbit-piece-change 3,20,28", "一緒に使います");
        err("--orbit-piece needle --orbit-piece-rough 0.5", "--orbit-piece shard と一緒");
        err("--orbit-piece needle --orbit-piece-change 3,20", "3 つ");
        err("--orbit-piece needle --orbit-piece-change 30,20,10", "1 つ目は 2 つ目以下");
        err("--orbit-piece needle --orbit-piece-change 3,70,28", "90 以下");
    }

    #[test]
    fn views_go_around() {
        let c = cfg("--orbit-hold 0.1 --orbit-turn 1").unwrap();
        let v = views(&c);
        assert_eq!(v.len(), 3 + 29 + 3 + 29);
        assert_eq!((v[0], v[2], v[32], v[34]), (View::Front, View::Front, View::Back, View::Back));
        // 最後のコマは 360 度の 1 コマ手前（頭の 1 コマ目と同じだけ離れている）
        let (View::Turn(a), View::Turn(b)) = (v[3], v[63]) else { panic!() };
        assert!(a > 0.0 && (360.0 - b - a).abs() < 1e-9);
        let d: Vec<f64> = v.iter().filter_map(|v| if let View::Turn(d) = v { Some(*d) } else { None }).collect();
        assert!(d.windows(2).all(|w| w[0] < w[1]) && !d.contains(&180.0));
        let v = views(&cfg("--orbit-hold 0 --orbit-turn 1 --orbit-way once").unwrap());
        assert_eq!((v.len(), v[0], v[30]), (31, View::Front, View::Back));
        // ease 0 は一定の速さ
        let v = views(&cfg("--orbit-hold 0 --orbit-turn 1 --orbit-ease 0").unwrap());
        assert_eq!(v[15], View::Turn(90.0));
    }

    /// 正面は 1 枚目・真裏は 2 枚目に重なる（どの種類の図形でも。止まる直前の計算を通したコマでも）
    #[test]
    fn front_and_back_match_the_pictures() {
        let (w, h) = (96usize, 64usize);
        let c = cfg("").unwrap();
        let back = c.back;
        let bg: Vec<f64> = (0..w * h * 3).map(|i| back[i % 3]).collect();
        let t = target(w, h, 0.5);
        for kind in 0..3 {
            let (a, b) = (some(kind, 60, 96.0, 64.0, 1), some(kind, 50, 96.0, 64.0, 2));
            let draw = |a: &[Shape], b: &[Shape], v: View| {
                let mut cur = vec![0.0; w * h * 3];
                Scene::new(a, b, w, h, 0.5, 0, c).draw(&t, &mut cur, v, (0.0, 0.0));
                cur
            };
            let (fa, fb) = (flat(&a, &bg, w, h), flat(&b, &bg, w, h));
            assert!(far(&draw(&a, &[], View::Front), &fa) < 1e-9);
            assert!(far(&draw(&[], &b, View::Back), &fb) < 1e-9);
            // 計算を通しても同じ（遠近の分と先に縮めた分が打ち消し合い、裏返し終わっている）
            assert!(far(&draw(&a, &[], View::Turn(1e-7)), &fa) < 0.5, "{kind}");
            assert!(far(&draw(&[], &b, View::Turn(180.0 - 1e-7)), &fb) < 0.5, "{kind}");
            assert!(far(&draw(&[], &b, View::Turn(180.0 + 1e-7)), &fb) < 0.5, "{kind}");
            // 1 枚目の真裏は左右の裏返しで、奥にある分だけ小さい
            for s in &a[..10] {
                let one = draw(std::slice::from_ref(s), &[], View::Back);
                let k = (c.camera - c.depth / 2.0) / (c.camera + c.depth / 2.0);
                let (cx, cy) = s.e.center();
                let (x, y) = (48.0 - (cx - 48.0) * k, 32.0 + (cy - 32.0) * k);
                let j = (y as usize * w + x as usize) * 3;
                assert!((0..3).any(|q| (one[j + q] - back[q]).abs() > 1.0), "{kind} {cx} {cy}");
            }
            // 下地は 2 枚目だけを正面から見た絵で、8 bit に丸めてある
            let u = under(&b, w, h, 0.5, 0, c);
            assert!(u.iter().all(|v| v.fract() == 0.0) && far(&u, &draw(&[], &b, View::Front)) <= 0.5);
        }
    }

    /// 部品の形を変えても、正面と真裏（止まる直前の計算を通したコマも）は元のまま。真横では変わり、面積はほぼ同じ
    #[test]
    fn pieces_change_only_on_the_way() {
        let (w, h) = (96usize, 64usize);
        let t = target(w, h, 0.5);
        for kind in 0..3 {
            let (a, b) = (some(kind, 60, 96.0, 64.0, 1), some(kind, 50, 96.0, 64.0, 2));
            let draw = |o: &str, v: View| {
                let mut cur = vec![0.0; w * h * 3];
                Scene::new(&a, &b, w, h, 0.5, 0, cfg(o).unwrap()).draw(&t, &mut cur, v, (0.0, 0.0));
                cur
            };
            // 2 つ目は、変わる前に裏返しが進む組（三角形の描き方が替わる所で跳ねない）
            for (form, change, flip) in [("shard", "0,20,28", "25,115,40"), ("needle", "30,50,28", "0,115,40"), ("diamond", "0,0,90", "60,60,60")] {
                let base = format!("--orbit-flip {flip}");
                let o = format!("{base} --orbit-piece {form} --orbit-piece-change {change}");
                for v in [View::Front, View::Back] {
                    assert!(draw(&o, v) == draw(&base, v), "{kind} {form}");
                }
                for (d, v) in [(1e-7, View::Front), (180.0 - 1e-7, View::Back), (180.0 + 1e-7, View::Back), (360.0 - 1e-7, View::Front)] {
                    // 楕円は多角形にした分だけ縁が欠ける（0.1 画素まで）ので、平均で見る
                    let (x, y) = (draw(&o, View::Turn(d)), draw("", v));
                    assert!(mean(&x, &y) < 0.3 && (kind == 0 || far(&x, &y) < 1.0), "{kind} {form} {d}: {} {}", mean(&x, &y), far(&x, &y));
                }
                assert!(far(&draw(&o, View::Turn(90.0)), &draw(&base, View::Turn(90.0))) > 20.0, "{kind} {form}");
                // 角度を少しだけ動かしたとき、全部の角度で絵が跳ねない（帰りも）
                let mut d = 0.5;
                while d < 360.0 {
                    if d != 180.0 {
                        let a = draw(&o, View::Turn(d - 1e-6));
                        let b = draw(&o, View::Turn(d + 1e-6));
                        assert!(mean(&a, &b) < 0.05, "{kind} {form} {d}: {}", mean(&a, &b));
                    }
                    d += 0.5;
                }
            }
        }
    }

    /// はじめに置いた大きい図形の前後は、回り始めでは入れ替わらない（裏の絵の色が乗らない）
    #[test]
    fn keeps_the_order_near_the_stops() {
        let (w, h) = (96usize, 64usize);
        // 大きい 1 枚の後に、画面の外の小さい図形を並べて、大きい 1 枚の奥行きを真ん中に寄せる
        let l = |x: f64, c: f64| -> Vec<Shape> {
            let e = |x: f64, r: f64| Geom::Rect(Ellipse { x, y: 32.0, rx: r, ry: r, a: 0.0 });
            std::iter::once(Shape { e: e(x, 60.0), color: [c; 3], delta: 0.0 }).chain((0..400).map(|_| Shape { e: e(-500.0, 1.0), color: [0.0; 3], delta: 0.0 })).collect()
        };
        let see = |o: &str, deg: f64| {
            let mut cur = vec![0.0; w * h * 3];
            // 2 枚目の大きい 1 枚は、裏返した後に右へ寄る（右へ回ると手前に来る）
            Scene::new(&l(20.0, 255.0), &l(20.0, 0.0), w, h, 1.0, 0, cfg(o).unwrap()).draw(&target(w, h, 1.0), &mut cur, View::Turn(deg), (0.0, 0.0));
            cur[(32 * w + 48) * 3]
        };
        assert_eq!((see("", 3.0), see("--orbit-order 0", 3.0)), (255.0, 0.0));
        assert_eq!(see("", 60.0), 0.0);
    }

    /// 右へ回り込むと正面の手前にある物は左へ、左へ回り込むと右へ動く。横を向く間は大きい図形を縮める
    #[test]
    fn turns_both_ways_and_shrinks() {
        let (w, h) = (96usize, 64usize);
        let s = |r: f64| vec![Shape { e: Geom::Ellipse(Ellipse { x: 48.0, y: 32.0, rx: r, ry: r, a: 0.0 }), color: [255.0; 3], delta: 0.0 }];
        let see = |o: &str, r: f64| {
            let c = cfg(o).unwrap();
            let mut cur = vec![0.0; w * h * 3];
            Scene::new(&s(r), &[], w, h, 1.0, 0, c).draw(&target(w, h, 1.0), &mut cur, View::Turn(90.0), (0.0, 0.0));
            let on: Vec<usize> = (0..w * h).filter(|i| cur[i * 3] > 128.0).collect();
            let n = on.len().max(1) as f64;
            (on.iter().map(|i| (i % w) as f64).sum::<f64>() / n, on.iter().map(|i| (i / w) as f64).sum::<f64>() / n, on.len())
        };
        let (r, l) = (see("--orbit-depth 0.5", 6.0), see("--orbit-depth 0.5 --orbit-dir left", 6.0));
        assert!(r.0 < 30.0 && l.0 > 66.0, "{r:?} {l:?}");
        assert!(see("--orbit-depth 0.5 --orbit-big 1", 6.0).2 > r.2);
    }

    /// スレッドの数を変えても同じ動画
    #[test]
    fn same_movie_for_any_threads() {
        let (a, b) = (some(0, 40, 48.0, 32.0, 3), some(2, 40, 48.0, 32.0, 4));
        for o in ["", "--orbit-piece shard"] {
            let c = cfg(&format!("--orbit-hold 0.1 --orbit-turn 0.5 {o}")).unwrap();
            let run = |threads: usize, asp: Option<(usize, usize)>| {
                let scr = Screen::new(48, 32, asp);
                let sc = Scene::new(&a, &b, 48, 32, 0.5, 0, c);
                write(&sc, &scr, asp.is_some(), &FrameCfg { threads, memory: 1 << 30 }, movie::mem).unwrap()
            };
            assert!(run(1, None) == run(3, None));
            assert!(run(1, Some((1, 1))) == run(4, Some((1, 1))));
        }
    }
}
