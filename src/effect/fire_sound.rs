//! 野火の音（GDR-IO-023・024）: 火が届く時刻の表から燃えている広さ A(t) と合図の表（火・飛び火・いちばん燃えている時刻・
//! 段の終わり）を求め、使う人の音のファイル（`--effect-fire-se`）を差し込む。1 回の音は合図の表の時刻に、`burn` は燃えている間
//! 繰り返して、大きさを燃えている広さに合わせて鳴らす。描いた後、動画の出口を開くときに 1 本のスレッドで作る。

/// ならしの基準（既定の 1 段の平均の燃えている割合 = 既定の burn ÷ 既定の燃え広がる時間）と上限
const A0: f64 = 0.45 / 9.5;
const A_MAX: f64 = 4.0;

/// 段の燃え方（音のため）
pub struct StageBurn {
    /// 画素の火が届く時刻（昇順）
    tc: Vec<f64>,
    pub burn: f64,
    /// 火の時刻・終わりの時刻
    pub start: f64,
    pub end: f64,
    /// 重ねた段の現れ方（火の時刻からこの秒で 0 → 1。重ねないなら None）
    pub fade_in: Option<f64>,
    /// 飛び火の時刻（本火を除く）
    pub spots: Vec<f64>,
}

impl StageBurn {
    pub fn new(tc: &[f64], burn: f64, start: f64, end: f64, fade_in: Option<f64>, spots: Vec<f64>) -> StageBurn {
        let mut tc = tc.to_vec();
        tc.sort_by(f64::total_cmp);
        StageBurn { tc, burn, start, end, fade_in, spots }
    }

    /// 燃えている画素の割合 A(t) = F(t) − F(t − burn)（現れ方を掛ける）
    pub fn area(&self, t: f64) -> f64 {
        let n = self.tc.len().max(1) as f64;
        let f = |x: f64| self.tc.partition_point(|&v| v <= x) as f64;
        let a = (f(t) - f(t - self.burn)) / n;
        a * self.presence(t)
    }

    fn presence(&self, t: f64) -> f64 {
        match self.fade_in {
            Some(d) if d > 0.0 => {
                let x = ((t - self.start) / d).clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            }
            _ => 1.0,
        }
    }
}

/// ならした燃えている広さ A' = min(4, ΣA ÷ A0)
pub fn norm_area(stages: &[StageBurn], t: f64) -> f64 {
    (stages.iter().map(|s| s.area(t)).sum::<f64>() / A0).min(A_MAX)
}

/// 差し込む音の種類（GDR-IO-024）
pub const KINDS: [&str; 5] = ["ignite", "spot", "peak", "end", "burn"];

/// 差し込む音（種類・ファイル・倍率）
#[derive(Clone, Debug, PartialEq)]
pub struct SeFile {
    pub kind: &'static str,
    pub path: String,
    pub gain: f64,
}

/// `--effect-fire-se 種類=ファイル[@倍率],…` を読む（`--parts-se` と同じ書き方。倍率 0〜2。`+` は今は誤り）
pub fn parse_se(v: &str) -> Result<Vec<SeFile>, String> {
    let mut out: Vec<SeFile> = Vec::new();
    for item in v.split(',').map(str::trim).filter(|x| !x.is_empty()) {
        let Some((k, f)) = item.split_once('=') else {
            return Err(format!("--effect-fire-se は 種類=ファイル[@倍率] をカンマで並べます（種類は {}）: {item}", KINDS.join("・")));
        };
        let kind = *KINDS.iter().find(|&&x| x == k.trim()).ok_or_else(|| format!("--effect-fire-se の種類は {} です: {k}", KINDS.join("・")))?;
        if out.iter().any(|x| x.kind == kind) {
            return Err(format!("--effect-fire-se の {kind} が 2 回あります"));
        }
        if f.contains('+') {
            return Err(format!("--effect-fire-se は 1 つの種類に 1 つのファイルです（+ で並べられません）: {item}"));
        }
        let (path, gain) = match f.rsplit_once('@') {
            Some((p, g)) => {
                let g: f64 = g.trim().parse().map_err(|_| format!("--effect-fire-se の倍率が読めません: {item}"))?;
                if !(0.0..=2.0).contains(&g) {
                    return Err(format!("--effect-fire-se の倍率は 0〜2 です: {item}"));
                }
                (p.trim(), g)
            }
            None => (f.trim(), 1.0),
        };
        if path.is_empty() {
            return Err(format!("--effect-fire-se のファイルがありません: {item}"));
        }
        out.push(SeFile { kind, path: path.to_string(), gain });
    }
    Ok(out)
}

