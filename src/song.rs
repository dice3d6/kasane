//! 曲が描く絵 `--song`（GDR-ANIM-053）: 曲の音の立ち上がりに合わせて図形が現れ、曲の終わりに絵が完成する動画。
//! 大きい図形を低い音・小さい図形を高い音に当てる。後から現れた図形も kasane が置いた順の段に入るので、終わりの絵は SVG と同じになる。
//! 音を聴く計算（`listen`・`plan`）は標本の列を受け取る純粋な関数で、ファイルは読まない（読むのは入口）。

use crate::fit::{Shape, Target};
use crate::geom::{Ellipse, Geom, centroid};
use crate::movie::{self, FrameCfg, Open, Screen, Sink};
use crate::opts::{Set, Spec, Ty};
use std::f64::consts::PI;

/// オプションの頭の名前
pub const PREFIX: &str = "--song-";

/// `-n` も作風の枚数も無いときの図形の数
pub const DEFAULT_SHAPES: usize = 10000;

/// 使う長さの上限（秒）
pub const MAX_LEN: f64 = 600.0;

/// 動画のコマ毎秒（`movie` の出口と同じ）
const FPS: f64 = 30.0;

/// 音の大きさを測る刻み（1 秒に 100 回 = 10 ミリ秒）と、立ち上がりを比べる直前の刻みの数（30 ミリ秒）
const HOPS: usize = 100;
const BEFORE: usize = 3;

/// 帯の名前
pub const BANDS: [&str; 3] = ["低音", "中音", "高音"];

