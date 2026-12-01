//! はまる音を図形から作る（GDR-IO-020）。叩いた膜の固有振動（モーダル合成）を、減衰する正弦波の和で作る。
//! 理論値: 円・長方形・正三角形の膜の振動の比と、同じ形での基音と大きさの関係（面積の平方根に反比例）。
//! 近似: 楕円の割り方（1 次の摂動）・正三角形でない三角形・基音を面積だけで決める事。写し方: 色・位置・響きの長さ。

use crate::opts::{Set, Spec, Ty};
use std::f64::consts::PI;

/// 円い膜の固有振動: ベッセル関数 Jₙ の零点 j_{n,k}（低い順）と n
pub const ZEROS: [(f64, u32); 8] = [(2.404826, 0), (3.831706, 1), (5.135622, 2), (5.520078, 0), (6.380162, 3), (7.015587, 1), (7.588342, 4), (8.417244, 2)];

/// 図形の形（音の比を決める物）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// 楕円（縦横比 ≥ 1）
    Ellipse(f64),
    /// 長方形（縦横比 ≥ 1）
    Rect(f64),
    /// 三角形（正三角形の膜の比で近似）
    Tri,
}

/// 振動の並び: (比・大きさの重み・振動の順番 i（1 から。割った 2 つは同じ i）)。小さい順・最初が 1。
/// 楕円は節の線が 1 本の振動（2・6 番目）だけを 1 ± 2 split (e − 1)/(e + 1) 倍の 2 つに割り、重みを半分ずつにする
pub fn ratios(form: Form, split: f64, modes: usize) -> Vec<(f64, f64, usize)> {
    let modes = modes.clamp(1, 8);
    let mut v: Vec<(f64, f64, usize)> = match form {
        Form::Ellipse(e) => {
            let d = 2.0 * split * (e - 1.0) / (e + 1.0);
            let mut v = Vec::new();
            for (i, &(z, n)) in ZEROS.iter().take(modes).enumerate() {
                let r = z / ZEROS[0].0;
                if n == 1 && d > 0.0 {
                    v.push((r * (1.0 - d), 0.5, i + 1));
                    v.push((r * (1.0 + d), 0.5, i + 1));
                } else {
                    v.push((r, 1.0, i + 1));
                }
            }
            v
        }
        Form::Rect(e) => {
            let mut all: Vec<f64> = (1..=8).flat_map(|m| (1..=8).map(move |n| ((m as f64 / e).powi(2) + (n as f64).powi(2)).sqrt())).collect();
            all.sort_by(|a, b| a.total_cmp(b));
            all.iter().take(modes).enumerate().map(|(i, &x)| (x, 1.0, i + 1)).collect()
        }
        Form::Tri => {
            let mut all: Vec<f64> = Vec::new();
            for m in 1..=8 {
                for n in 1..=8 {
                    let x = ((m * m + m * n + n * n) as f64 / 3.0).sqrt();
                    if !all.iter().any(|&y| (y - x).abs() < 1e-9) {
                        all.push(x);
                    }
                }
            }
            all.sort_by(|a, b| a.total_cmp(b));
            all.iter().take(modes).enumerate().map(|(i, &x)| (x, 1.0, i + 1)).collect()
        }
    };
    let first = match form {
        Form::Ellipse(_) => 1.0,
        _ => v[0].0,
    };
    v.iter_mut().for_each(|x| x.0 /= first);
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// 基音（Hz）: 面積 1% の図形の基音 × (1 ÷ 面積%)^指数（指数 0.5 が同じ形の膜の理論値）
pub fn fundamental(area_pct: f64, ref_freq: f64, size_exp: f64) -> f64 {
    ref_freq * (1.0 / area_pct.max(1e-9)).powf(size_exp)
}

/// 範囲の外をオクターブで折り返して中に入れる（hi ≥ 2 lo）
pub fn fold(mut f: f64, lo: f64, hi: f64) -> f64 {
    while f > hi {
        f /= 2.0;
    }
    while f < lo {
        f *= 2.0;
    }
    f
}

/// 音階（主音からの半音の数）
pub fn scale(name: &str) -> Option<&'static [i32]> {
    Some(match name {
        "major-penta" => &[0, 2, 4, 7, 9],
        "minor-penta" => &[0, 3, 5, 7, 10],
        "major" => &[0, 2, 4, 5, 7, 9, 11],
        "minor" => &[0, 2, 3, 5, 7, 8, 10],
        "chromatic" => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        _ => return None,
    })
}

