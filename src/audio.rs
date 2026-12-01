//! 音の計算（GDR-IO-017）。曲の切り出し・音量・フェード・ループの継ぎ・音の合わせ・最後の抑え。
//! 数の列（左右を交互に並べた f32）だけを扱い、ファイルの読み書きは Swift の層（platform）に任せる。

use std::f64::consts::FRAC_PI_2;

use crate::opts::{Set, Spec, Ty};

/// 曲のオプションの頭の名前と表（GDR-IO-017。`--parts-music ファイル` と値なしの `--parts-music-loop` は表の外）
pub const MUSIC_PREFIX: &str = "--parts-music-";
pub const MUSIC_SPECS: &[Spec] = &[
    Spec { name: "start", ty: Ty::Num(0.0, 1.0e6, 0.0), help: "曲のどこから使うか（秒）" },
    Spec { name: "volume", ty: Ty::Num(0.0, 2.0, 1.0), help: "曲の音量の倍率" },
    Spec { name: "fade-in", ty: Ty::NumOr(0.0, 10.0, "start が 0 なら 0、ほかは 0.3"), help: "鳴り始めからのフェードインの長さ（秒。0 でなし）" },
    Spec { name: "fade-out", ty: Ty::Num(0.0, 10.0, 2.0), help: "動画の終わりで 0 になるフェードアウトの長さ（秒。0 でなし）" },
    Spec { name: "fade-curve", ty: Ty::Choice(&["sine", "linear"], "sine"), help: "フェードの曲線" },
    Spec { name: "delay", ty: Ty::Num(0.0, 1.0e5, 0.0), help: "動画のどこから曲を鳴らすか（秒。それまでは無音）" },
    Spec { name: "loop-end", ty: Ty::NumOr(0.0, 1.0e6, "曲の終わり"), help: "ループで折り返す所（曲の頭からの秒。--parts-music-loop と）" },
    Spec { name: "loop-xfade", ty: Ty::Num(0.0, 5.0, 0.5), help: "ループの継ぎ目のクロスフェード（秒。0 でそのまま継ぐ。--parts-music-loop と）" },
    Spec { name: "loop-xfade-curve", ty: Ty::Choice(&["sine", "linear"], "sine"), help: "継ぎ目の曲線（sine 力が等しい・linear 振幅の和が一定。--parts-music-loop と）" },
];

/// 音の共通のオプション（GDR-IO-017）
pub const AUDIO_PREFIX: &str = "--parts-audio-";
pub const AUDIO_SPECS: &[Spec] = &[
    Spec { name: "rate", ty: Ty::Choice(&["44100", "48000"], "48000"), help: "標本化の周波数（Hz）" },
    Spec { name: "channels", ty: Ty::Choice(&["1", "2"], "2"), help: "ch の数（1 はモノラル）" },
    Spec { name: "bitrate", ty: Ty::Num(64.0, 320.0, 192.0), help: "AAC のビットレート（kbps）" },
    Spec { name: "limiter", ty: Ty::Choice(&["lookahead", "soft", "clip"], "lookahead"), help: "最後の抑え方（先読みのリミッター・柔らかい曲線・切る）" },
    Spec { name: "limit", ty: Ty::Num(0.5, 1.0, 0.9), help: "抑え始める大きさ（clip では切る大きさ）" },
    Spec { name: "lookahead", ty: Ty::Num(0.001, 0.05, 0.005), help: "先読みの長さ（秒。lookahead のとき）" },
    Spec { name: "release", ty: Ty::Num(0.01, 2.0, 0.2), help: "下げた音量を戻す長さ（秒。lookahead のとき）" },
];

/// 表の値から曲の使い方を作る
pub fn music(s: &Set, looped: bool) -> Music {
    let start = s.num("start");
    let fi = s.num("fade-in");
    let le = s.num("loop-end");
    Music {
        start,
        volume: s.num("volume"),
        fade_in: if fi.is_nan() { if start > 0.0 { 0.3 } else { 0.0 } } else { fi },
        fade_out: s.num("fade-out"),
        fade_sine: s.str("fade-curve") == "sine",
        delay: s.num("delay"),
        looped,
        loop_end: (!le.is_nan()).then_some(le),
        xfade: s.num("loop-xfade"),
        xfade_sine: s.str("loop-xfade-curve") == "sine",
    }
}