/// オプションの表（GDR-ANIM-053 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "music", ty: Ty::Text(""), help: "曲（必ず書く。MP3・M4A・WAV・AIFF など OS が読める音。曲の条件は使う人の責任）" },
    Spec { name: "start", ty: Ty::Num(0.0, 1.0e6, 0.0), help: "曲のどこから使うか（秒）" },
    Spec { name: "len", ty: Ty::NumOr(1.0, MAX_LEN, "曲の終わりまで"), help: "使う長さ（秒）" },
    Spec { name: "split", ty: Ty::Nums(40.0, 16000.0, "160,2500"), help: "低い音・中くらいの音・高い音の境（Hz を 2 つ）" },
    Spec { name: "share", ty: Ty::Nums(0.0, 100.0, "4,30"), help: "低い音・中くらいの音に当てる図形（面積の大きい順の境の % を 2 つ。残りが高い音）" },
    Spec { name: "curve", ty: Ty::Num(0.3, 6.0, 2.2), help: "図形の現れ方の寄せ方（1 で音の量のまま。大きいほど後半に多く置く）" },
    Spec { name: "pop", ty: Ty::Nums(0.0, 5.0, "0.35,0.8,1.6"), help: "現れた瞬間の拡大（低い音・中くらいの音・高い音の図形）" },
    Spec { name: "pop-time", ty: Ty::Num(0.0, 2.0, 0.22), help: "現れてから元の大きさに戻るまで（秒）" },
    Spec { name: "pop-alpha", ty: Ty::Num(0.0, 1.0, 0.8), help: "現れた瞬間の濃さ（元の不透明度から 1 までの割合）" },
    Spec { name: "pulse", ty: Ty::Nums(0.0, 1.0, "0.05,0.12,0.22"), help: "鳴ったときに置いた図形がふくらむ量（低い音・中くらいの音・高い音の図形。0 でなし）" },
    Spec { name: "pulse-decay", ty: Ty::Num(0.0, 5.0, 0.1), help: "ふくらみが半分に戻るまで（秒）" },
    Spec { name: "onset", ty: Ty::Num(0.0, 1.0, 0.04), help: "これより小さい音の増え方は拾わない（帯のいちばん大きい音を 1 とする）" },
    Spec { name: "quiet", ty: Ty::Num(0.0, 100.0, 2.0), help: "静かな帯とみなす境（立ち上がりの合計の %。その帯の図形は全体の音で現れる。0 で使わない）" },
    Spec { name: "calm", ty: Ty::Num(0.0, 30.0, 0.8), help: "曲の終わりにふくらみを消していく長さ（秒）" },
    Spec { name: "tail", ty: Ty::Num(0.0, 30.0, 1.0), help: "曲の後に完成した絵を見せる長さ（秒。無音）" },
    Spec { name: "volume", ty: Ty::Num(0.0, 2.0, 1.0), help: "曲の音量" },
    Spec { name: "fade-in", ty: Ty::NumOr(0.0, 30.0, "0。途中から始めると 0.3"), help: "音のフェードイン（秒）" },
    Spec { name: "fade-out", ty: Ty::Num(0.0, 30.0, 0.8), help: "音のフェードアウト（秒。使う所の終わりで 0 になる）" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 表から読んだ値（曲と使う所・音量は入口が読む）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cfg {
    pub split: [f64; 2],
    pub share: [f64; 2],
    pub curve: f64,
    pub pop: [f64; 3],
    pub pop_time: f64,
    pub pop_alpha: f64,
    pub pulse: [f64; 3],
    pub decay: f64,
    pub onset: f64,
    pub quiet: f64,
    pub calm: f64,
    pub tail: f64,
}

impl Cfg {
    /// 表の値を読み、組の数と順を確かめる
    pub fn from(s: &Set) -> Result<Cfg, String> {
        fn list<const N: usize>(s: &Set, k: &str) -> Result<[f64; N], String> {
            <[f64; N]>::try_from(s.nums(k)).map_err(|v| format!("--song-{k} は {N} つの値をカンマで並べます（今は {} つ）: {}", v.len(), s.str(k)))
        }
        let (split, share) = (list::<2>(s, "split")?, list::<2>(s, "share")?);
        if split[0] >= split[1] {
            return Err(format!("--song-split の 1 つ目は 2 つ目より小さくします: {}", s.str("split")));
        }
        if share[0] > share[1] {
            return Err(format!("--song-share の 1 つ目は 2 つ目以下にします（大きい順の境なので）: {}", s.str("share")));
        }
        let (pop, pulse) = (list::<3>(s, "pop")?, list::<3>(s, "pulse")?);
        Ok(Cfg { split, share, curve: s.num("curve"), pop, pop_time: s.num("pop-time"), pop_alpha: s.num("pop-alpha"), pulse, decay: s.num("pulse-decay"), onset: s.num("onset"), quiet: s.num("quiet"), calm: s.num("calm"), tail: s.num("tail") })
    }
}

/// 曲の使う所（始まり・長さの秒）を決める。dur は曲の長さ
pub fn range(s: &Set, dur: f64) -> Result<(f64, f64), String> {
    let (st, len) = (s.num("start"), s.num("len"));
    if st >= dur {
        return Err(format!("--song-start {st} は曲の長さ {dur:.2} 秒より前にします"));
    }
    let rest = dur - st;
    if len.is_nan() {
        if rest > MAX_LEN {
            return Err(format!("曲の残りが {rest:.1} 秒あります。使えるのは {MAX_LEN} 秒までです（--song-len で使う長さを書いてください）"));
        }
        if rest < 1.0 {
            return Err(format!("曲の残りが {rest:.2} 秒しかありません。1 秒以上にします（--song-start を小さくしてください）"));
        }
        return Ok((st, rest));
    }
    // 長さは秒の表示を写して書くことが多いので、少しのはみ出しは曲の終わりに合わせる
    if len > rest + 0.05 {
        return Err(format!("--song-start {st} + --song-len {len} が曲の長さ {dur:.2} 秒を超えます（--song-len は {:.2} まで。書かなければ曲の終わりまで）", (rest * 100.0).floor() / 100.0));
    }
    Ok((st, len.min(rest)))
}

/// 帯ごとに聴いた音（10 ミリ秒ごと）
#[derive(Clone, Debug, PartialEq)]
pub struct Bands {
    /// 大きさ（帯のいちばん大きい所が 1）
    pub level: [Vec<f64>; 3],
    /// 立ち上がり（直前より増えた分）
    pub rise: [Vec<f64>; 3],
}

/// 曲を聴く: 左右の平均を、1 次の低域通過 2 段で低・中・高に分け、大きさと立ち上がりを測る
pub fn listen(pcm: &[f32], rate: u32, ch: usize, split: [f64; 2], onset: f64) -> Bands {
    let ch = ch.max(1);
    let n = pcm.len() / ch;
    let hops = (n * HOPS).div_ceil(rate as usize);
    let a = split.map(|f| 1.0 - (-2.0 * PI * f / rate as f64).exp());
    let mut y = [[0.0f64; 2]; 2];
    let mut sum = [vec![0.0f64; hops], vec![0.0; hops], vec![0.0; hops]];
    let mut cnt = vec![0.0f64; hops];
    for (i, fr) in pcm.chunks_exact(ch).enumerate() {
        let x = fr.iter().map(|&v| v as f64).sum::<f64>() / ch as f64;
        for (y, a) in y.iter_mut().zip(a) {
            y[0] += a * (x - y[0]);
            y[1] += a * (y[0] - y[1]);
        }
        let h = i * HOPS / rate as usize;
        for (s, v) in sum.iter_mut().zip([y[0][1], y[1][1] - y[0][1], x - y[1][1]]) {
            s[h] += v * v;
        }
        cnt[h] += 1.0;
    }
    let level = sum.map(|s| {
        let e: Vec<f64> = s.iter().zip(&cnt).map(|(s, c)| (s / c.max(1.0)).sqrt()).collect();
        let m = e.iter().copied().fold(0.0, f64::max);
        // 無音の帯は 0 のまま（ごく小さな揺れを 1 に引き伸ばさない）
        if m > 1e-6 { e.iter().map(|v| v / m).collect() } else { vec![0.0; hops] }
    });
    let rise = [0, 1, 2].map(|k| {
        let e: &Vec<f64> = &level[k];
        (0..hops).map(|h| (e[h] - (1..=BEFORE).map(|b| if h >= b { e[h - b] } else { 0.0 }).sum::<f64>() / BEFORE as f64 - onset).max(0.0)).collect()
    });
    Bands { level, rise }
}

/// 図形ごとの現れる時刻と、帯ごとのふくらみ
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// 図形（置いた順）の帯と現れる時刻（秒）
    pub band: Vec<usize>,
    pub at: Vec<f64>,
    /// 帯ごとの、ふくらみの元の大きさ（10 ミリ秒ごと）
    pub env: [Vec<f64>; 3],
    /// 静かなので全体の音を使った帯・音の立ち上がりが無く一様に置いたか
    pub quiet: [bool; 3],
    pub flat: bool,
    /// 使う長さ（秒）とコマの数
    pub len: f64,
    pub frames: usize,
}

