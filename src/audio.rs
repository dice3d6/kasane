//! 音の計算（GDR-IO-017）。曲の切り出し・音量・フェード・ループの継ぎ・音の合わせ・最後の抑え。
//! 数の列（左右を交互に並べた f32）だけを扱い、ファイルの読み書きは Swift の層（platform）に任せる。

use std::f64::consts::FRAC_PI_2;

use crate::opts::{Set, Spec, Ty};

/// 曲のオプションの頭の名前と表（GDR-IO-017。`--parts-music ファイル` と値なしの `--parts-music-loop` は表の外）
pub const MUSIC_PREFIX: &str = "--parts-music-";
pub const MUSIC_SPECS: &[Spec] = &[
    Spec { name: "start", ty: Ty::Num(0.0, 1.0e6, 0.0), help: "曲のどこから使うか（秒）" },
    Spec { name: "volume", ty: Ty::Num(0.0, 2.0, 0.8), help: "曲の音量の倍率" },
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

/// 効果音のオプション（GDR-IO-018。`--parts-se 種類=ファイル…` は表の外）
pub const SE_PREFIX: &str = "--parts-se-";
pub const SE_SPECS: &[Spec] = &[
    Spec { name: "volume", ty: Ty::Num(0.0, 2.0, 1.0), help: "効果音の全体の音量の倍率" },
    Spec { name: "land-min", ty: Ty::Num(0.0, 1.0, 0.4), help: "land の強さの下限（少ない着地でも聞こえるように）" },
    Spec { name: "voices", ty: Ty::Num(1.0, 32.0, 8.0), help: "land・big の音が同時に鳴る数の上限（超えたら古いものから止める）" },
    Spec { name: "voice-fade", ty: Ty::Num(0.002, 0.2, 0.01), help: "上限を超えて止めるときに絞る長さ（秒）" },
    Spec { name: "duck", ty: Ty::Text(""), help: "効果音が鳴っている間の曲の大きさ（0〜1。数 1 つで land 以外の全部、種類=倍率,… で種類ごと。既定 land 1・charge 0.3・reveal 0.2・ほか 0.6。--parts-music と）" },
    Spec { name: "duck-attack", ty: Ty::Num(0.005, 2.0, 0.1), help: "曲を下げ始める、合図より前の長さ（秒。--parts-music と）" },
    Spec { name: "duck-release", ty: Ty::Num(0.005, 5.0, 0.3), help: "鳴り終わりから曲を戻す長さ（秒。--parts-music と）" },
    Spec { name: "pick", ty: Ty::Choice(&["cycle", "random", "shuffle"], "cycle"), help: "1 つの種類に複数のファイルがあるときの選び方" },
    Spec { name: "seed", ty: Ty::Num(0.0, 1.0e15, 0.0), help: "random・shuffle のくじの種（全体の --seed と別）" },
    Spec { name: "fade-out", ty: Ty::Num(0.005, 2.0, 0.3), help: "動画の終わりで鳴り残っている効果音を絞る長さ（秒）" },
];

/// 合図の種類の名前（合図の表と同じ順。GDR-ANIM-029）
pub const KINDS: [&str; 6] = ["land", "big", "box", "charge", "reveal", "finale"];

/// ファイルの代わりに書くと、kasane がはまる図形ごとに音を作る語（GDR-IO-020）
pub const SYNTH: &str = "synth";

/// その種類が synth か
pub fn is_synth(list: &[SeFile]) -> bool {
    list.len() == 1 && list[0].path == SYNTH
}

/// 書くとその種類を鳴らさない語（音無し。GDR-IO-021）
pub const NONE: &str = "none";

/// その種類が none（音無し）か
pub fn is_none(list: &[SeFile]) -> bool {
    list.len() == 1 && list[0].path == NONE
}

/// 効果音のファイル 1 本（パス・音量の倍率）
#[derive(Clone, Debug, PartialEq)]
pub struct SeFile {
    pub path: String,
    pub gain: f64,
}

/// `--parts-se` の値を読む: 種類ごとのファイルの並び（KINDS の順。書かなかった種類は空）。
/// `=` のない語 `synth` は land・big・box・charge・reveal の 5 つを synth にする（書いた種類が勝つ。GDR-IO-021）
pub fn parse_se(v: &str) -> Result<[Vec<SeFile>; 6], String> {
    let mut bundle = 0;
    let rest: Vec<&str> = v
        .split(',')
        .filter(|p| {
            let b = p.trim() == SYNTH;
            bundle += b as usize;
            !b
        })
        .collect();
    if bundle > 1 {
        return Err("--parts-se に synth が 2 回あります".into());
    }
    let mut l = if rest.is_empty() { vec![Vec::new(); KINDS.len()] } else { parse_files(&rest.join(","), &KINDS, "--parts-se", "種類")? };
    if bundle == 1 {
        for list in l.iter_mut().take(5) {
            if list.is_empty() {
                list.push(SeFile { path: SYNTH.into(), gain: f64::NAN });
            }
        }
    }
    // synth の語（GDR-IO-020）: land・big だけ・ほかと並べない
    for (k, list) in l.iter().enumerate() {
        if list.len() > 1 && list.iter().any(|f| f.path == NONE) {
            return Err(format!("--parts-se の {} の none は + でほかと並べられません（none という名前のファイルは ./none）", KINDS[k]));
        }
        if list.iter().any(|f| f.path == SYNTH)
            && list.len() > 1 {
                return Err(format!("--parts-se の {} の synth は + でほかと並べられません（synth という名前のファイルは ./synth）", KINDS[k]));
            }
    }
    // @倍率 を書かなかったときの音量: 作る音は種類ごとの既定（試作で決めた値）、ファイルは 1
    for (k, list) in l.iter_mut().enumerate() {
        let synth = is_synth(list);
        for f in list.iter_mut().filter(|f| f.gain.is_nan()) {
            f.gain = if synth { SYNTH_GAIN[k] } else { 1.0 };
        }
    }
    Ok(std::array::from_fn(|i| l[i].clone()))
}

/// `@倍率` を書かない作る音の音量（種類ごと。land 0.35・big 0.9・box 0.6・ほか 1。スバルの試作で決めた値。GDR-IO-020・021）
pub const SYNTH_GAIN: [f64; 6] = [0.35, 0.9, 0.6, 1.0, 1.0, 1.0];

/// `名前=ファイル[@倍率]+…,…` を読む（`@倍率` がなければ倍率は NaN。呼ぶ側で既定にする）（names の順。書かなかった名前は空）
fn parse_files(v: &str, names: &[&str], opt: &str, what: &str) -> Result<Vec<Vec<SeFile>>, String> {
    let mut out: Vec<Vec<SeFile>> = vec![Vec::new(); names.len()];
    for part in v.split(',') {
        let (k, list) = part.split_once('=').ok_or_else(|| format!("{opt} は {what}=ファイル[@倍率]+…,… です: {part}"))?;
        let k = k.trim();
        let i = names.iter().position(|&x| x == k).ok_or_else(|| format!("{opt} の{what}は {} です: {k}", names.join("・")))?;
        if !out[i].is_empty() {
            return Err(format!("{opt} で {k} が 2 回あります"));
        }
        for item in list.split('+') {
            let item = item.trim();
            // 最後の @数 だけを倍率と読む（数でなければ名前の一部）
            let (path, gain) = match item.rsplit_once('@') {
                Some((a, b)) if b.trim().parse::<f64>().is_ok() => (a.trim(), b.trim().parse::<f64>().unwrap()),
                _ => (item, f64::NAN),
            };
            if path.is_empty() {
                return Err(format!("{opt} の {k} に空のファイル名があります（+ の前後）: {list}"));
            }
            if !gain.is_nan() && !(0.0..=2.0).contains(&gain) {
                return Err(format!("{opt} の @倍率 は 0〜2 です: {item}"));
            }
            out[i].push(SeFile { path: path.to_string(), gain });
        }
    }
    Ok(out)
}

/// `--parts-se-duck` の値を読む: 種類ごとの、鳴っている間の曲の大きさ（既定 land 1・ほか 0.6）
pub fn parse_duck(v: &str) -> Result<[f64; 6], String> {
    // 既定: land は下げない・charge 0.3・reveal 0.2・ほか 0.6（スバルの試作で決めた値）
    let mut d = [1.0, 0.6, 0.6, 0.3, 0.2, 0.6];
    let v = v.trim();
    if v.is_empty() {
        return Ok(d);
    }
    let rng = |x: f64, s: &str| if (0.0..=1.0).contains(&x) { Ok(x) } else { Err(format!("--parts-se-duck の値は 0〜1 です: {s}")) };
    if let Ok(x) = v.parse::<f64>() {
        let x = rng(x, v)?;
        for e in d.iter_mut().skip(1) {
            *e = x;
        }
        return Ok(d);
    }
    for part in v.split(',') {
        let (k, x) = part.split_once('=').ok_or_else(|| format!("--parts-se-duck は 数 か 種類=倍率,… です: {part}"))?;
        let i = KINDS.iter().position(|&w| w == k.trim()).ok_or_else(|| format!("--parts-se-duck の種類は {} です: {k}", KINDS.join("・")))?;
        d[i] = rng(x.trim().parse().map_err(|_| format!("--parts-se-duck の値が読めません: {part}"))?, part)?;
    }
    Ok(d)
}

/// 選び方
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Cycle,
    Random,
    Shuffle,
}

