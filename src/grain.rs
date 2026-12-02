//! 動画を図形で描き、図形の粒度を時刻で変える（GDR-ANIM-037）。各コマはその時刻の粒度 g(t) で描き上げた絵で、
//! 図形はコマをまたいで引き継ぐ（形を保ち色を合わせ直す・悪くなった図形を入れ替える。GDR-FIT-017）。
//! 粒度は「計画の何番目の図形まで」= round(g × N)。値は表から読む `--video-*`（部品クイズの形）。

use crate::fit::{self, Follow, FollowStats, Plan, Shape, Target};
use crate::opts::{Set, Spec, Ty};
use crate::platform::{VideoInfo, VideoReader};

/// オプションの頭の名前
pub const PREFIX: &str = "--video-";

/// オプションの表（GDR-ANIM-037 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "grain", ty: Ty::Text("0:0.005,80%:1"), help: "粒度の時刻の曲線（時刻:粒度 をカンマで。時刻は秒か書き出す長さの割合 80%。粒度 0〜1）" },
    Spec { name: "grain-curve", ty: Ty::Choice(&["linear", "ease", "log"], "log"), help: "点の間のつなぎ方（linear 粒度をまっすぐ・ease なめらかな S 字・log 図形の数の対数でまっすぐ）" },
    Spec { name: "grain-steps", ty: Ty::Num(0.0, 64.0, 0.0), help: "粒度を何段に区切るか（0 は区切らない）" },
    Spec { name: "start", ty: Ty::Num(0.0, 3600.0, 0.0), help: "動画のどの秒から使うか" },
    Spec { name: "len", ty: Ty::NumOr(0.5, 600.0, "終わりまで"), help: "使う長さ（秒）" },
    Spec { name: "size", ty: Ty::Num(240.0, 3840.0, 1280.0), help: "書き出す画面の長い辺（図形を描き直すので評価より大きくてもぼけない）" },
    Spec { name: "renew", ty: Ty::Num(0.0, 1.0, 0.5), help: "置いたときの良くなり方の何倍より悪くなったら入れ替えるか（0 は悪くしたときだけ）" },
    Spec { name: "renew-band", ty: Ty::Num(0.0, 1.0, 0.5), help: "入れ替え・探し直しをする、今の粒度の上の帯の幅" },
    Spec { name: "ground-hold", ty: Ty::Num(0.0, 1.0, 0.2), help: "パレットがあって下地がないとき、前のコマの地の色を保つ度合い（0 はコマごとにいちばん近い色・1 は最初のコマの色のまま。GDR-ANIM-038）" },
    Spec { name: "audio", ty: Ty::Choice(&["on", "off"], "on"), help: "動画の音を入れるか" },
    Spec { name: "volume", ty: Ty::Num(0.0, 2.0, 1.0), help: "音の大きさ" },
    Spec { name: "audio-fade-in", ty: Ty::Num(0.0, 10.0, 0.0), help: "音の頭のフェード（秒）" },
    Spec { name: "audio-fade-out", ty: Ty::Num(0.0, 10.0, 0.0), help: "音の終わりのフェード（秒）" },
];

/// 既定の値の表
pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// `--video` で `-n` も作風の数もないときの図形の数（normal。段階の倍率はかける。GDR-ANIM-037）
pub const DEFAULT_SHAPES: usize = 12000;
/// 動画の評価の大きさの既定（長い辺）
pub const DEFAULT_SIZE: f64 = 480.0;
/// 書き出しのコマの速さ
pub const FPS: f64 = 30.0;
/// 曲線の点の数の上限
const MAX_POINTS: usize = 64;

/// 曲線の時刻（秒か、書き出す長さの割合）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    Sec(f64),
    Pct(f64),
}