/// 計画を作る。area は図形（置いた順）の面積
pub fn plan(b: &Bands, area: &[f64], len: f64, c: &Cfg) -> Plan {
    let n = area.len();
    let hops = b.level[0].len();
    // 帯: 面積の大きい順（同じなら置いた順）に割り当てる
    let mut ord: Vec<usize> = (0..n).collect();
    ord.sort_by(|&i, &j| area[j].total_cmp(&area[i]).then(i.cmp(&j)));
    let cut = c.share.map(|p| (n as f64 * p / 100.0).round() as usize);
    let mut band = vec![2; n];
    for (r, &i) in ord.iter().enumerate() {
        band[i] = if r < cut[0] { 0 } else if r < cut[1] { 1 } else { 2 };
    }
    // 静かな帯。はじめの 30 ミリ秒は曲の頭の鳴り始めなので、判定には数えない（鳴り続ける音を「頭で 1 回立ち上がった」と見ないため）
    let sums = [0, 1, 2].map(|k| b.rise[k].iter().skip(BEFORE).sum::<f64>());
    let all: f64 = sums.iter().sum();
    let flat = all < 1e-9;
    let quiet = sums.map(|s| !flat && c.quiet > 0.0 && s < all * c.quiet / 100.0);
    let mix: Vec<f64> = (0..hops).map(|h| b.rise[0][h] + b.rise[1][h] + b.rise[2][h]).collect();
    // 動画の終わりのコマまでに現れ終わるようにする
    let frames = (len * FPS - 1e-6).ceil() as usize + ((c.tail * FPS).round() as usize).max(1);
    let last = ((frames - 1) as f64 / FPS - c.pop_time).max(0.0);
    let mut at = vec![0.0; n];
    for k in 0..3 {
        let l: Vec<usize> = (0..n).filter(|&i| band[i] == k).collect();
        let m = l.len() as f64;
        let src = if quiet[k] { &mix } else { &b.rise[k] };
        let total: f64 = src.iter().sum();
        let (mut h, mut s) = (0, src.first().copied().unwrap_or(0.0));
        for (r, &i) in l.iter().enumerate() {
            let q = (r as f64 + 0.5) / m;
            let t = if flat || total < 1e-9 {
                q * len
            } else {
                while h + 1 < hops && (s / total).powf(c.curve) < q {
                    h += 1;
                    s += src[h];
                }
                h as f64 / HOPS as f64
            };
            at[i] = t.min(last);
        }
    }
    let keep = if c.decay > 0.0 { 0.5f64.powf(1.0 / (HOPS as f64 * c.decay)) } else { 0.0 };
    let env = [0, 1, 2].map(|k| {
        let mut g = 0.0f64;
        b.level[k].iter().map(|&v| { g = v.max(g * keep); g }).collect()
    });
    Plan { band, at, env, quiet, flat, len, frames }
}