/// n 本から選ぶ番号の並びを count 回ぶん作る（pool は並びを分ける札）
pub fn picks(n: usize, count: usize, pick: Pick, seed: u64, pool: u64) -> Vec<usize> {
    if n <= 1 {
        return vec![0; count];
    }
    match pick {
        Pick::Cycle => (0..count).map(|k| k % n).collect(),
        Pick::Random => (0..count).map(|k| ((crate::rng::hash01(seed, pool, k as u64) * n as f64) as usize).min(n - 1)).collect(),
        Pick::Shuffle => {
            let mut out = Vec::with_capacity(count);
            let mut r = 0u64;
            while out.len() < count {
                let mut perm: Vec<usize> = (0..n).collect();
                for i in (1..n).rev() {
                    let j = ((crate::rng::hash01(seed, pool ^ 0x5bd1_e995, r * 64 + i as u64) * (i + 1) as f64) as usize).min(i);
                    perm.swap(i, j);
                }
                // 一巡の境目でも、直前と同じ本にしない
                if out.last() == Some(&perm[0]) {
                    perm.swap(0, 1);
                }
                out.extend(perm);
                r += 1;
            }
            out.truncate(count);
            out
        }
    }
}

/// 効果音の鳴らし方（`--parts-se-*`）
#[derive(Clone, Debug, PartialEq)]
pub struct SeCfg {
    pub volume: f64,
    pub land_min: f64,
    pub voices: usize,
    pub voice_fade: f64,
    pub duck: [f64; 6],
    pub attack: f64,
    pub release: f64,
    pub pick: Pick,
    pub seed: u64,
    pub fade_out: f64,
}

