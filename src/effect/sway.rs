//! そよぐ（揺らす族。GDR-ANIM-027）: 指定の色の図形とその近くの図形が、風の場でそよぐループ。
//! 組ごとの範囲はいくつでも（どれかの中なら選ぶ）。描いた絵を長い辺 1280 で毎コマ描き直し、選んだ図形（と近くの図形）だけを動かす。式は試作（tmp/effects_proto/sway.rs）のまま。

use super::choose::{self, choose, Pick, Rule};
use super::{parse_colors, rnd, seed_of, sweep::moved, Fx, Opts, Region};
use crate::fit::{Shape, Target};
use crate::movie::Screen;
use std::f64::consts::TAU;

/// 地を塗る図形とみなす大きさ（画面の幅の割合）
const BIG: f64 = 0.035;

/// 色の組（`--effect-sway`）
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub cols: Vec<[f64; 3]>,
    pub tol: f64,
    pub amp: f64,
    pub speed: f64,
    pub near: f64,
    /// この組だけの範囲（多角形のファイル。`--region` と同じ形。いくつでも。どれかの中なら選ぶ）
    pub region: Vec<String>,
}

impl Group {
    /// 既定の値の組
    pub fn of(cols: Vec<[f64; 3]>) -> Group {
        Group { cols, tol: 48.0, amp: 1.0, speed: 1.0, near: 0.022, region: Vec::new() }
    }
}

/// 組を読む: `色,色,…[:tol=許す差][:amp=強さ][:speed=速さ][:near=近くの範囲][:region=ファイル]`
pub fn parse_group(s: &str) -> Result<Group, String> {
    let mut it = s.split(':');
    let mut g = Group::of(parse_colors(it.next().unwrap_or(""), "--effect-sway の組（色,色,…:キー=値）")?);
    for kv in it {
        let (k, v) = kv.split_once('=').ok_or(format!("--effect-sway の組の値は キー=値 です: {kv}"))?;
        if k.trim() == "region" {
            // region=a.txt+b.txt か、region= を繰り返す
            g.region.extend(v.split('+').filter(|f| !f.is_empty()).map(str::to_string));
            continue;
        }
        let v: f64 = v.trim().parse().map_err(|_| format!("--effect-sway の {k} は数です: {v}"))?;
        let (slot, lo, hi) = match k.trim() {
            "tol" => (&mut g.tol, 0.0, 442.0),
            "amp" => (&mut g.amp, 0.0, 5.0),
            "speed" => (&mut g.speed, 0.1, 5.0),
            "near" => (&mut g.near, 0.0, 0.1),
            _ => return Err(format!("--effect-sway の組のキーは tol・amp・speed・near・region です: {k}")),
        };
        if !(lo..=hi).contains(&v) {
            return Err(format!("--effect-sway の {k} は {lo}〜{hi} です: {v}"));
        }
        *slot = v;
    }
    Ok(g)
}

struct Sh {
    s: Shape,
    /// 組（usize::MAX なら動かさない）と重み
    g: usize,
    wt: f64,
    ph: f64,
    j: f64,
    amp: f64,
}

pub struct Sway {
    t: Target,
    shapes: Vec<Sh>,
    canvas: Vec<f64>,
    alpha: f64,
    scr: Screen,
    groups: Vec<Group>,
    cycles: Vec<f64>,
    counts: Vec<[usize; 2]>,
    picks: Vec<Pick>,
    total: f64,
    /// 揺れの幅・風の波の数（画素あたり）・風に沿う向き
    a0: f64,
    kx: f64,
    dir: (f64, f64),
    amount: f64,
    /// 突風の回数（ループの長さの中。試作の 12 秒で 2 回・5 回を秒あたりに）と、長さの基準の 1280 に対する倍率
    gusts: (f64, f64),
    u: f64,
    /// 回数を丸めない（層の動画。ループでない。GDR-ANIM-058）
    free: bool,
}