/// 中心をそのままに f 倍する
fn grow(g: &Geom, f: f64) -> Geom {
    let k = |e: &Ellipse| Ellipse { rx: e.rx * f, ry: e.ry * f, ..*e };
    match g {
        Geom::Ellipse(e) => Geom::Ellipse(k(e)),
        Geom::Rect(e) => Geom::Rect(k(e)),
        Geom::Glyph { e, d } => Geom::Glyph { e: k(e), d: *d },
        Geom::Tri(p) => {
            let c = centroid(p);
            Geom::Tri(p.map(|(x, y)| (c.0 + (x - c.0) * f, c.1 + (y - c.1) * f)))
        }
    }
}

/// 図形の面積（帯の割り当てに使う）
pub fn area(g: &Geom) -> f64 {
    match g {
        Geom::Ellipse(e) => PI * e.rx * e.ry,
        Geom::Rect(e) | Geom::Glyph { e, .. } => 4.0 * e.rx * e.ry,
        Geom::Tri(p) => ((p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0)).abs() / 2.0,
    }
}

/// 時刻 at のコマを cur に描く。start は図形を置く前の絵
fn draw(t: &Target, start: &[f64], shapes: &[Shape], p: &Plan, c: &Cfg, at: f64, cur: &mut [f64]) {
    cur.copy_from_slice(start);
    // 使う所の終わりの calm 秒でふくらみを消す
    let out = if at >= p.len { 0.0 } else if c.calm > 0.0 { ((p.len - at) / c.calm).min(1.0) } else { 1.0 };
    let h = (at * HOPS as f64 + 1e-6) as usize;
    let pulse = [0, 1, 2].map(|k| 1.0 + c.pulse[k] * p.env[k].get(h).copied().unwrap_or(0.0) * out);
    let a = t.params.alpha;
    for (i, s) in shapes.iter().enumerate() {
        let age = at - p.at[i];
        if age < -1e-9 {
            continue;
        }
        let rest = if c.pop_time > 0.0 { (1.0 - age.max(0.0) / c.pop_time).max(0.0) } else { 0.0 };
        let k = p.band[i];
        let f = (1.0 + c.pop[k] * rest * rest) * pulse[k];
        let al = a + (1.0 - a) * c.pop_alpha * rest;
        let col = s.color;
        // 落ち着いた図形は元の値のまま重ねる（終わりの絵が SVG と同じになる）
        let g = if f == 1.0 { s.e } else { grow(&s.e, f) };
        t.cover(&g, |i, w| {
            for q in 0..3 {
                cur[i + q] += al * w * (col[q] - cur[i + q]);
            }
        });
    }
}