impl SeCfg {
    pub fn from(s: &Set) -> Result<SeCfg, String> {
        Ok(SeCfg {
            volume: s.num("volume"),
            land_min: s.num("land-min"),
            voices: s.num("voices").round() as usize,
            voice_fade: s.num("voice-fade"),
            duck: parse_duck(s.str("duck"))?,
            attack: s.num("duck-attack"),
            release: s.num("duck-release"),
            pick: match s.str("pick") {
                "random" => Pick::Random,
                "shuffle" => Pick::Shuffle,
                _ => Pick::Cycle,
            },
            seed: s.num("seed").round() as u64,
            fade_out: s.num("fade-out"),
        })
    }
}

/// 合図 1 つ（標本の位置・種類の番号（KINDS）・強さ）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CueAt {
    pub at: usize,
    pub kind: usize,
    pub strength: f64,
}

/// 効果音の音の列と、曲に掛ける大きさ（1 標本ごと。曲がなくても作る）を作る（GDR-IO-018）。
/// files は種類ごとの（音の列（fmt の形）・倍率）の並び（KINDS の順）。synth は合図ごとの作った音（GDR-IO-020。
/// Some の合図はその音を鳴らし、倍率は files のその種類の 1 つ目。空の並びなら作った音はない）
pub fn render_se(cues: &[CueAt], files: &[Vec<(Vec<f32>, f64)>; 6], synth: &[Option<Vec<f32>>], c: &SeCfg, f: Fmt, total: usize) -> (Vec<f32>, Vec<f32>) {
    let syn = |i: usize| synth.get(i).and_then(|x| x.as_ref());
    let ch = f.ch;
    let mut out = vec![0.0f32; total * ch];
    let mut duck = vec![1.0f32; total];
    // 鳴らす音: big の音がなければ land の音（選ぶ順も land と一緒）
    let pool = |k: usize| if k == 1 && files[1].is_empty() { 0 } else { k };
    let mut count = [0usize; 6];
    for (i, q) in cues.iter().enumerate() {
        if !files[pool(q.kind)].is_empty() && syn(i).is_none() {
            count[pool(q.kind)] += 1;
        }
    }
    let seqs: Vec<Vec<usize>> = (0..6).map(|k| picks(files[k].len(), count[k], c.pick, c.seed, k as u64)).collect();
    let mut used = [0usize; 6];
    // 声: (始まり・終わり・止め始め・ファイル・音量・種類)
    let mut voices: Vec<(usize, usize, Option<usize>, &[f32], f64, usize)> = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    let vf = f.frames(c.voice_fade).max(1);
    for (ci, q) in cues.iter().enumerate() {
        let pk = pool(q.kind);
        if files[pk].is_empty() || q.at >= total {
            continue;
        }
        let (pcm, g): (&[f32], f64) = match syn(ci) {
            Some(v) => (v, files[pk][0].1),
            None => {
                let fi = seqs[pk][used[pk]];
                used[pk] += 1;
                (&files[pk][fi].0, files[pk][fi].1)
            }
        };
        let len = pcm.len() / ch;
        let st = if q.kind == 0 { q.strength.max(c.land_min) } else { q.strength };
        let id = voices.len();
        voices.push((q.at, (q.at + len).min(total), None, pcm, g * c.volume * st, q.kind));
        // 同時の数の上限は land・big だけで数える（1 度きりの音は止めない）
        if q.kind <= 1 {
            active.retain(|&v| voices[v].1 > q.at && voices[v].2.is_none());
            if active.len() >= c.voices {
                let old = active.remove(0);
                voices[old].2 = Some(q.at);
                voices[old].1 = voices[old].1.min(q.at + vf);
            }
            active.push(id);
        }
    }
    let (att, rel) = (f.frames(c.attack).max(1), f.frames(c.release).max(1));
    for &(s0, e, stop, pcm, g, kind) in &voices {
        for k in s0..e {
            let mut gg = g;
            if let Some(sa) = stop
                && k >= sa
            {
                gg *= 1.0 - (k - sa) as f64 / vf as f64;
            }
            for c in 0..ch {
                out[k * ch + c] += (pcm[(k - s0) * ch + c] as f64 * gg) as f32;
            }
        }
        // 曲を下げる: 合図の attack 前から下げ始め、合図で下がりきり、鳴り終わりから release で戻す。重なるときは小さいほう
        let d = c.duck[kind];
        if d < 1.0 {
            let a0 = s0.saturating_sub(att);
            for (k, v) in duck.iter_mut().enumerate().take((e + rel).min(total)).skip(a0) {
                let lv = if k < s0 {
                    1.0 - (1.0 - d) * (k - a0 + 1) as f64 / (s0 - a0).max(1) as f64
                } else if k < e {
                    d
                } else {
                    d + (1.0 - d) * (k - e) as f64 / rel as f64
                };
                *v = v.min(lv as f32);
            }
        }
    }
    // 動画の終わりで鳴り残りを 0 まで絞る
    let fo = f.frames(c.fade_out).max(1).min(total);
    for k in total - fo..total {
        let g = (total - 1 - k) as f32 / fo as f32;
        for c in 0..ch {
            out[k * ch + c] *= g;
        }
    }
    (out, duck)
}