/// 主音の名前 → 半音の番号（C = 0）
pub const KEYS: [&str; 17] = ["C", "C#", "Db", "D", "D#", "Eb", "E", "F", "F#", "Gb", "G", "G#", "Ab", "A", "A#", "Bb", "B"];
pub fn key(name: &str) -> Option<i32> {
    let mut c = name.chars();
    let base: i32 = match c.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let acc = match c.as_str() {
        "" => 0,
        "#" => 1,
        "b" => -1,
        _ => return None,
    };
    Some((base + acc).rem_euclid(12))
}

/// 周波数を、主音 k の音階 sc の、lo〜hi の中のいちばん近い音（12 平均律・A4 = 440 Hz。近さは対数・同じなら低いほう）に寄せる
pub fn snap(f: f64, sc: &[i32], k: i32, lo: f64, hi: f64) -> f64 {
    let m = 69.0 + 12.0 * (f / 440.0).log2();
    let hz = |n: i32| 440.0 * 2f64.powf((n - 69) as f64 / 12.0);
    let base = m.round() as i32;
    let mut best: Option<(f64, i32)> = None;
    for n in base - 24..=base + 24 {
        if !sc.contains(&(n - k).rem_euclid(12)) || hz(n) < lo - 1e-9 || hz(n) > hi + 1e-9 {
            continue;
        }
        let d = (n as f64 - m).abs();
        if best.is_none_or(|b| d < b.0 - 1e-12) {
            best = Some((d, n));
        }
    }
    best.map_or(f, |b| hz(b.1))
}