/// 差し込みの値（表から）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeCfg {
    pub volume: f64,
    pub follow: f64,
    pub xfade: f64,
    pub fade_in: f64,
    pub fade_out: f64,
}

/// 読んだ音（種類・倍率・左右を交互の 2 ch の音の列）
pub struct SeSound {
    pub kind: &'static str,
    pub gain: f64,
    pub pcm: Vec<f32>,
}

/// 差し込んだ音を鳴らす（左右を交互・total 標本 × 2 ch・rate Hz）。1 回の音は合図の表の行の時刻に強さを掛けて、
/// burn は最初の火から最後の段の終わりまで繰り返し、大きさを (1 − f) + f × min(1, √A') にする
pub fn place(stages: &[StageBurn], sounds: &[SeSound], c: &SeCfg, rate: u32, total: usize) -> Vec<f32> {
    let r = rate as f64;
    let mut out = vec![0.0f32; total * 2];
    let fo = ((c.fade_out * r) as usize).max(1);
    let rows = cues(stages);
    for s in sounds.iter().filter(|s| s.kind != "burn") {
        let n = s.pcm.len() / 2;
        for &(t, _, strength) in rows.iter().filter(|row| row.1 == s.kind) {
            let k0 = (t * r).round() as usize;
            if k0 >= total {
                continue;
            }
            let g = s.gain * c.volume * strength;
            let len = n.min(total - k0);
            // 動画の終わりで切れるなら、終わりの fade_out で消す
            let cut = len < n;
            for i in 0..len {
                let fade = if cut && len - i <= fo { (len - i - 1) as f64 / fo as f64 } else { 1.0 };
                for ch in 0..2 {
                    out[(k0 + i) * 2 + ch] += (s.pcm[i * 2 + ch] as f64 * g * fade) as f32;
                }
            }
        }
    }
    if let Some(s) = sounds.iter().find(|s| s.kind == "burn")
        && let (Some(first), Some(last)) = (stages.iter().map(|x| x.start).reduce(f64::min), stages.iter().map(|x| x.end).reduce(f64::max))
    {
        let n = s.pcm.len() / 2;
        let (k0, k1) = (((first * r).round() as usize).min(total), ((last * r).round() as usize).min(total));
        let play = k1.saturating_sub(k0);
        let x = if n < play { ((c.xfade * r) as usize).min(n / 2) } else { 0 };
        let period = n.saturating_sub(x).max(1);
        let fi = (c.fade_in * r) as usize;
        for k in 0..play {
            // 繰り返し: period ごとに、頭の x 標本で前の尻と重ねる（等しい力）
            let (n_, q) = (k / period, k % period);
            let (a, b, ga, gb) = if n < play && n_ > 0 && q < x {
                let u = q as f64 / x as f64;
                (q, Some(period + q), (std::f64::consts::FRAC_PI_2 * u).sin(), (std::f64::consts::FRAC_PI_2 * (1.0 - u)).sin())
            } else if k < n || n < play {
                (q, None, 1.0, 0.0)
            } else {
                break;
            };
            let t = (k0 + k) as f64 / r;
            let mut g = s.gain * c.volume * ((1.0 - c.follow) + c.follow * norm_area(stages, t).sqrt().min(1.0));
            if fi > 0 && k < fi {
                g *= k as f64 / fi as f64;
            }
            if play - k <= fo {
                g *= (play - k - 1) as f64 / fo as f64;
            }
            for ch in 0..2 {
                let mut v = s.pcm[a * 2 + ch] as f64 * ga;
                if let Some(b) = b {
                    v += s.pcm[b * 2 + ch] as f64 * gb;
                }
                out[(k0 + k) * 2 + ch] += (v * g) as f32;
            }
        }
    }
    out
}