/// ジングルのオプション（GDR-IO-019。`--parts-jingle 場所=ファイル…` と値なしの `--parts-jingle-extend` は表の外）
pub const JINGLE_PREFIX: &str = "--parts-jingle-";
pub const JINGLE_SPECS: &[Spec] = &[
    Spec { name: "volume", ty: Ty::Num(0.0, 2.0, 1.0), help: "ジングルの全体の音量の倍率" },
    Spec { name: "duck", ty: Ty::Text(""), help: "鳴っている間の曲の大きさ（0〜1。0 で止める・1 で下げない。数か 場所=値,…。既定 0。--parts-music と）" },
    Spec { name: "duck-attack", ty: Ty::Text(""), help: "曲を下げ始める、鳴り始めより前の長さ（0.005〜2 秒。数か 場所=秒,…。既定 0.2。--parts-music と）" },
    Spec { name: "duck-release", ty: Ty::Text(""), help: "鳴り終わりから曲を戻す長さ（0.005〜5 秒。数か 場所=秒,…。既定 0.5。--parts-music と）" },
    Spec { name: "stop-music", ty: Ty::Text(""), help: "その場所のジングルからは曲を戻さない（場所,…。--parts-music と）" },
    Spec { name: "switch-fade", ty: Ty::Num(0.005, 2.0, 0.1), help: "次のジングルが鳴り始めたとき、前のジングルを絞る長さ（秒）" },
    Spec { name: "fade-out", ty: Ty::Num(0.005, 2.0, 0.3), help: "動画の終わりで鳴り残っているジングルを絞る長さ（秒）" },
    Spec { name: "extend-max", ty: Ty::Num(0.0, 120.0, 30.0), help: "完成形を延ばす長さの上限（秒。--parts-jingle-extend と）" },
    Spec { name: "index", ty: Ty::Num(0.0, 100000.0, 0.0), help: "この動画がシリーズの何本目か（複数のファイルから選ぶ）" },
    Spec { name: "pick", ty: Ty::Choice(&["cycle", "random", "shuffle"], "cycle"), help: "1 つの場所に複数のファイルがあるときの選び方" },
    Spec { name: "seed", ty: Ty::Num(0.0, 1.0e15, 0.0), help: "random・shuffle のくじの種（全体の --seed と別）" },
];

/// ジングルの場所（GDR-IO-019）
pub const PLACES: [&str; 5] = ["open", "charge", "reveal", "finale", "end"];

/// `--parts-jingle` の値を読む: 場所ごとのファイルの並び（PLACES の順）
pub fn parse_jingle(v: &str) -> Result<[Vec<SeFile>; 5], String> {
    let mut l = parse_files(v, &PLACES, "--parts-jingle", "場所")?;
    l.iter_mut().flatten().filter(|f| f.gain.is_nan()).for_each(|f| f.gain = 1.0);
    Ok(std::array::from_fn(|i| l[i].clone()))
}

/// 場所ごとの数: 空なら既定、数 1 つなら全部、`場所=値,…` なら場所ごと
fn place_vals(v: &str, def: f64, lo: f64, hi: f64, opt: &str) -> Result<[f64; 5], String> {
    let mut d = [def; 5];
    let v = v.trim();
    if v.is_empty() {
        return Ok(d);
    }
    let rng = |x: f64, s: &str| if (lo..=hi).contains(&x) { Ok(x) } else { Err(format!("{opt} の値は {lo}〜{hi} です: {s}")) };
    if let Ok(x) = v.parse::<f64>() {
        return Ok([rng(x, v)?; 5]);
    }
    for part in v.split(',') {
        let (k, x) = part.split_once('=').ok_or_else(|| format!("{opt} は 数 か 場所=値,… です: {part}"))?;
        let i = PLACES.iter().position(|&w| w == k.trim()).ok_or_else(|| format!("{opt} の場所は {} です: {k}", PLACES.join("・")))?;
        d[i] = rng(x.trim().parse().map_err(|_| format!("{opt} の値が読めません: {part}"))?, part)?;
    }
    Ok(d)
}