/// 色の明るさ（輝度 ÷ 255）と彩度（(最大 − 最小) ÷ 255）
pub fn lum_sat(c: [f64; 3]) -> (f64, f64) {
    let l = (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255.0;
    let mx = c[0].max(c[1]).max(c[2]);
    let mn = c[0].min(c[1]).min(c[2]);
    (l.clamp(0.0, 1.0), ((mx - mn) / 255.0).clamp(0.0, 1.0))
}

/// 音の作り方のオプション（GDR-IO-020）
pub const PREFIX: &str = "--parts-se-synth-";
pub const SPECS: &[Spec] = &[
    Spec { name: "ref-freq", ty: Ty::Num(20.0, 2000.0, 330.0), help: "面積 1% の図形の基音（Hz）" },
    Spec { name: "size-exp", ty: Ty::Num(0.0, 1.0, 0.5), help: "大きさが基音に効く強さ（0.5 が膜の理論値）" },
    Spec { name: "low", ty: Ty::Num(20.0, 2000.0, 110.0), help: "基音の下限（Hz。下は折り返す）" },
    Spec { name: "high", ty: Ty::Num(40.0, 8000.0, 660.0), help: "基音の上限（Hz。上は折り返す。low の 2 倍以上）" },
    Spec { name: "scale", ty: Ty::Choice(&["none", "major-penta", "minor-penta", "major", "minor", "chromatic"], "major-penta"), help: "基音を寄せる音階" },
    Spec { name: "key", ty: Ty::Choice(&KEYS, "C"), help: "音階の主音" },
    Spec { name: "modes", ty: Ty::Num(1.0, 8.0, 6.0), help: "重ねる固有振動の数" },
    Spec { name: "split", ty: Ty::Num(0.0, 0.5, 0.25), help: "楕円の細長さで振動を割る強さ（0.25 が 1 次の理論値）" },
    Spec { name: "aspect-max", ty: Ty::Num(1.0, 100.0, 4.0), help: "音に使う細長さの上限（1 で細長さを入れない）" },
    Spec { name: "bright", ty: Ty::Num(0.0, 2.0, 1.0), help: "色の明るさが音の明るさに効く強さ" },
    Spec { name: "sat", ty: Ty::Num(0.0, 2.0, 1.0), help: "色の彩度が響きの長さに効く強さ" },
    Spec { name: "decay", ty: Ty::Num(0.01, 3.0, 0.5), help: "面積 1% の図形の響きの長さ（秒。60 dB 下がるまで）" },
    Spec { name: "decay-size", ty: Ty::Num(0.0, 1.0, 0.3), help: "大きさが響きの長さに効く強さ" },
    Spec { name: "pan", ty: Ty::Num(0.0, 1.0, 0.7), help: "横の位置で左右に振る幅" },
    Spec { name: "click", ty: Ty::Text(""), help: "叩いた瞬間の接触音の大きさ（0〜1。数か land=値,big=値。既定 land 0・big 0.6）" },
    Spec { name: "damp", ty: Ty::Text(""), help: "響きの長さに掛ける倍率（0.1〜2。数か land=値,big=値。既定 land 1・big 0.3）" },
    Spec { name: "octave", ty: Ty::Text(""), help: "基音をオクターブで上げ下げ（−2〜2 の整数。数か land=値,big=値。既定 land 0・big 1）" },
];

/// land・big ごとの値: 空なら既定、数 1 つなら両方、`land=値,big=値` なら種類ごと
fn kind_vals(v: &str, def: [f64; 2], lo: f64, hi: f64, opt: &str) -> Result<[f64; 2], String> {
    let mut d = def;
    let v = v.trim();
    if v.is_empty() {
        return Ok(d);
    }
    let rng = |x: f64, s: &str| if (lo..=hi).contains(&x) { Ok(x) } else { Err(format!("{opt} の値は {lo}〜{hi} です: {s}")) };
    if let Ok(x) = v.parse::<f64>() {
        return Ok([rng(x, v)?; 2]);
    }
    for part in v.split(',') {
        let (k, x) = part.split_once('=').ok_or_else(|| format!("{opt} は 数 か land=値,big=値 です: {part}"))?;
        let i = match k.trim() {
            "land" => 0,
            "big" => 1,
            _ => return Err(format!("{opt} の種類は land・big です: {k}")),
        };
        d[i] = rng(x.trim().parse().map_err(|_| format!("{opt} の値が読めません: {part}"))?, part)?;
    }
    Ok(d)
}

/// 音の作り方の値（`--parts-se-synth-*`）
#[derive(Clone, Debug, PartialEq)]
pub struct SynthCfg {
    pub ref_freq: f64,
    pub size_exp: f64,
    pub low: f64,
    pub high: f64,
    /// 寄せる音階（None で寄せない）と主音
    pub scale: Option<&'static [i32]>,
    pub key: i32,
    pub modes: usize,
    pub split: f64,
    pub aspect_max: f64,
    pub bright: f64,
    pub sat: f64,
    pub decay: f64,
    pub decay_size: f64,
    pub pan: f64,
    /// land・big ごとの、接触音の大きさ・響きの倍率・オクターブ（[land, big]）
    pub click: [f64; 2],
    pub damp: [f64; 2],
    pub octave: [f64; 2],
}

impl SynthCfg {
    pub fn from(s: &Set) -> Result<SynthCfg, String> {
        let (low, high) = (s.num("low"), s.num("high"));
        if high < 2.0 * low {
            return Err(format!("--parts-se-synth-high（{high}）は --parts-se-synth-low（{low}）の 2 倍以上にします（1 オクターブより狭いと折り返して収まりません）"));
        }
        Ok(SynthCfg {
            ref_freq: s.num("ref-freq"),
            size_exp: s.num("size-exp"),
            low,
            high,
            scale: scale(s.str("scale")),
            key: key(s.str("key")).unwrap_or(0),
            modes: s.num("modes").round() as usize,
            split: s.num("split"),
            aspect_max: s.num("aspect-max"),
            bright: s.num("bright"),
            sat: s.num("sat"),
            decay: s.num("decay"),
            decay_size: s.num("decay-size"),
            pan: s.num("pan"),
            click: kind_vals(s.str("click"), [0.0, 0.6], 0.0, 1.0, "--parts-se-synth-click")?,
            damp: kind_vals(s.str("damp"), [1.0, 0.3], 0.1, 2.0, "--parts-se-synth-damp")?,
            octave: {
                let o = kind_vals(s.str("octave"), [0.0, 1.0], -2.0, 2.0, "--parts-se-synth-octave")?;
                if o.iter().any(|x| x.fract() != 0.0) {
                    return Err("--parts-se-synth-octave は整数です".into());
                }
                o
            },
        })
    }
}

/// 1 つの図形の音の材料
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tap {
    pub form: Form,
    /// 絵の面積に対する %（はみ出す分も含む。100 を超えてよい）
    pub area_pct: f64,
    pub color: [f64; 3],
    /// 中心の横の位置（絵の幅で割った物。0 左〜1 右に切る）
    pub x: f64,
}

/// 細長さに上限を掛けた形
fn capped(f: Form, c: &SynthCfg) -> Form {
    match f {
        Form::Ellipse(e) => Form::Ellipse(e.clamp(1.0, c.aspect_max)),
        Form::Rect(e) => Form::Rect(e.clamp(1.0, c.aspect_max)),
        Form::Tri => Form::Tri,
    }
}

/// 基音（範囲に折り返し、音階に寄せた後）と、折り返したか
pub fn pitch(t: &Tap, c: &SynthCfg) -> (f64, bool) {
    let f = fundamental(t.area_pct, c.ref_freq, c.size_exp);
    let g = fold(f, c.low, c.high);
    let folded = (g - f).abs() > 1e-9;
    (c.scale.map_or(g, |sc| snap(g, sc, c.key, c.low, c.high)), folded)
}

/// 響きの長さ T₁（秒。0.02〜3 に切る）
pub fn t60(t: &Tap, c: &SynthCfg) -> f64 {
    let (_, s) = lum_sat(t.color);
    (c.decay * t.area_pct.max(1e-9).powf(c.decay_size) * (0.6 + 0.8 * s * c.sat)).clamp(0.02, 3.0)
}

/// 図形 1 つの音を作る（ch の数ぶん交互の f32。振幅は 1 を超えない。音量は呼ぶ側で掛ける）。kind は 0 land・1 big
pub fn voice(t: &Tap, c: &SynthCfg, kind: usize, rate: u32, ch: usize) -> Vec<f32> {
    let r = ratios(capped(t.form, c), c.split, c.modes);
    let k = kind.min(1);
    let (f0, _) = pitch(t, c);
    let f0 = f0 * 2f64.powf(c.octave[k]);
    let click = c.click[k];
    let (l, _) = lum_sat(t.color);
    let p = (2.2 - 1.4 * l * c.bright).max(0.0);
    let nyq = rate as f64 / 2.0;
    // 鳴らす振動（標本化の半分より下）と大きさ（和を 1 にそろえる）
    let parts: Vec<(f64, f64)> = r.iter().filter(|x| f0 * x.0 < nyq).map(|&(ri, w, i)| (ri, w * (1.0 / i as f64).powf(p))).collect();
    let norm: f64 = parts.iter().map(|x| x.1).sum::<f64>().max(1e-12);
    let t1 = (t60(t, c) * c.damp[k]).clamp(0.02, 3.0);
    let n = ((t1 * rate as f64).round() as usize).max(1);
    let att = 0.002 * rate as f64;
    let x = t.x.clamp(0.0, 1.0);
    let th = (((x - 0.5) * 2.0 * c.pan).clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    let gains = if ch == 1 { vec![1.0] } else { vec![th.cos(), th.sin()] };
    let mut out = vec![0.0f32; n * ch];
    for (k, v) in out.chunks_mut(ch).enumerate() {
        let tt = k as f64 / rate as f64;
        let mut s = 0.0;
        for &(ri, a) in &parts {
            let ti = t1 / ri.max(1.0);
            s += a * (2.0 * PI * f0 * ri * tt).sin() * (-6.907_755 * tt / ti).exp();
        }
        s *= (k as f64 / att).min(1.0) / norm;
        // 叩いた瞬間の接触音: 短い雑音（決まった並び）を高い所に寄せ、1.5 ミリ秒で消す
        if click > 0.0 && tt < 0.012 {
            let nz = |j: usize| (((j as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33) % 2001) as f64 / 1000.0 - 1.0;
            s = s * (1.0 - 0.5 * click) + 0.5 * click * (nz(k) - nz(k.saturating_sub(1))) * 0.5 * (-tt / 0.0015).exp();
        } else {
            s *= 1.0 - 0.5 * click;
        }
        for (o, g) in v.iter_mut().zip(&gains) {
            *o = (s * g) as f32;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> SynthCfg {
        SynthCfg::from(&Set::new(PREFIX, SPECS)).unwrap()
    }

    /// ベッセル関数 Jₙ(x) = (1/π) ∫₀^π cos(nτ − x sin τ) dτ（台形で）
    fn bessel(n: u32, x: f64) -> f64 {
        let k = 4000;
        let h = PI / k as f64;
        let f = |t: f64| (n as f64 * t - x * t.sin()).cos();
        (f(0.0) / 2.0 + (1..k).map(|i| f(i as f64 * h)).sum::<f64>() + f(PI) / 2.0) * h / PI
    }

    #[test]
    fn theory() {
        // 円い膜: 定数が零点・低い順・比
        for &(z, n) in &ZEROS {
            assert!(bessel(n, z).abs() < 1e-5, "J{n}({z})");
        }
        assert!(ZEROS.windows(2).all(|w| w[0].0 < w[1].0));
        let c: Vec<f64> = ratios(Form::Ellipse(1.0), 0.25, 8).iter().map(|x| x.0).collect();
        for (a, b) in c.iter().zip([1.0, 1.5933, 2.1355, 2.2954, 2.6531, 2.9173, 3.1555, 3.5001]) {
            assert!((a - b).abs() < 1e-4, "{a} {b}");
        }
        // 楕円: 割るのは 2・6 番目だけ・重み半分・どの細長さでも正
        let e = ratios(Form::Ellipse(3.0), 0.25, 8);
        assert_eq!(e.len(), 10);
        assert_eq!(e.iter().filter(|x| x.1 == 0.5).map(|x| x.2).collect::<Vec<_>>().iter().filter(|&&i| i == 2 || i == 6).count(), 4);
        for asp in [1.0, 5.0, 20.0, 100.0] {
            assert!(ratios(Form::Ellipse(asp), 0.5, 8).iter().all(|x| x.0 > 0.0));
        }
        // 長方形: 正方形・e = 2・e = 5 で低い順の 8 つ
        let rr = |e: f64| ratios(Form::Rect(e), 0.0, 8).iter().map(|x| x.0).collect::<Vec<_>>();
        for (e, want) in [(1.0, [1.0, 1.581, 1.581, 2.0, 2.236, 2.236, 2.550, 2.550]), (2.0, [1.0, 1.265, 1.612, 1.844, 2.0, 2.0, 2.236, 2.408]), (5.0, [1.0, 1.056, 1.144, 1.256, 1.387, 1.532, 1.687, 1.850])] {
            for (a, b) in rr(e).iter().zip(want) {
                assert!((a - b).abs() < 2e-3, "e={e} {a} {b}");
            }
        }
        // 正三角形の膜の 8 つ
        let t: Vec<f64> = ratios(Form::Tri, 0.0, 8).iter().map(|x| x.0).collect();
        for (a, b) in t.iter().zip([1.0, 1.5275, 2.0, 2.0817, 2.5166, 2.6458, 3.0, 3.0551]) {
            assert!((a - b).abs() < 1e-3, "{a} {b}");
        }
        // 基音: 面積が 4 倍で半分・折り返し・寄せる先は範囲の中の音階の音
        assert!((fundamental(4.0, 330.0, 0.5) - 165.0).abs() < 1e-9);
        assert_eq!((fold(1760.0, 110.0, 660.0), fold(3000.0, 110.0, 660.0), fold(50.0, 110.0, 660.0)), (440.0, 375.0, 200.0));
        let mp = scale("major-penta").unwrap();
        assert!((snap(445.0, mp, 0, 110.0, 660.0) - 440.0).abs() < 1e-6);
        assert!(snap(655.0, mp, 0, 110.0, 660.0) <= 660.0);
        let pcs: Vec<i32> = (0..40).map(|k| 110.0 * 2f64.powf(k as f64 / 15.0)).map(|f| snap(f, mp, 0, 110.0, 660.0)).map(|f| (69.0 + 12.0 * (f / 440.0).log2()).round() as i32 % 12).collect();
        assert!(pcs.iter().all(|p| mp.contains(p)));
        assert!((snap(445.0, mp, key("G").unwrap(), 110.0, 880.0) - 440.0).abs() < 1e-6);
        assert_eq!((key("C#"), key("Db"), key("B"), key("H")), (Some(1), Some(1), Some(11), None));
        assert!(KEYS.iter().all(|k| key(k).is_some()));
        assert_eq!(lum_sat([255.0, 255.0, 255.0]), (1.0, 0.0));
        assert_eq!(lum_sat([2.0, 0.0, 0.0]).1, 2.0 / 255.0);
    }

    #[test]
    fn voices() {
        let c = cfg();
        let tap = |area, color, x| Tap { form: Form::Ellipse(1.0), area_pct: area, color, x };
        // 高さ: modes 1・48000 Hz で零交差がほぼ基音
        let mut c1 = c.clone();
        c1.modes = 1;
        c1.decay = 3.0;
        let tp = tap(1.0, [40.0; 3], 0.5);
        let v = voice(&tp, &c1, 0, 48000, 1);
        let f0 = pitch(&tp, &c1).0;
        let zc = v[..24000.min(v.len())].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64 * 48000.0 / 24000.0_f64.min(v.len() as f64);
        assert!((zc - f0).abs() < 3.0, "{zc} {f0}");
        // 彩度で長く・大きいほど低い（折り返す前）・T₁ の上限と下限
        assert!(voice(&tap(1.0, [255.0, 0.0, 0.0], 0.5), &c, 0, 48000, 1).len() > voice(&tap(1.0, [128.0; 3], 0.5), &c, 0, 48000, 1).len());
        assert!(fundamental(4.0, 330.0, 0.5) < fundamental(0.25, 330.0, 0.5));
        assert_eq!(t60(&tap(0.001, [128.0; 3], 0.5), &c), 0.02f64.max(t60(&tap(0.001, [128.0; 3], 0.5), &c)));
        let mut cx = c.clone();
        cx.decay = 3.0;
        cx.decay_size = 1.0;
        assert_eq!(t60(&tap(154.0, [255.0, 0.0, 0.0], 0.5), &cx), 3.0);
        // 振幅は 1 を超えない（明るい色・暗い色）・モノラル・中心が絵の外
        for col in [[255.0; 3], [0.0; 3], [255.0, 0.0, 0.0]] {
            assert!(voice(&tap(0.02, col, 0.5), &c, 0, 48000, 2).iter().all(|x| x.abs() <= 1.0));
        }
        assert!(!voice(&tap(0.02, [90.0; 3], -0.3), &c, 0, 48000, 1).is_empty());
        // 左右: 左の図形は左が大きい
        let l = voice(&tap(1.0, [128.0; 3], 0.0), &c, 0, 48000, 2);
        let en = |k: usize| l.iter().skip(k).step_by(2).map(|x| (x * x) as f64).sum::<f64>();
        assert!(en(0) > en(1) * 2.0);
        // 明るい色ほど高い振動の割合が大きい（零交差が多い）
        let zcount = |v: &[f32]| v.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        let dark = voice(&tap(1.0, [20.0, 20.0, 20.0], 0.5), &c, 0, 48000, 1);
        let bright = voice(&tap(1.0, [240.0, 240.0, 240.0], 0.5), &c, 0, 48000, 1);
        let k = dark.len().min(bright.len()).min(4800);
        assert!(zcount(&bright[..k]) >= zcount(&dark[..k]));
        // 同じ引数で同じ音
        assert_eq!(voice(&tap(0.3, [10.0, 200.0, 90.0], 0.3), &c, 0, 48000, 2), voice(&tap(0.3, [10.0, 200.0, 90.0], 0.3), &c, 0, 48000, 2));
        // 接触音・響きの倍率・オクターブ（大物だけに効かせる）
        // 既定は大物だけに掛かる（land 0・1・0 / big 0.6・0.3・1）
        assert_eq!((c.click, c.damp, c.octave), ([0.0, 0.6], [1.0, 0.3], [0.0, 1.0]));
        let mut cb = c.clone();
        let mut c = c.clone();
        c.click = [0.0; 2];
        c.damp = [1.0; 2];
        c.octave = [0.0; 2];
        cb.click = [0.0, 0.8];
        let tb = tap(2.0, [40.0; 3], 0.5);
        assert_eq!(voice(&tb, &cb, 0, 48000, 1), voice(&tb, &c, 0, 48000, 1));
        let vb = voice(&tb, &cb, 1, 48000, 1);
        assert!(vb.len() < voice(&tb, &c, 1, 48000, 1).len() && vb.iter().all(|x| x.abs() <= 1.0));
        assert_eq!(kind_vals("big=0.5", [0.0, 0.6], 0.0, 1.0, "x").unwrap(), [0.0, 0.5]);
        assert_eq!(kind_vals("0.3", [0.0, 0.6], 0.0, 1.0, "x").unwrap(), [0.3, 0.3]);
        assert!(kind_vals("box=0.3", [0.0, 0.6], 0.0, 1.0, "x").is_err());
        // high < 2 low は誤り
        let mut s = Set::new(PREFIX, SPECS);
        let mut it = ["600".to_string()].into_iter();
        s.take("--parts-se-synth-high", &mut it).unwrap();
        let mut it = ["400".to_string()].into_iter();
        s.take("--parts-se-synth-low", &mut it).unwrap();
        assert!(SynthCfg::from(&s).is_err());
    }
}