impl Sway {
    /// shapes は描く大きさ（iw×ih）の図形（描いた順）。base はキャンバスの地。region は画面の座標で選ぶ範囲（None なら全部）、
    /// regions は組ごとの範囲（組と同じ数。None ならその組は全部）
    pub fn new(t0: &Target, shapes: &[Shape], base: [f64; 3], scr: Screen, groups: Vec<Group>, region: Option<&Region>, regions: &[Option<Region>], o: &Opts) -> Sway {
        let (w, h) = (scr.w, scr.h);
        // 長さの基準は絵の長い辺（試作は 1280 幅の横長の絵の幅。GDR-ANIM-027）
        let wf = w.max(h) as f64;
        let canvas: Vec<f64> = (0..w * h * 3).map(|i| base[i % 3]).collect();
        let t = Target { w, h, px: Vec::new(), mask: vec![true; w * h], params: t0.params, palette: Vec::new(), digit: t0.digit.clone() };
        let big = BIG * wf;
        let (ox, oy) = (scr.ox as f64, scr.oy as f64);
        let rules: Vec<Rule> = groups.iter().map(|g| Rule { cols: g.cols.clone(), tol: g.tol, soft: 0.0, near: g.near }).collect();
        let picks = choose(shapes, &rules, |_| big, wf, |x, y| region.is_none_or(|r| r.inside(x + ox, y + oy)), |gi, x, y| regions.get(gi).and_then(|r| r.as_ref()).is_none_or(|r| r.inside(x + ox, y + oy)));
        let out: Vec<Sh> = shapes
            .iter()
            .zip(&picks)
            .enumerate()
            .map(|(i, (s, p))| {
                let c = seed_of(s);
                // 小さい図形（花びらの先・葉の先）ほどよく揺れる
                let amp = (0.55 + 0.45 * (1.0 - (c.size / (0.02 * wf)).min(1.0))) * (0.85 + 0.3 * rnd(o.seed, i as u64, 501));
                Sh { s: *s, g: if p.moves() { p.g } else { usize::MAX }, wt: p.wt, ph: rnd(o.seed, i as u64, 502) * TAU, j: rnd(o.seed, i as u64, 503), amp }
            })
            .collect();
        let counts = choose::counts(&picks, groups.len()).iter().map(|c| [c[0], c[2]]).collect();
        let total = o.frames().1;
        // 速さ: 長さの中の揺れの回数を整数に丸める（ループのため。速さ 1 は 12 秒で 8 回）
        let cycles = groups.iter().map(|g| (8.0 * g.speed * total / 12.0).round().max(1.0)).collect();
        let th = o.wind.to_radians();
        let gusts = ((2.0 * total / 12.0).round().max(1.0), (5.0 * total / 12.0).round().max(1.0));
        Sway { alpha: t.params.alpha, t, shapes: out, canvas, scr, groups, cycles, counts, picks, total, a0: 0.009 * wf, kx: TAU / (0.55 * wf), dir: (th.cos(), -th.sin()), amount: o.amount, gusts, u: wf / 1280.0, free: false }
    }

    /// 地を、描き始めの絵（描く大きさ。下地の絵を含む）にする（層の動画。描き終えた絵と同じ絵から動き出す。GDR-ANIM-058）
    pub fn on(mut self, start: &[f64]) -> Sway {
        if start.len() == self.canvas.len() {
            self.canvas = start.to_vec();
        }
        self
    }

    /// 回数を丸めない形にする（層の動画。ループでない流し方で、1 回の秒を長さによらず指定どおりに。GDR-ANIM-058）
    pub fn unrounded(mut self) -> Sway {
        let total = self.total;
        self.cycles = self.groups.iter().map(|g| 8.0 * g.speed * total / 12.0).collect();
        self.gusts = (2.0 * total / 12.0, 5.0 * total / 12.0);
        self.free = true;
        self
    }