/// ジングルの鳴らし方（`--parts-jingle-*`）
#[derive(Clone, Debug, PartialEq)]
pub struct JingleCfg {
    pub volume: f64,
    pub duck: [f64; 5],
    pub attack: [f64; 5],
    pub release: [f64; 5],
    pub stop: [bool; 5],
    pub switch_fade: f64,
    pub fade_out: f64,
    pub extend_max: f64,
    pub index: u64,
    pub pick: Pick,
    pub seed: u64,
}

impl JingleCfg {
    pub fn from(s: &Set) -> Result<JingleCfg, String> {
        let mut stop = [false; 5];
        for k in s.str("stop-music").split(',').map(str::trim).filter(|k| !k.is_empty()) {
            let i = PLACES.iter().position(|&w| w == k).ok_or_else(|| format!("--parts-jingle-stop-music の場所は {} です: {k}", PLACES.join("・")))?;
            stop[i] = true;
        }
        Ok(JingleCfg {
            volume: s.num("volume"),
            duck: place_vals(s.str("duck"), 0.0, 0.0, 1.0, "--parts-jingle-duck")?,
            attack: place_vals(s.str("duck-attack"), 0.2, 0.005, 2.0, "--parts-jingle-duck-attack")?,
            release: place_vals(s.str("duck-release"), 0.5, 0.005, 5.0, "--parts-jingle-duck-release")?,
            stop,
            switch_fade: s.num("switch-fade"),
            fade_out: s.num("fade-out"),
            extend_max: s.num("extend-max"),
            index: s.num("index").round() as u64,
            pick: match s.str("pick") {
                "random" => Pick::Random,
                "shuffle" => Pick::Shuffle,
                _ => Pick::Cycle,
            },
            seed: s.num("seed").round() as u64,
        })
    }

    /// n 本から、この動画（index）で鳴らす 1 本を選ぶ（場所ごとに別の並び）
    pub fn choose(&self, n: usize, place: usize) -> usize {
        let pool = 100 + place as u64;
        match self.pick {
            Pick::Cycle => (self.index % n.max(1) as u64) as usize,
            Pick::Random => picks(n, 1, Pick::Random, self.seed ^ crate::rng::mix(self.index), pool)[0],
            Pick::Shuffle => picks(n, self.index as usize + 1, Pick::Shuffle, self.seed, pool)[self.index as usize],
        }
    }
}

/// ジングルの音の列と、曲に掛ける大きさを作る（GDR-IO-019）。jingles は場所ごとの（鳴り始めの標本・音の列・倍率）。
/// 同時に 1 本: 次が鳴り始めたら前を switch-fade で絞る。曲は鳴っている間 duck に下げ、鳴り終わりから戻す（戻さない場所は下げたまま）
pub fn render_jingle(jingles: &[Option<(usize, Vec<f32>, f64)>; 5], c: &JingleCfg, f: Fmt, total: usize) -> (Vec<f32>, Vec<f32>) {
    let ch = f.ch;
    let mut out = vec![0.0f32; total * ch];
    let mut duck = vec![1.0f32; total];
    let mut order: Vec<usize> = (0..5).filter(|&p| jingles[p].as_ref().is_some_and(|j| j.0 < total)).collect();
    order.sort_by_key(|&p| (jingles[p].as_ref().unwrap().0, p));
    let sf = f.frames(c.switch_fade).max(1);
    for (k, &p) in order.iter().enumerate() {
        let (s0, pcm, g) = jingles[p].as_ref().unwrap();
        let s0 = *s0;
        let len = pcm.len() / ch;
        // 次のジングルが鳴り始めたら、そこから絞って止める
        let next = order.get(k + 1).map(|&q| jingles[q].as_ref().unwrap().0);
        let end = next.map_or(s0 + len, |n| (s0 + len).min(n + sf)).min(total);
        let gain = g * c.volume;
        for i in s0..end {
            let mut gg = gain;
            if let Some(n) = next
                && i >= n
            {
                gg *= 1.0 - (i - n) as f64 / sf as f64;
            }
            for cc in 0..ch {
                out[i * ch + cc] += (pcm[(i - s0) * ch + cc] as f64 * gg) as f32;
            }
        }
        // 曲を下げる（attack 前から下げ始め、鳴り始めで下がりきる。戻さない場所は終わりまで下げたまま）
        let d = c.duck[p];
        if d < 1.0 {
            let (att, rel) = (f.frames(c.attack[p]).max(1), f.frames(c.release[p]).max(1));
            let a0 = s0.saturating_sub(att);
            let stop_end = if c.stop[p] { total } else { (end + rel).min(total) };
            for (i, v) in duck.iter_mut().enumerate().take(stop_end).skip(a0) {
                let lv = if i < s0 {
                    1.0 - (1.0 - d) * (i - a0 + 1) as f64 / (s0 - a0).max(1) as f64
                } else if i < end || c.stop[p] {
                    d
                } else {
                    d + (1.0 - d) * (i - end) as f64 / rel as f64
                };
                *v = v.min(lv as f32);
            }
        }
    }
    let fo = f.frames(c.fade_out).max(1).min(total);
    for i in total - fo..total {
        let g = (total - 1 - i) as f32 / fo as f32;
        for cc in 0..ch {
            out[i * ch + cc] *= g;
        }
    }
    (out, duck)
}