/// `--video-grain` を読む（時刻:粒度,…）
pub fn parse_points(text: &str) -> Result<Vec<(At, f64)>, String> {
    let bad = |p: &str| format!("--video-grain は 時刻:粒度 をカンマで並べます（時刻は秒か 80% の形・粒度は 0〜1）: {p}");
    let mut out = Vec::new();
    for p in text.split(',').map(str::trim) {
        let (a, g) = p.split_once(':').ok_or_else(|| bad(p))?;
        let a = a.trim();
        let at = match a.strip_suffix('%') {
            Some(v) => At::Pct(v.trim().parse::<f64>().ok().filter(|v| (0.0..=100.0).contains(v)).ok_or_else(|| bad(p))?),
            None => At::Sec(a.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).ok_or_else(|| bad(p))?),
        };
        let g: f64 = g.trim().parse().map_err(|_| bad(p))?;
        if !(0.0..=1.0).contains(&g) {
            return Err(format!("--video-grain の粒度は 0〜1 です: {p}"));
        }
        out.push((at, g));
    }
    if out.is_empty() || text.trim().is_empty() {
        return Err("--video-grain に点がありません".into());
    }
    if out.len() > MAX_POINTS {
        return Err(format!("--video-grain の点は {MAX_POINTS} までです"));
    }
    Ok(out)
}

/// つなぎ方
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Linear,
    Ease,
    Log,
}

/// 粒度の時刻の曲線（GDR-ANIM-037）
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// (秒, 粒度)。秒は小さい順
    pts: Vec<(f64, f64)>,
    kind: Kind,
    steps: usize,
    /// 計画の図形の数 N
    n: usize,
}

impl Curve {
    /// len は書き出す長さ（秒。割合の時刻を秒に直す）
    pub fn new(points: &[(At, f64)], len: f64, kind: Kind, steps: usize, n: usize) -> Result<Curve, String> {
        let pts: Vec<(f64, f64)> = points
            .iter()
            .map(|&(a, g)| {
                (
                    match a {
                        At::Sec(s) => s,
                        At::Pct(p) => len * p / 100.0,
                    },
                    g,
                )
            })
            .collect();
        if pts.windows(2).any(|w| !(w[0].0 < w[1].0)) {
            return Err("--video-grain の時刻は小さい順に並べます（同じ時刻も誤り。割合は秒に直して比べる）".into());
        }
        Ok(Curve { pts, kind, steps, n: n.max(1) })
    }

    /// 物差し（log は 1 + 図形の数 の対数・ほかは粒度）
    fn scale(&self, g: f64) -> f64 {
        if self.kind == Kind::Log { (1.0 + g * self.n as f64).ln() } else { g }
    }

    fn unscale(&self, v: f64) -> f64 {
        if self.kind == Kind::Log { ((v.exp() - 1.0) / self.n as f64).clamp(0.0, 1.0) } else { v.clamp(0.0, 1.0) }
    }

    /// 時刻 t（秒。書き出しの頭から）の粒度
    pub fn at(&self, t: f64) -> f64 {
        let p = &self.pts;
        let g = if t <= p[0].0 {
            p[0].1
        } else if t >= p[p.len() - 1].0 {
            p[p.len() - 1].1
        } else {
            let i = p.windows(2).position(|w| t < w[1].0).unwrap();
            let ((t0, g0), (t1, g1)) = (p[i], p[i + 1]);
            let x = (t - t0) / (t1 - t0);
            match self.kind {
                Kind::Linear => g0 + (g1 - g0) * x,
                Kind::Ease => g0 + (g1 - g0) * (3.0 * x * x - 2.0 * x * x * x),
                Kind::Log => self.unscale(self.scale(g0) + (self.scale(g1) - self.scale(g0)) * x),
            }
        };
        if self.steps == 0 {
            return g;
        }
        // 段: 書いた粒度の最小と最大の間を、物差しで K 等分し、いちばん近い段に丸める
        let lo = self.scale(p.iter().map(|q| q.1).fold(f64::INFINITY, f64::min));
        let hi = self.scale(p.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max));
        if hi <= lo {
            return g;
        }
        let k = self.steps as f64;
        let q = ((self.scale(g) - lo) / (hi - lo) * k).round() / k;
        self.unscale(lo + q * (hi - lo))
    }

    /// 粒度 g の図形の番号の上の端 n(g)
    pub fn upto(&self, g: f64) -> usize {
        (g * self.n as f64).round() as usize
    }
}