    /// 時刻 t の絵（描く大きさ）
    fn picture(&self, t: f64) -> Vec<f64> {
        self.picture_k(t, 1.0)
    }

    /// 時刻 t・強さ k（動きの幅の倍率。0〜1）の絵
    pub fn picture_k(&self, t: f64, k: f64) -> Vec<f64> {
        let tau = TAU / self.total;
        // 風の強さ（全体で共通）: 試作の 12 秒で 2 回・5 回の突風を秒あたりにして整数回に丸める
        let gust = 0.45 + 0.35 * (0.5 + 0.5 * (tau * self.gusts.0 * t - 1.2).sin()).powi(2) + 0.2 * (0.5 + 0.5 * (tau * self.gusts.1 * t).sin());
        // 風に沿う向き f と、横切る向き n（試作は f = 左・n = 下）
        let (f, n) = (self.dir, (self.dir.1, -self.dir.0));
        let mut cur = self.canvas.clone();
        for s in &self.shapes {
            if s.wt <= 0.0 {
                self.t.apply_alpha(&mut cur, &s.s, self.alpha);
                continue;
            }
            let gr = &self.groups[s.g];
            let cyc = self.cycles[s.g];
            let c = seed_of(&s.s);
            let amp = gr.amp * self.amount * k;
            // 風の波が風上から渡る（近くの図形は一緒に動くので、形を保ったまま揺れる）
            let along = -(c.x * f.0 + c.y * f.1);
            let ph = tau * cyc * t + self.kx * along + 0.004 / self.u * (c.x * n.0 + c.y * n.1);
            let g = gust * s.amp * self.a0 * amp * s.wt;
            let flutter = if self.free { cyc * 1.6 } else { (cyc * 1.6).round().max(1.0) };
            // 試作の dx（左が負）を風に沿う向きの長さに、dy を横切る向きの長さにする
            let dxp = -0.8 * g + g * (0.75 * ph.sin() + 0.25 * (2.0 * ph + s.ph).sin()) + 0.15 * self.a0 * amp * s.wt * (tau * flutter * t + s.ph).sin() * s.j;
            let dyp = 0.3 * g * (ph + 1.3).sin().abs() - 0.1 * g;
            let a = -dxp;
            let (dx, dy) = (f.0 * a + n.0 * dyp, f.1 * a + n.1 * dyp);
            let rot = (7.0 * amp * gust * s.wt * (ph + s.ph * 0.2).sin()).to_radians();
            self.t.apply_alpha(&mut cur, &moved(&s.s, dx, dy, 1.0, rot), self.alpha);
        }
        cur
    }

    /// 図形ごとの選び方（`--effect-pick`。GDR-ANIM-048）
    pub fn picks(&self) -> &[Pick] {
        &self.picks
    }

    /// そよぐ図形の数（組ごと）
    pub fn chosen(&self) -> Vec<usize> {
        self.counts.iter().map(|c| c[0]).collect()
    }

    /// 組ごとの知らせ
    pub fn groups_note(&self) -> Vec<String> {
        self.groups
            .iter()
            .enumerate()
            .map(|(i, g)| format!("組 {}: 色 {}・そよぐ図形 {}・近くの図形 {}・強さ {}・速さ {}（{:.1} 秒で {} 回）", i + 1, g.cols.len(), self.counts[i][0], self.counts[i][1], g.amp, g.speed, self.total, super::times(self.cycles[i])))
            .collect()
    }
}