/// 表の値から音の形式・ビットレート（ビット毎秒）・抑え方を作る
pub fn common(s: &Set) -> (Fmt, usize, Limiter) {
    let fmt = Fmt { rate: s.str("rate").parse().unwrap(), ch: s.str("channels").parse().unwrap() };
    let limit = s.num("limit");
    let l = match s.str("limiter") {
        "soft" => Limiter::Soft { limit },
        "clip" => Limiter::Clip { limit },
        _ => Limiter::Lookahead { limit, look: s.num("lookahead"), release: s.num("release") },
    };
    (fmt, (s.num("bitrate") * 1000.0).round() as usize, l)
}

/// 音の形式（標本化の周波数・ch の数）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fmt {
    pub rate: u32,
    pub ch: usize,
}

impl Fmt {
    /// 秒 → 標本の数（1 ch あたり）
    pub fn frames(&self, sec: f64) -> usize {
        (sec * self.rate as f64).round().max(0.0) as usize
    }
}

/// 曲の使い方（`--parts-music-*`）
#[derive(Clone, Debug, PartialEq)]
pub struct Music {
    pub start: f64,
    pub volume: f64,
    pub fade_in: f64,
    pub fade_out: f64,
    pub fade_sine: bool,
    pub delay: f64,
    pub looped: bool,
    /// 折り返す所（曲の頭からの秒。None は曲の終わり）
    pub loop_end: Option<f64>,
    pub xfade: f64,
    pub xfade_sine: bool,
}

/// 最後の抑え方（`--parts-audio-limiter`）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limiter {
    /// 先読みのリミッター（抑え始める大きさ・先読みの秒・戻しの秒）
    Lookahead { limit: f64, look: f64, release: f64 },
    /// 超えた分だけを曲線で縮める
    Soft { limit: f64 },
    /// ±limit で切る
    Clip { limit: f64 },
}

/// 入れ替えの曲線: u（0〜1）での入る側の大きさ。sine は 1/4 周期の sin、linear はまっすぐ
fn rise(u: f64, sine: bool) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if sine { (FRAC_PI_2 * u).sin() } else { u }
}

/// 曲のどこを読むか（曲の頭からの始まりの秒・長さの秒）。鳴らす長さ play は動画の長さ − 遅らせる秒。
/// ループなら始まり〜折り返す所、ほかは始まりから鳴らす長さぶん（曲の終わりまで）
pub fn read_range(m: &Music, song: f64, play: f64) -> (f64, f64) {
    let end = if m.looped { m.loop_end.unwrap_or(song).min(song) } else { (m.start + play).min(song) };
    (m.start, (end - m.start).max(0.0))
}

/// 曲の音の列を作る。src は読んだ範囲（read_range）の音、total は動画の長さの標本の数（1 ch あたり）。
/// 戻り値は音の列と、曲が先に終わったか（ループなしで足りない。知らせに使う）
pub fn music_track(src: &[f32], f: Fmt, m: &Music, total: usize) -> (Vec<f32>, bool) {
    let ch = f.ch;
    let mut out = vec![0.0f32; total * ch];
    let d = f.frames(m.delay).min(total);
    let len = src.len() / ch;
    let play = total - d;
    let x = if m.looped && len < play { f.frames(m.xfade).min(len / 2) } else { 0 };
    let period = len - x;
    let (fi, fo) = (f.frames(m.fade_in), f.frames(m.fade_out));
    let mut short = false;
    for k in 0..play {
        // ループ: 区間を period ごとに繰り返し、頭の x 標本で前の尻と入れ替える
        let (a, b, ga, gb) = if m.looped && len < play && period > 0 {
            let (n, q) = (k / period, k % period);
            if n > 0 && q < x {
                let u = q as f64 / x as f64;
                (q, Some(period + q), rise(u, m.xfade_sine), rise(1.0 - u, m.xfade_sine))
            } else {
                (q, None, 1.0, 0.0)
            }
        } else {
            if k >= len {
                short = true;
                break;
            }
            (k, None, 1.0, 0.0)
        };
        // フェード: 鳴り始めからのフェードインと、動画の終わりで 0 になるフェードアウトの掛け算
        let mut g = m.volume;
        if fi > 0 && k < fi {
            g *= rise(k as f64 / fi as f64, m.fade_sine);
        }
        let rest = play - k;
        if fo > 0 && rest <= fo {
            g *= rise((rest - 1) as f64 / fo as f64, m.fade_sine);
        }
        for c in 0..ch {
            let mut v = src[a * ch + c] as f64 * ga;
            if let Some(b) = b {
                v += src[b * ch + c] as f64 * gb;
            }
            out[(d + k) * ch + c] = (v * g) as f32;
        }
    }
    (out, short)
}