/// 合図の表の行（時刻・種類・強さ）: 段の火・飛び火・いちばん燃えている時刻・段の終わり。時刻は初めて映るコマの時刻（GDR-ANIM-029）
pub fn cues(stages: &[StageBurn]) -> Vec<(f64, &'static str, f64)> {
    let frame = |t: f64| (t * super::FPS - 1e-9).ceil().max(0.0) / super::FPS;
    let mut rows = Vec::new();
    for s in stages {
        rows.push((frame(s.start), "ignite", 1.0));
        rows.extend(s.spots.iter().map(|&t| (frame(t), "spot", 0.4)));
        // いちばん燃えている時刻（コマごとに見る）
        let (mut bt, mut ba) = (s.start, 0.0);
        let mut f = (s.start * super::FPS) as usize;
        while (f as f64) / super::FPS < s.end {
            let t = f as f64 / super::FPS;
            let a = s.area(t);
            if a > ba {
                (bt, ba) = (t, a);
            }
            f += 1;
        }
        rows.push((frame(bt), "peak", (ba / A0).min(1.0)));
        rows.push((frame(s.end), "end", 1.0));
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(n: usize, start: f64, spread: f64) -> StageBurn {
        let tc: Vec<f64> = (0..n).map(|i| start + spread * i as f64 / n as f64).collect();
        StageBurn::new(&tc, 0.45, start, start + spread + 4.0, None, vec![start + spread * 0.6])
    }

    #[test]
    fn area_and_norm() {
        // 火の前と燃え尽きた後は 0・途中は burn ÷ spread・画素の数によらない・既定の速さで A' = 1
        let (a, b) = (stage(10000, 1.0, 9.5), stage(400, 1.0, 9.5));
        assert!(a.area(0.5) == 0.0 && a.area(12.0) == 0.0);
        assert!((a.area(5.0) - 0.45 / 9.5).abs() < 1e-3 && (a.area(5.0) - b.area(5.0)).abs() < 3e-3);
        assert!((norm_area(&[a], 5.0) - 1.0).abs() < 0.03);
        // 速く燃えると大きく（上限 4）
        assert_eq!(norm_area(&[stage(10000, 1.0, 1.0)], 1.5), 4.0);
    }

    #[test]
    fn parse() {
        let v = parse_se("burn=fire.wav, ignite=m.wav@0.5").unwrap();
        assert_eq!(v[1], SeFile { kind: "ignite", path: "m.wav".into(), gain: 0.5 });
        for bad in ["burn", "smoke=a.wav", "burn=a.wav,burn=b.wav", "burn=a.wav@3", "burn=a.wav+b.wav", "burn=@1"] {
            assert!(parse_se(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn placing() {
        // 1 段（火 1 秒・燃え広がる 9.5 秒・終わり 14.5 秒）。ignite は 1 秒から 1 で、spot は 0.4 で鳴る。end は動画の終わりなら鳴らさない
        let st = [stage(4000, 1.0, 9.5)];
        let c = SeCfg { volume: 1.0, follow: 1.0, xfade: 0.1, fade_in: 0.0, fade_out: 0.01 };
        let r = 1000;
        let one = |kind| SeSound { kind, gain: 1.0, pcm: vec![0.5; 2 * 100] };
        let total = 14500;
        let v = place(&st, &[one("ignite"), one("spot"), one("end")], &c, r, total);
        assert!(v[..2000].iter().all(|&x| x == 0.0) && v[2000] == 0.5 && v[2 * 1050] == 0.5);
        let spot = (st[0].spots[0] * 30.0).ceil() / 30.0;
        assert!((v[(spot * 1000.0).round() as usize * 2] - 0.2).abs() < 1e-6);
        assert_eq!(v.len(), total * 2);
        // burn: 火から鳴り、短い音を繰り返す。速く燃える所（A' ≥ 1）では大きさ 1・follow 0 で一定
        let b = SeSound { kind: "burn", gain: 1.0, pcm: vec![0.5; 2 * 300] };
        let w = place(&st, &[b], &c, r, total);
        assert!(w[..1990].iter().all(|&x| x == 0.0) && w[2 * 6000].abs() > 0.4);
        // 遅く燃える段（A' < 1）では follow で小さくなる
        let slow = [stage(4000, 1.0, 40.0)];
        let tot2 = 46000;
        let mk = |f| place(&slow, &[SeSound { kind: "burn", gain: 1.0, pcm: vec![0.5; 2 * 300] }], &SeCfg { follow: f, ..c }, r, tot2);
        let (a1, a0) = (mk(1.0), mk(0.0));
        assert!(a1[2 * 20000] < a0[2 * 20000] - 0.1, "{} {}", a1[2 * 20000], a0[2 * 20000]);
    }

    #[test]
    fn cue_rows() {
        let st = [stage(4000, 1.0, 9.5)];
        let rows = cues(&st);
        let kinds: Vec<&str> = rows.iter().map(|r| r.1).collect();
        let mut sorted = kinds.clone();
        sorted.sort();
        assert_eq!(sorted, vec!["end", "ignite", "peak", "spot"]);
        assert!(rows.windows(2).all(|w| w[0].0 <= w[1].0) && rows[0] == (1.0, "ignite", 1.0) && rows.last().unwrap().1 == "end");
        assert!((rows.last().unwrap().0 - 14.5).abs() < 1e-9);
    }
}