/// 動画を書く。t は探したときと同じ範囲・不透明度の画面、start は図形を置く前の絵
pub fn write<S: Sink>(t: &Target, start: &[f64], shapes: &[Shape], p: &Plan, c: &Cfg, scr: &Screen, fc: &FrameCfg, open: impl Open<S>) -> Result<S::Out, String> {
    // 全部が落ち着いた後のコマは 1 回描いて写す
    let done = p.at.iter().fold(p.len, |a, &b| a.max(b + c.pop_time)) + 1e-6;
    let mut cur = vec![0.0; start.len()];
    draw(t, start, shapes, p, c, done, &mut cur);
    let end = scr.render(&cur);
    let mut mov = open(scr.fw, scr.fh, p.frames).map_err(|e| e.to_string())?;
    let per = (start.len() * 8 + scr.fw * scr.fh * 3) as u64;
    let mut works: Vec<(Vec<f64>, Vec<u8>)> = (0..movie::frame_workers(fc, per, p.frames).0).map(|_| (vec![0.0; start.len()], Vec::new())).collect();
    movie::push_frames(
        &mut mov,
        p.frames,
        &mut works,
        |(cur, out), f| {
            let at = f as f64 / FPS;
            if at >= done || f + 1 == p.frames {
                out.clone_from(&end);
            } else {
                draw(t, start, shapes, p, c, at, cur);
                *out = scr.render(cur);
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
    use crate::fit::Params;

    fn cfg(s: &str) -> Result<Cfg, String> {
        let mut d = defaults();
        let mut it = s.split_whitespace().map(String::from);
        while let Some(a) = it.next() {
            assert!(d.take(&a, &mut it)?);
        }
        Cfg::from(&d)
    }

    const RATE: u32 = 8000;

    /// sec 秒の無音に、時刻 at から 0.15 秒の hz の音を足す
    fn tones(sec: f64, l: &[(f64, f64)]) -> Vec<f32> {
        let mut v = vec![0.0f32; (sec * RATE as f64) as usize * 2];
        for &(at, hz) in l {
            for i in 0..(0.15 * RATE as f64) as usize {
                let u = i as f64 / RATE as f64;
                let k = (at * RATE as f64) as usize + i;
                let x = (0.5 * (2.0 * PI * hz * u).sin() * (-u * 20.0).exp()) as f32;
                if k * 2 + 1 < v.len() {
                    v[k * 2] += x;
                    v[k * 2 + 1] += x;
                }
            }
        }
        v
    }

    #[test]
    fn checks_values() {
        assert!(cfg("").is_ok());
        let err = |s: &str, k: &str| {
            let e = cfg(s).unwrap_err();
            assert!(e.contains(k), "{s}: {e}");
        };
        err("--song-split 160", "2 つ");
        err("--song-split 2500,160", "より小さく");
        err("--song-share 40,30", "2 つ目以下");
        err("--song-pop 1,2", "3 つ");
        err("--song-pulse 0.1,0.2,0.3,0.4", "3 つ");
        let r = |s: &str, dur: f64| {
            let mut d = defaults();
            let mut it = s.split_whitespace().map(String::from);
            while let Some(a) = it.next() {
                d.take(&a, &mut it).unwrap();
            }
            range(&d, dur)
        };
        assert_eq!(r("", 20.0), Ok((0.0, 20.0)));
        assert_eq!(r("--song-start 5 --song-len 15.02", 20.0), Ok((5.0, 15.0)));
        assert!(r("--song-start 20", 20.0).unwrap_err().contains("より前"));
        assert!(r("--song-start 5 --song-len 16", 20.0).unwrap_err().contains("15.00 まで"));
        assert!(r("", 700.0).unwrap_err().contains("--song-len"));
        assert!(r("--song-len 60", 700.0).is_ok());
        assert!(r("--song-start 19.5", 20.0).unwrap_err().contains("--song-start"));
    }

    /// 鳴った時刻に、その帯の図形が現れる
    #[test]
    fn shapes_appear_at_the_onsets() {
        let c = cfg("--song-curve 1 --song-share 20,50").unwrap();
        // 低い音 1 秒・中くらいの音 2 秒・高い音 3 秒（どれも 1 回）
        let pcm = tones(4.0, &[(1.0, 60.0), (2.0, 600.0), (3.0, 3600.0)]);
        let b = listen(&pcm, RATE, 2, c.split, 0.2);
        let area: Vec<f64> = (0..10).map(|i| 100.0 - i as f64).collect();
        let p = plan(&b, &area, 4.0, &c);
        assert_eq!(p.band, [0, 0, 1, 1, 1, 2, 2, 2, 2, 2]);
        assert_eq!((p.quiet, p.flat, p.frames), ([false; 3], false, 150));
        // 帯の分け方はゆるやか（1 次を 2 段）なので隣の帯の音も少し拾うが、いちばん大きい立ち上がりは自分の帯の音
        for (k, want) in [1.0, 2.0, 3.0].into_iter().enumerate() {
            let h = (0..400).max_by(|&i, &j| b.rise[k][i].total_cmp(&b.rise[k][j])).unwrap() as f64 / 100.0;
            assert!(h >= want - 0.011 && h < want + 0.03, "{k}: {h}");
        }
        // 帯の真ん中の図形は、その帯の音で現れる
        for (i, want) in [(0, 1.0), (3, 2.0), (7, 3.0)] {
            assert!(p.at[i] >= want - 0.011 && p.at[i] < want + 0.06, "{i}: {} {want}", p.at[i]);
        }
        // 2 回の同じ音なら半分ずつ。curve を大きくすると後の音に寄る
        let pcm = tones(4.0, &[(1.0, 3600.0), (3.0, 3600.0)]);
        let b = listen(&pcm, RATE, 2, c.split, 0.2);
        let early = |c: &Cfg| plan(&b, &[1.0; 40], 4.0, c).at.iter().filter(|&&t| t < 2.0).count();
        assert_eq!(early(&cfg("--song-curve 1 --song-share 0,0").unwrap()), 20);
        assert_eq!(early(&cfg("--song-curve 2 --song-share 0,0").unwrap()), 10);
    }

    /// 立ち上がりの無い帯は全体の音を使い、全部に無ければ一様に置く
    #[test]
    fn quiet_bands_and_silence() {
        let c = cfg("--song-curve 1 --song-share 25,50").unwrap();
        let mut b = Bands { level: [vec![0.0; 400], vec![1.0; 400], vec![0.0; 400]], rise: [vec![0.0; 400], vec![0.0; 400], vec![0.0; 400]] };
        // 中くらいの音は鳴り続けている（頭の 30 ミリ秒だけ立ち上がる）・高い音は 2 秒に 1 回
        (b.rise[1][0], b.rise[1][1], b.rise[1][2]) = (0.96, 0.6, 0.3);
        b.rise[2][200] = 0.9;
        let p = plan(&b, &[1.0; 8], 4.0, &c);
        assert_eq!((p.quiet, p.flat), ([true, true, false], false));
        assert!(p.at[0] < 0.05 && p.at[1] >= 1.99, "{:?}", p.at);
        assert_eq!(p.at[4..], [2.0; 4]);
        // quiet 0 なら全体の音を使わない
        assert_eq!(plan(&b, &[1.0; 8], 4.0, &cfg("--song-quiet 0 --song-share 25,50").unwrap()).quiet, [false; 3]);
        // 無音・鳴り続ける音は一様に置く
        for pcm in [vec![0.0f32; 8 * RATE as usize], (0..8 * RATE as usize).map(|i| if i / 2 % 2 == 0 { 0.3 } else { -0.3 }).collect()] {
            let b = listen(&pcm, RATE, 2, c.split, c.onset);
            let p = plan(&b, &[1.0; 8], 4.0, &cfg("--song-share 0,0").unwrap());
            assert!(p.flat);
            assert_eq!((p.at[0], p.at[7]), (0.25, 3.75));
        }
    }

    fn scene() -> (Target, Vec<f64>, Vec<Shape>, Vec<f64>) {
        let (w, h) = (48usize, 32usize);
        let r = |i: usize, k: u64| crate::rng::hash01(5, i as u64, k);
        let shapes: Vec<Shape> = (0..40).map(|i| Shape { e: Geom::Ellipse(Ellipse { x: r(i, 0) * 48.0, y: r(i, 1) * 32.0, rx: 1.0 + r(i, 2) * 8.0, ry: 1.0 + r(i, 3) * 4.0, a: r(i, 4) }), color: [r(i, 5) * 255.0; 3], delta: 0.0 }).collect();
        // 描いてよいのは左の 40 列だけ
        let t = Target { w, h, px: Vec::new(), mask: (0..w * h).map(|i| i % w < 40).collect(), params: Params::default(), palette: Vec::new(), digit: None };
        let start: Vec<f64> = (0..w * h * 3).map(|i| (i % 97) as f64).collect();
        let mut full = start.clone();
        shapes.iter().for_each(|s| t.apply(&mut full, s));
        (t, start, shapes, full)
    }

    /// 終わりの絵は、置いた順に全部重ねた絵（SVG の絵）と同じ。現れる前は始めの絵のまま
    #[test]
    fn ends_with_the_picture() {
        let (t, start, shapes, full) = scene();
        let pcm = tones(2.0, &[(0.5, 60.0), (0.9, 600.0), (1.9, 3600.0)]);
        let area: Vec<f64> = shapes.iter().map(|s| area(&s.e)).collect();
        for o in ["", "--song-tail 0", "--song-tail 0 --song-calm 0 --song-pop-time 1"] {
            let c = cfg(o).unwrap();
            let p = plan(&listen(&pcm, RATE, 2, c.split, c.onset), &area, 2.0, &c);
            let mut cur = vec![0.0; start.len()];
            draw(&t, &start, &shapes, &p, &c, (p.frames - 1) as f64 / FPS, &mut cur);
            assert!(cur == full, "{o}");
            draw(&t, &start, &shapes, &p, &c, 0.0, &mut cur);
            assert!(cur == start, "{o}");
        }
    }

    /// 現れた瞬間は大きく濃く、鳴っている間はふくらむ
    #[test]
    fn pops_and_pulses() {
        let (mut t, _, _, _) = scene();
        t.mask.fill(true);
        let s = [Shape { e: Geom::Ellipse(Ellipse { x: 24.0, y: 16.0, rx: 6.0, ry: 6.0, a: 0.0 }), color: [255.0; 3], delta: 0.0 }];
        let c = cfg("--song-share 0,0").unwrap();
        let p = Plan { band: vec![2], at: vec![1.0], env: [vec![0.0; 400], vec![0.0; 400], (0..400).map(|h| if h == 200 { 1.0 } else { 0.0 }).collect()], quiet: [false; 3], flat: false, len: 4.0, frames: 150 };
        let see = |at: f64| {
            let mut cur = vec![0.0; 48 * 32 * 3];
            draw(&t, &vec![0.0; 48 * 32 * 3], &s, &p, &c, at, &mut cur);
            (cur.iter().filter(|v| **v > 1.0).count() / 3, cur[(16 * 48 + 24) * 3])
        };
        let (new, rest, ring) = (see(1.0), see(1.5), see(2.0));
        assert_eq!((see(0.9).0, rest.1), (0, 127.5));
        assert!(new.0 > rest.0 * 4 && (new.1 - 255.0 * 0.9).abs() < 1e-9 && ring.0 > rest.0 && ring.1 == 127.5, "{new:?} {rest:?} {ring:?}");
        assert_eq!(see(3.99).0, rest.0);
    }

    /// スレッドの数を変えても同じ動画
    #[test]
    fn same_movie_for_any_threads() {
        let (t, start, shapes, _) = scene();
        let pcm = tones(2.0, &[(0.2, 60.0), (0.9, 600.0), (1.5, 3600.0)]);
        let c = cfg("--song-tail 0.2").unwrap();
        let area: Vec<f64> = shapes.iter().map(|s| area(&s.e)).collect();
        let p = plan(&listen(&pcm, RATE, 2, c.split, c.onset), &area, 2.0, &c);
        let run = |threads: usize| write(&t, &start, &shapes, &p, &c, &Screen::new(48, 32, None), &FrameCfg { threads, memory: 1 << 30 }, movie::mem).unwrap();
        assert!(run(1) == run(3));
    }
}