/// 音の列を足す（長さは dst に合わせる）。効果音・ジングル（GDR-IO-018・019）で使う
#[allow(dead_code)]
pub fn mix_into(dst: &mut [f32], src: &[f32]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d += *s;
    }
}

/// 最後の抑えを掛ける（左右に同じ量）
pub fn limit(buf: &mut [f32], f: Fmt, l: Limiter) {
    let ch = f.ch;
    match l {
        Limiter::Clip { limit } => {
            let lim = limit as f32;
            for v in buf.iter_mut() {
                *v = v.clamp(-lim, lim);
            }
        }
        Limiter::Soft { limit } => {
            for v in buf.iter_mut() {
                let a = v.abs() as f64;
                if a > limit {
                    let y = if limit >= 1.0 { 1.0 } else { limit + (1.0 - limit) * ((a - limit) / (1.0 - limit)).tanh() };
                    *v = (y as f32).copysign(*v);
                }
            }
        }
        Limiter::Lookahead { limit, look, release } => {
            let n = buf.len() / ch;
            let la = f.frames(look).max(1);
            let rel = f.frames(release).max(1);
            // 要る下げ（標本ごと。左右の大きいほうで）と、先読みで手前から下げ始める形
            let mut g = vec![1.0f64; n];
            for j in 0..n {
                let peak = (0..ch).map(|c| buf[j * ch + c].abs() as f64).fold(0.0, f64::max);
                if peak > limit {
                    let need = limit / peak;
                    for k in j.saturating_sub(la)..=j {
                        let v = need + (1.0 - need) * (j - k) as f64 / la as f64;
                        if v < g[k] {
                            g[k] = v;
                        }
                    }
                }
            }
            // 戻し: 下げた音量を release で 1 へ（下げる側は先読みの形のまま）
            for k in 1..n {
                g[k] = g[k].min(g[k - 1] + 1.0 / rel as f64);
            }
            for k in 0..n {
                for c in 0..ch {
                    buf[k * ch + c] = (buf[k * ch + c] as f64 * g[k]) as f32;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: Fmt = Fmt { rate: 1000, ch: 1 };

    fn m() -> Music {
        Music { start: 0.0, volume: 1.0, fade_in: 0.0, fade_out: 0.0, fade_sine: true, delay: 0.0, looped: false, loop_end: None, xfade: 0.0, xfade_sine: true }
    }

    #[test]
    fn range() {
        let mut a = m();
        a.start = 2.0;
        assert_eq!(read_range(&a, 100.0, 10.0), (2.0, 10.0));
        assert_eq!(read_range(&a, 5.0, 10.0), (2.0, 3.0));
        a.looped = true;
        assert_eq!(read_range(&a, 100.0, 10.0), (2.0, 98.0));
        a.loop_end = Some(4.5);
        assert_eq!(read_range(&a, 100.0, 10.0), (2.0, 2.5));
    }

    #[test]
    fn track_delay_short_fade() {
        // 遅らせた所までは無音・曲が短ければ無音で知らせる
        let src = vec![0.5f32; 300];
        let mut a = m();
        a.delay = 0.1;
        let (o, short) = music_track(&src, F, &a, 1000);
        assert!(short && o[..100].iter().all(|&v| v == 0.0) && o[100] == 0.5 && o[399] == 0.5 && o[400] == 0.0);
        // フェードイン: 始まり 0・途中は sin・終わりで 1。フェードアウト: 動画の最後の標本で 0
        let src = vec![1.0f32; 1000];
        let mut a = m();
        a.fade_in = 0.1;
        a.fade_out = 0.2;
        let (o, short) = music_track(&src, F, &a, 1000);
        assert!(!short && o[0] == 0.0 && (o[50] as f64 - (FRAC_PI_2 * 0.5).sin()).abs() < 1e-6 && o[100] == 1.0);
        assert!(o[999] == 0.0 && o[799] == 1.0 && o[899] < 1.0 && o[899] > 0.0);
        a.fade_sine = false;
        let (o, _) = music_track(&src, F, &a, 1000);
        assert!((o[50] - 0.5).abs() < 1e-6);
        // 重なったときは掛け算（誤りにしない）
        a.fade_in = 0.8;
        a.fade_out = 0.8;
        let (o, _) = music_track(&src, F, &a, 1000);
        assert!((o[500] as f64 - (500.0 / 800.0) * (499.0 / 800.0)).abs() < 1e-6);
        // 音量
        let mut a = m();
        a.volume = 0.25;
        assert_eq!(music_track(&src, F, &a, 10).0[3], 0.25);
    }

    #[test]
    fn track_loop() {
        // 区間 100・継ぎ目 20: 周期 80。継ぎ目の間は、尻と頭の力（sine）か振幅（linear）の和が一定
        let src: Vec<f32> = (0..100).map(|i| i as f32).collect();
        let mut a = m();
        a.looped = true;
        a.xfade = 0.02;
        let (o, short) = music_track(&src, F, &a, 400);
        assert!(!short);
        assert_eq!(o[79], 79.0);
        assert_eq!(o[80], 80.0); // 継ぎ目の頭（u = 0）は尻だけ
        assert_eq!(o[100], 20.0); // 継ぎ目の後は区間の頭から
        let ones = vec![1.0f32; 100];
        for sine in [true, false] {
            a.xfade_sine = sine;
            let (o, _) = music_track(&ones, F, &a, 400);
            for k in 80..100 {
                let u = (k - 80) as f64 / 20.0;
                let (gi, go) = (rise(u, sine), rise(1.0 - u, sine));
                if sine {
                    assert!((gi * gi + go * go - 1.0).abs() < 1e-9);
                } else {
                    assert!((o[k] - 1.0).abs() < 1e-6);
                }
            }
        }
        // 継ぎ目なしならそのまま繰り返す・区間が足りれば繰り返さない
        a.xfade = 0.0;
        let (o, _) = music_track(&src, F, &a, 250);
        assert_eq!((o[99], o[100], o[205]), (99.0, 0.0, 5.0));
        let (o, short) = music_track(&src, F, &a, 60);
        assert!(!short && o[59] == 59.0);
    }

    #[test]
    fn limiters() {
        // 先読み: 結果は limit を超えない・超える所の手前から下がり始める・戻しで 1 へ・小さい所が続く間は 1 倍
        let mut b = vec![0.5f32; 1000];
        b[500] = 2.0;
        let l = Limiter::Lookahead { limit: 0.9, look: 0.01, release: 0.1 };
        limit(&mut b, F, l);
        assert!(b.iter().all(|v| v.abs() <= 0.9 + 1e-6));
        assert!((b[500] - 0.9).abs() < 1e-5);
        assert_eq!(b[489], 0.5);
        assert!(b[495] < 0.5 && b[505] < 0.5);
        assert!((b[700] - 0.5).abs() < 1e-6 && b[100] == 0.5);
        // 柔らかい曲線: limit より小さい所は変えない・1 には届かない。limit 1 は切ると同じ
        let mut s = vec![0.5f32, 0.95, 1.2, -1.2];
        limit(&mut s, F, Limiter::Soft { limit: 0.9 });
        assert!(s[0] == 0.5 && s[1] > 0.9 && s[1] < 0.95 && s[2] < 1.0 && s[2] > 0.99 && s[3] == -s[2]);
        let (mut p, mut q) = (vec![0.5f32, 1.5, -2.0], vec![0.5f32, 1.5, -2.0]);
        limit(&mut p, F, Limiter::Soft { limit: 1.0 });
        limit(&mut q, F, Limiter::Clip { limit: 1.0 });
        assert_eq!(p, q);
        // 2 ch は左右に同じ下げ
        let f2 = Fmt { rate: 1000, ch: 2 };
        let mut c = vec![0.1f32; 200];
        c[100] = 2.0;
        limit(&mut c, f2, l);
        assert!((c[101] / 0.1 - c[100] / 2.0).abs() < 1e-5);
        // 足す
        let mut d = vec![1.0f32; 3];
        mix_into(&mut d, &[0.5, 0.5]);
        assert_eq!(d, vec![1.5, 1.5, 1.0]);
    }
}