/// 2 つの下げを、小さいほうで合わせる（掛けない）
pub fn min_into(dst: &mut [f32], src: &[f32]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d = d.min(*s);
    }
}

/// 曲に大きさを掛ける（1 標本ごと。左右に同じ）
pub fn apply_gain(buf: &mut [f32], g: &[f32], ch: usize) {
    for (k, &v) in g.iter().enumerate() {
        for c in 0..ch {
            buf[k * ch + c] *= v;
        }
    }
}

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
pub fn rise(u: f64, sine: bool) -> f64 {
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

/// くり返しの継ぎ目の両側を絞る長さ（秒。ぶつ切りの雑音だけを防ぐ。耳には切れ目に聞こえない短さ）
const JOINT: f64 = 0.01;

/// 絵の時計どおりに音を置く（GDR-IO-029）。src は使い始めからの音、begin は鳴り始める時刻（秒）、lap は 1 周の長さ（秒。絵の動画と同じ）、
/// gain は出力の時刻（秒）での大きさ。場所は標本ごとに時刻から引くので、くり返しても絵とずれない。src が 1 周より短ければ残りは無音
pub fn clock_track(src: &[f32], f: Fmt, begin: f64, lap: f64, looped: bool, total: usize, gain: impl Fn(f64) -> f64) -> Vec<f32> {
    let (ch, rate) = (f.ch, f.rate as f64);
    let mut out = vec![0f32; total * ch];
    let edge = JOINT.min(lap / 4.0);
    for (k, o) in out.chunks_exact_mut(ch).enumerate().skip((begin * rate).round() as usize) {
        let t = k as f64 / rate;
        let local = (t - begin).max(0.0);
        if !looped && local >= lap {
            break;
        }
        let pos = if looped { local % lap } else { local };
        let mut g = gain(t);
        if looped {
            // 1 周目の頭は継ぎ目ではない
            let near = if local < lap { lap - pos } else { pos.min(lap - pos) };
            g *= (near / edge).min(1.0);
        }
        let i = (pos * rate).round() as usize * ch;
        if let Some(s) = src.get(i..i + ch) {
            o.iter_mut().zip(s).for_each(|(o, s)| *o = (*s as f64 * g) as f32);
        }
    }
    out
}

/// 音の列を足す（長さは dst に合わせる）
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
    fn se_parse() {
        let v = parse_se("land=a.wav@0.5+b@x.wav+c.wav,big=d.wav").unwrap();
        assert_eq!(v[0], vec![SeFile { path: "a.wav".into(), gain: 0.5 }, SeFile { path: "b@x.wav".into(), gain: 1.0 }, SeFile { path: "c.wav".into(), gain: 1.0 }]);
        assert_eq!((v[1].len(), v[2].len()), (1, 0));
        assert!(parse_se("land=a.wav,land=b.wav").unwrap_err().contains("2 回"));
        assert!(parse_se("boom=a.wav").is_err());
        assert!(parse_se("land=a.wav++b.wav").unwrap_err().contains("空"));
        assert!(parse_se("land=a.wav@3").is_err());
        assert!(parse_se("land").is_err());
        // synth（GDR-IO-020）: land・big だけ・並べない・./synth はファイル
        assert!(is_synth(&parse_se("land=synth@0.35").unwrap()[0]));
        assert!(parse_se("land=synth+a.wav").is_err());
        assert!(is_synth(&parse_se("box=synth").unwrap()[2]));
        // まとめて書く語: 5 つ（finale は含まない）・書いた種類が勝つ（順によらない）・2 回は誤り
        let b = parse_se("reveal=a.wav,synth").unwrap();
        assert!((0..4).all(|k| is_synth(&b[k])) && b[4][0].path == "a.wav" && b[5].is_empty());
        assert!((0..5).all(|k| is_synth(&parse_se("synth").unwrap()[k])));
        assert!(parse_se("synth,synth").is_err());
        // 音無し
        let n = parse_se("synth,box=none").unwrap();
        assert!(is_none(&n[2]) && is_synth(&n[3]));
        assert!(parse_se("box=none+a.wav").is_err() && !is_none(&parse_se("box=./none").unwrap()[2]));
        assert!(is_synth(&parse_se("charge=synth").unwrap()[3]));
        assert!(is_synth(&parse_se("reveal=synth").unwrap()[4]) && is_synth(&parse_se("finale=synth@0.5").unwrap()[5]));
        assert!(!is_synth(&parse_se("land=./synth").unwrap()[0]));
        assert_eq!(parse_duck("").unwrap(), [1.0, 0.6, 0.6, 0.3, 0.2, 0.6]);
        assert_eq!(parse_duck("0.3").unwrap(), [1.0, 0.3, 0.3, 0.3, 0.3, 0.3]);
        assert_eq!(parse_duck("charge=0.25,land=0.9").unwrap(), [0.9, 0.6, 0.6, 0.25, 0.2, 0.6]);
        // 作る音の既定の音量（@ を書かないとき）・@ を書けばそれ
        let g = parse_se("synth,box=synth@0.2").unwrap();
        assert_eq!((g[0][0].gain, g[1][0].gain, g[2][0].gain, g[3][0].gain), (0.35, 0.9, 0.2, 1.0));
        assert_eq!(parse_se("land=a.wav").unwrap()[0][0].gain, 1.0);
        assert!(parse_duck("1.5").is_err() && parse_duck("x=0.1").is_err());
    }

    #[test]
    fn se_picks() {
        assert_eq!(picks(3, 7, Pick::Cycle, 0, 0), vec![0, 1, 2, 0, 1, 2, 0]);
        assert_eq!(picks(1, 3, Pick::Shuffle, 5, 0), vec![0, 0, 0]);
        // shuffle: 一巡で全部を 1 度ずつ・境目で同じ本が続かない・同じ種で同じ並び
        for seed in 0..20 {
            let p = picks(4, 40, Pick::Shuffle, seed, 2);
            for r in p.chunks(4) {
                let mut x = r.to_vec();
                x.sort();
                assert_eq!(x, vec![0, 1, 2, 3]);
            }
            assert!(p.windows(2).all(|w| w[0] != w[1]));
            assert_eq!(p, picks(4, 40, Pick::Shuffle, seed, 2));
            let two = picks(2, 10, Pick::Shuffle, seed, 0);
            assert!(two.windows(2).all(|w| w[0] != w[1]));
        }
        let r = picks(3, 300, Pick::Random, 1, 0);
        assert!(r.iter().all(|&i| i < 3) && (0..3).all(|i| r.contains(&i)));
        assert_ne!(picks(5, 20, Pick::Random, 1, 0), picks(5, 20, Pick::Random, 2, 0));
    }

    #[test]
    fn se_render() {
        // 1 ch・1000 Hz。land は長さ 50 の 1、box は長さ 300 の 1
        let cfg = SeCfg { volume: 1.0, land_min: 0.4, voices: 2, voice_fade: 0.01, duck: [1.0, 0.6, 0.6, 0.6, 0.6, 0.6], attack: 0.1, release: 0.2, pick: Pick::Cycle, seed: 0, fade_out: 0.01 };
        let mut files: [Vec<(Vec<f32>, f64)>; 6] = Default::default();
        files[0] = vec![(vec![1.0; 50], 1.0), (vec![0.5; 50], 1.0)];
        files[2] = vec![(vec![1.0; 300], 1.0)];
        let c = |at, kind, strength| CueAt { at, kind, strength };
        // 合図の位置に鳴る・強さの下限・cycle で 2 本を交互・big は land の音で
        let (o, d) = render_se(&[c(100, 0, 0.1), c(200, 0, 1.0), c(300, 1, 1.0)], &files, &[], &cfg, F, 1000);
        assert_eq!((o[99], o[100], o[149], o[150]), (0.0, 0.4, 0.4, 0.0));
        assert_eq!((o[200], o[300]), (0.5, 1.0));
        // land では曲を下げない・big は 0.6 に下げる（attack 前から下がり始め、合図で下がりきり、鳴り終わりから戻す）
        assert_eq!(d[150], 1.0);
        assert!(d[199] == 1.0 && d[200] < 1.0 && d[250] > 0.6 && (d[299] - 0.6).abs() < 1e-6 && (d[349] - 0.6).abs() < 1e-6 && (d[449] - 0.798).abs() < 1e-3 && d[549] > 0.99 && d[550] == 1.0);
        // 同時の数の上限は land・big だけ: 3 つ目の land で 1 つ目を絞って止める。box は止めない
        let (o, _) = render_se(&[c(10, 2, 1.0), c(100, 0, 1.0), c(110, 0, 1.0), c(120, 0, 1.0)], &files, &[], &cfg, F, 1000);
        // 125: box 1 + 1 つ目（絞りの半ば 0.5）+ 2 つ目 0.5 + 3 つ目 1。131: 1 つ目は止まった
        assert!((o[125] - 3.0).abs() < 1e-6 && (o[131] - 2.5).abs() < 1e-6 && o[200] == 1.0 && o[305] == 1.0 && o[310] == 0.0);
        // 終わりで 0 まで絞る
        let (o, _) = render_se(&[c(990, 2, 1.0)], &files, &[], &cfg, F, 1000);
        assert_eq!(o[999], 0.0);
    }

    #[test]
    fn jingle() {
        let v = parse_jingle("open=a.wav,reveal=b.wav@0.5+c.wav").unwrap();
        assert_eq!((v[0].len(), v[2].len(), v[2][0].gain), (1, 2, 0.5));
        assert!(parse_jingle("middle=a.wav").is_err() && parse_jingle("open=a.wav,open=b.wav").is_err());
        assert_eq!(place_vals("", 0.0, 0.0, 1.0, "x").unwrap(), [0.0; 5]);
        assert_eq!(place_vals("0.3", 0.0, 0.0, 1.0, "x").unwrap(), [0.3; 5]);
        assert_eq!(place_vals("reveal=0.5", 0.0, 0.0, 1.0, "x").unwrap(), [0.0, 0.0, 0.5, 0.0, 0.0]);
        assert!(place_vals("reveal=2", 0.0, 0.0, 1.0, "x").is_err());
        let mut c = JingleCfg { volume: 1.0, duck: [0.0; 5], attack: [0.1; 5], release: [0.2; 5], stop: [false; 5], switch_fade: 0.01, fade_out: 0.01, extend_max: 30.0, index: 0, pick: Pick::Cycle, seed: 0 };
        // 選び方: cycle は index の余り・shuffle は一巡で全部・同じ種と index で同じ
        c.index = 4;
        assert_eq!(c.choose(3, 2), 1);
        c.pick = Pick::Shuffle;
        let mut seen: Vec<usize> = (0..3).map(|i| { c.index = i; c.choose(3, 2) }).collect();
        seen.sort();
        assert_eq!(seen, vec![0, 1, 2]);
        c.pick = Pick::Cycle;
        // 鳴らし方: 頭と 300 から。次が鳴り始めたら前を絞って止める（同時に 1 本）。曲は鳴っている間 0、鳴り終わりから戻す
        let j: [Option<(usize, Vec<f32>, f64)>; 5] = [Some((0, vec![1.0; 400], 1.0)), None, Some((300, vec![0.5; 100], 1.0)), None, None];
        let (o, d) = render_jingle(&j, &c, F, 1000);
        assert_eq!((o[0], o[299], o[300], o[305], o[311]), (1.0, 1.0, 1.5, 1.0, 0.5));
        assert!(d[0] == 0.0 && d[350] == 0.0 && d[399] == 0.0 && d[500] > 0.0 && d[600] == 1.0 && d[150] == 0.0);
        // 戻さない場所は終わりまで下げたまま
        c.stop[2] = true;
        let (_, d) = render_jingle(&j, &c, F, 1000);
        assert_eq!(d[900], 0.0);
        // 下げを小さいほうで合わせる
        let mut a = vec![0.6f32, 1.0];
        min_into(&mut a, &[1.0, 0.3]);
        assert_eq!(a, vec![0.6, 0.3]);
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

    #[test]
    fn clock_track_follows_the_picture() {
        // 1 周 0.7003 秒（標本に割り切れない）を 10 周しても、場所は 1 標本以内
        let ramp: Vec<f32> = (0..700).map(|i| i as f32).collect();
        let v = clock_track(&ramp, F, 0.5, 0.7003, true, 8000, |_| 1.0);
        assert!(v[..500].iter().all(|x| *x == 0.0));
        for k in 500..8000 {
            let pos = (k as f64 / 1000.0 - 0.5) % 0.7003;
            if pos > 0.011 && pos < 0.689 {
                assert!((v[k] as f64 - pos * 1000.0).abs() <= 1.0, "{k}");
            }
        }
        // 継ぎ目は 0 まで絞り、1 周目の頭は絞らない
        let one = vec![1f32; 700];
        let v = clock_track(&one, F, 0.0, 0.7, true, 2000, |_| 1.0);
        assert!(v[0] == 1.0 && v[699] < 0.11 && v[700] < 0.01 && v[705] < 0.6 && v[1000] == 1.0);
        // 音が 1 周より短ければ残りは無音・長ければ切る。くり返さなければ尽きた後は無音
        let v = clock_track(&one[..300], F, 0.0, 0.7, true, 1400, |_| 1.0);
        assert!(v[299] == 1.0 && v[300..700].iter().all(|x| *x == 0.0) && v[800] == 1.0);
        let v = clock_track(&one, F, 0.1, 0.5, false, 1400, |t| t);
        assert!(v[99] == 0.0 && (v[400] - 0.4).abs() < 1e-6 && v[601..].iter().all(|x| *x == 0.0));
        // とても短い 1 周でも、絞りは 1 周の半分まで
        assert_eq!(clock_track(&one, F, 0.0, 0.02, true, 40, |_| 1.0)[30], 1.0);
    }
}