/// 動画のコマを、書き出しの時刻ごとに選んで読む（その時刻以前の最後のコマ。GDR-ANIM-036 と同じ）
pub struct Frames {
    r: VideoReader,
    g: crate::effect::video::Geom,
    /// 今のコマ（時刻と w×h の RGB）
    cur: Option<(f64, Vec<u8>)>,
    /// 先に読んだ次のコマ
    next: Option<(f64, Vec<u8>)>,
    done: bool,
}

impl Frames {
    /// start 秒から、向きを直して w×h に切り抜いて読む
    pub fn open(path: &str, info: &VideoInfo, start: f64, w: usize, h: usize) -> Result<Frames, String> {
        let g = crate::effect::video::Geom::new(info, w, h);
        let r = VideoReader::open(path, start, g.rw, g.rh)?;
        Ok(Frames { r, g, cur: None, next: None, done: false })
    }

    fn read(&mut self) -> Result<Option<(f64, Vec<u8>)>, String> {
        if self.done {
            return Ok(None);
        }
        let mut b = vec![0u8; self.g.rw * self.g.rh * 3];
        match self.r.next(&mut b)? {
            Some(t) => Ok(Some((t, self.g.fit(&b)))),
            None => {
                self.done = true;
                Ok(None)
            }
        }
    }

    /// 動画の時刻 t（秒。動画の頭から）のコマ。尽きたら最後のコマ
    pub fn at(&mut self, t: f64) -> Result<&[u8], String> {
        if self.cur.is_none() {
            self.cur = self.read()?;
            if self.cur.is_none() {
                return Err("動画にコマがありません".into());
            }
        }
        loop {
            if self.next.is_none() {
                self.next = self.read()?;
            }
            match &self.next {
                Some((tn, _)) if *tn <= t + 1e-6 => self.cur = self.next.take(),
                _ => break,
            }
        }
        Ok(&self.cur.as_ref().unwrap().1)
    }
}

/// コマの絵（8 ビット）を目標にし、地の色（平均）を返す
pub fn set_target(t: &mut Target, rgb: &[u8]) -> [f64; 3] {
    t.px.clear();
    t.px.extend(rgb.iter().map(|&v| v as f64));
    mean(&t.px)
}

/// 絵（RGB）の平均の色
pub fn mean(px: &[f64]) -> [f64; 3] {
    let n = (px.len() / 3).max(1) as f64;
    let mut avg = [0.0; 3];
    for c in px.as_chunks::<3>().0 {
        for k in 0..3 {
            avg[k] += c[k];
        }
    }
    avg.map(|v| v / n)
}

/// 地の色（GDR-ANIM-038）: 平均 → パレットがあればいちばん近い色 → 下地があればその色（1 枚の絵と同じ順）。
/// パレットがあって下地がないときは、前のコマの色 prev を保ち、平均から新しい色までの距離 <（1 − hold）× prev までの距離 のときだけ切り替える
pub fn ground(mean: [f64; 3], pal: &[[f64; 3]], base: Option<[f64; 3]>, prev: Option<[f64; 3]>, hold: f64) -> [f64; 3] {
    if let Some(b) = base {
        return b;
    }
    if pal.is_empty() {
        return mean;
    }
    let near = crate::palette::nearest(pal, &mean);
    let Some(p) = prev else { return near };
    let d = |c: [f64; 3]| (0..3).map(|k| (c[k] - mean[k]).powi(2)).sum::<f64>().sqrt();
    if d(near) < (1.0 - hold) * d(p) { near } else { p }
}

/// 1 コマを描く: 目標の絵・地の色から、粒度 upto で図形を引き継ぐ（GDR-FIT-017）
#[allow(clippy::too_many_arguments)]
pub fn step(t: &Target, fw: &mut Follow, plan: &Plan, f: usize, avg: [f64; 3], upto: usize, band: f64, renew: f64) -> (Vec<f64>, FollowStats) {
    let mut cur: Vec<f64> = (0..t.w * t.h * 3).map(|i| avg[i % 3]).collect();
    let band_lo = ((1.0 - band) * upto as f64).floor() as usize;
    let st = t.follow(fw, &mut cur, plan, fit::frame_seed(plan.seed, f), upto, band_lo, renew);
    (cur, st)
}