impl Fx for Sway {
    fn draw(&self, buf: &mut [u8], t: f64) {
        buf.copy_from_slice(&self.scr.render(&self.picture(t)));
    }
    fn note(&self) -> String {
        format!("図形 {}・組 {}", self.shapes.len(), self.groups.len())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::sh;
    use super::*;
    use crate::fit::Params;

    #[test]
    fn groups_parse() {
        let g = parse_group("d8665e,c85a55:tol=55:speed=0.75").unwrap();
        assert_eq!((g.cols.len(), g.tol, g.amp, g.speed, g.near), (2, 55.0, 1.0, 0.75, 0.022));
        assert_eq!(Group::of(vec![]).tol, 48.0);
        assert!(parse_group("d8665e:fast=1").is_err());
        assert!(parse_group("d8665e:speed=9").is_err());
        assert!(parse_group("zz:amp=1").is_err());
        assert_eq!(parse_group("d8665e:region=a.txt+b.txt:amp=2:region=c.txt").unwrap().region, vec!["a.txt", "b.txt", "c.txt"]);
    }

    #[test]
    fn sways_and_loops() {
        let (w, h) = (120, 80);
        let t = Target { w, h, px: Vec::new(), mask: vec![true; w * h], params: Params::default(), palette: Vec::new(), digit: None };
        let red = [216.0, 102.0, 94.0];
        let mut shapes = vec![sh(60.0, 40.0, 30.0, [100.0, 150.0, 140.0])];
        shapes.extend((0..6).map(|i| sh(20.0 + i as f64 * 15.0, 40.0, 2.0, if i % 2 == 0 { red } else { [240.0, 230.0, 210.0] })));
        let scr = Screen::new(w, h, None);
        for len in [10.0, 23.4] {
            let o = Opts { len, ..Opts::default() };
            let sw = Sway::new(&t, &shapes, [30.0; 3], scr, vec![Group::of(vec![red])], None, &[None], &o);
            // 赤い図形は選ばれ、大きな地の図形は動かない。近くのクリームの図形も一緒に動く
            assert_eq!(sw.counts[0][0], 3);
            assert!(sw.shapes[0].wt == 0.0);
            let (n, _) = o.frames();
            let fr = |f: usize| {
                let mut b = vec![0u8; scr.fw * scr.fh * 3];
                sw.draw(&mut b, f as f64 / 30.0);
                b
            };
            assert!(fr(0) == fr(n), "len {len}");
            // 組の範囲: 左半分だけ（赤い図形は x = 20・50 の 2 つ）
            let pl = super::super::Place { ox: 0.0, oy: 0.0, scale: 1.0, fw: scr.fw, fh: scr.fh, iw: w, ih: h };
            let left = Region::new(&pl, |x, _| x < 60.0);
            let sl = Sway::new(&t, &shapes, [30.0; 3], scr, vec![Group::of(vec![red])], None, &[Some(left)], &o);
            assert_eq!(sl.counts[0][0], 2);
            assert!(fr(0) != fr(n / 3));
        }
    }

    /// 層の動画（GDR-ANIM-058）: 回数を丸めず、強さ 0 は動かさずに描いた絵（地は描き始めの絵）
    #[test]
    fn unrounded_and_still_at_zero() {
        let (w, h) = (120, 80);
        let t = Target { w, h, px: Vec::new(), mask: vec![true; w * h], params: Params::default(), palette: Vec::new(), digit: None };
        let red = [216.0, 102.0, 94.0];
        let shapes: Vec<Shape> = (0..6).map(|i| sh(20.0 + i as f64 * 15.0, 40.0, 2.0, red)).collect();
        let scr = Screen::new(w, h, None);
        let o = Opts { len: 7.3, ..Opts::default() };
        let start: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
        let sw = Sway::new(&t, &shapes, [30.0; 3], scr, vec![Group::of(vec![red])], None, &[None], &o).unrounded().on(&start);
        assert!((sw.cycles[0] - 8.0 * 7.3 / 12.0).abs() < 1e-12);
        let mut still = start.clone();
        for s in &shapes {
            t.apply_alpha(&mut still, s, t.params.alpha);
        }
        assert_eq!(sw.picture_k(2.0, 0.0), still);
        assert!(sw.picture_k(2.0, 1.0) != still);
    }
}