/// 図形を書き出しの大きさ（ow×oh。倍率 k）で描き直す
pub fn render(t: &Target, shapes: &[Shape], avg: [f64; 3], ow: usize, oh: usize, k: f64) -> Vec<f64> {
    let tt = Target { w: ow, h: oh, px: Vec::new(), mask: vec![true; ow * oh], params: t.params, palette: Vec::new(), digit: t.digit.clone() };
    let mut full: Vec<f64> = (0..ow * oh * 3).map(|i| avg[i % 3]).collect();
    for s in shapes {
        tt.apply(&mut full, &crate::effect::scaled(s, k));
    }
    full
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve(text: &str, len: f64, kind: Kind, steps: usize) -> Curve {
        Curve::new(&parse_points(text).unwrap(), len, kind, steps, 1000).unwrap()
    }

    #[test]
    fn ground_color() {
        let pal = [[0.0; 3], [255.0; 3]];
        // 下地が勝つ・パレットがなければ平均
        assert_eq!(ground([10.0; 3], &pal, Some([250.0; 3]), Some([0.0; 3]), 0.3), [250.0; 3]);
        assert_eq!(ground([10.0; 3], &[], None, Some([0.0; 3]), 0.3), [10.0; 3]);
        // 最初のコマはいちばん近い色
        assert_eq!(ground([140.0; 3], &pal, None, None, 0.3), [255.0; 3]);
        // 境を少しまたいだだけなら前の色のまま（h 0.3）・はっきり近くなれば切り替える
        assert_eq!(ground([135.0; 3], &pal, None, Some([0.0; 3]), 0.3), [0.0; 3]);
        assert_eq!(ground([200.0; 3], &pal, None, Some([0.0; 3]), 0.3), [255.0; 3]);
        // h 0 はコマごとにいちばん近い色・h 1 は前の色のまま
        assert_eq!(ground([135.0; 3], &pal, None, Some([0.0; 3]), 0.0), [255.0; 3]);
        assert_eq!(ground([255.0; 3], &pal, None, Some([0.0; 3]), 1.0), [0.0; 3]);
    }

    #[test]
    fn points_and_errors() {
        assert_eq!(parse_points("0:0.02,80%:1").unwrap(), vec![(At::Sec(0.0), 0.02), (At::Pct(80.0), 1.0)]);
        for bad in ["", "1", "a:0.5", "0:1.5", "0:-1", "120%:1", "0:0.5,x"] {
            assert!(parse_points(bad).is_err(), "{bad}");
        }
        let many = (0..65).map(|i| format!("{i}:0.5")).collect::<Vec<_>>().join(",");
        assert!(parse_points(&many).is_err());
        // 小さい順でない・同じ時刻（割合は秒に直して比べる）
        assert!(Curve::new(&parse_points("5:0,5:1").unwrap(), 10.0, Kind::Linear, 0, 10).is_err());
        assert!(Curve::new(&parse_points("6:0,50%:1").unwrap(), 10.0, Kind::Linear, 0, 10).is_err());
        assert!(Curve::new(&parse_points("4:0,50%:1").unwrap(), 10.0, Kind::Linear, 0, 10).is_ok());
    }

    #[test]
    fn curve_shapes() {
        let c = curve("2:0.2,50%:0.6", 10.0, Kind::Linear, 0);
        assert_eq!(c.at(0.0), 0.2);
        assert_eq!(c.at(9.0), 0.6);
        assert!((c.at(3.5) - 0.4).abs() < 1e-12);
        let e = curve("0:0,10:1", 10.0, Kind::Ease, 0);
        assert!((e.at(5.0) - 0.5).abs() < 1e-12);
        assert!(e.at(1.0) < 0.1);
        // log: 1 + 図形の数の対数でまっすぐ。0 も書ける
        let l = curve("0:0,10:1", 10.0, Kind::Log, 0);
        assert_eq!(l.at(0.0), 0.0);
        assert!((l.at(10.0) - 1.0).abs() < 1e-12);
        let mid = l.at(5.0);
        assert!(((1.0 + mid * 1000.0) - 1001f64.sqrt()).abs() < 1e-6);
        // 下がる・行って戻る
        let v = curve("0:1,5:0.1,10:1", 10.0, Kind::Linear, 0);
        assert!(v.at(5.0) < v.at(2.0) && v.at(5.0) < v.at(8.0));
    }

    #[test]
    fn steps_round_to_levels() {
        // 粒度のまま 4 段: 0.2〜1 を 4 等分（0.2・0.4・0.6・0.8・1）
        let c = curve("0:0.2,10:1", 10.0, Kind::Linear, 4);
        assert!((c.at(0.0) - 0.2).abs() < 1e-12);
        assert!((c.at(4.9) - 0.6).abs() < 1e-12);
        assert!((c.at(10.0) - 1.0).abs() < 1e-12);
        let mut seen: Vec<f64> = (0..=100).map(|i| c.at(i as f64 / 10.0)).collect();
        seen.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
        assert_eq!(seen.len(), 5);
        // log の段は対数の物差しで等分（頭の 0.02 が 0 に丸まらない）
        let l = curve("0:0.02,10:1", 10.0, Kind::Log, 8);
        assert!((l.at(0.0) - 0.02).abs() < 1e-9);
    }

    /// 1 枚の絵の頭 n 番までと、コマ 0 を引き継ぎで描いた絵が同じ・同じ絵を続けて渡すと図形が変わらない・粒度を下げると番号の大きい図形が消える
    #[test]
    fn follow_frames() {
        let (w, h) = (48, 36);
        let px: Vec<f64> = (0..w * h).flat_map(|i| {
            let (x, y) = ((i % w) as f64, (i / w) as f64);
            [128.0 + 100.0 * (x / 7.0).sin(), 128.0 + 90.0 * (y / 5.0).cos(), (x * y) % 255.0]
        }).collect();
        let t = Target { w, h, px, mask: vec![true; w * h], params: fit::Params::default(), palette: Vec::new(), digit: None };
        let n = 64;
        let plan = Plan { shapes: n, searches: 2, threads: 3, seed: 7, max_r0: 16.0, pow: 3.0, batch: 4 };
        let avg = {
            let mut a = [0.0; 3];
            for c in t.px.chunks_exact(3) {
                for k in 0..3 {
                    a[k] += c[k];
                }
            }
            a.map(|v| v / (w * h) as f64)
        };
        // 1 枚の絵
        let mut one: Vec<f64> = (0..w * h * 3).map(|i| avg[i % 3]).collect();
        let mut placed = Vec::new();
        t.run(&mut one, &plan, |_, s, _| {
            if let Some(s) = s {
                placed.push(*s);
            }
            Ok(())
        })
        .unwrap();
        // コマ 0
        let mut fw = Follow::default();
        let (c0, _) = step(&t, &mut fw, &plan, 0, avg, n, 0.5, 0.5);
        assert_eq!(c0, one);
        let shapes0: Vec<Shape> = fw.list.iter().map(|k| k.s).collect();
        assert_eq!(shapes0.len(), placed.len());
        // 同じ絵を続けて渡すと、置いてある図形の形と色は変わらない（空いた番号に足されることはある）
        let (_, st) = step(&t, &mut fw, &plan, 1, avg, n, 0.5, 0.5);
        assert_eq!(st.dropped, 0);
        let shapes1: Vec<Shape> = fw.list.iter().take(shapes0.len()).map(|k| k.s).collect();
        assert_eq!(shapes1.iter().map(|s| (s.e, s.color)).collect::<Vec<_>>(), shapes0.iter().map(|s| (s.e, s.color)).collect::<Vec<_>>());
        // 粒度を下げる
        let (_, st) = step(&t, &mut fw, &plan, 2, avg, 20, 0.5, 0.5);
        assert!(st.cut > 0);
        assert!(fw.list.iter().all(|k| k.n <= 20));
        // スレッドの数で変わらない
        let plan1 = Plan { threads: 1, ..plan };
        let mut a = Follow::default();
        let mut b = Follow::default();
        for (f, up) in [(0, 30), (1, 64), (2, 10), (3, 64)] {
            let (ca, _) = step(&t, &mut a, &plan, f, avg, up, 0.5, 0.5);
            let (cb, _) = step(&t, &mut b, &plan1, f, avg, up, 0.5, 0.5);
            assert_eq!(ca, cb);
        }
    }
}
