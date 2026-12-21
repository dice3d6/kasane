//! 骨のファイル（`--rig`）と動きのファイル（`--rig-motion`）の読み方（GDR-ANIM-049）。
//! 行と語の切り方は台本・オプションのファイルと同じ（`opts::split_lines`。`#` から後は読まない）

use crate::layers::valid_name;
use crate::opts::split_lines;

/// 動画の長さの上限（秒）
const LEN_MAX: f64 = 600.0;
/// 倍率の範囲
const SCALE: (f64, f64) = (0.01, 100.0);

/// `soft` の範囲（`--rig-soft` と同じ）
pub const SOFT: (f64, f64) = (0.01, 1.0);

/// 骨 1 本。点が 1 つなら点の骨（そこを軸に回る）、2 つ以上なら線の骨（点を通る線に沿って曲がる）
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    /// 根元から先へ（元の絵の画素）
    pub pts: Vec<(f64, f64)>,
    /// 線の骨の曲がり方（関節の角度を足し終えるまでの、区間の長さの割合。書かなければ `--rig-soft`。GDR-ANIM-050）
    pub soft: Option<f64>,
}

impl Bone {
    pub fn is_line(&self) -> bool {
        self.pts.len() > 1
    }

    /// 関節の数（線の骨の区間の数。先の点は関節に数えない）
    pub fn joints(&self) -> usize {
        self.pts.len() - 1
    }

    /// 関節 j の、根元からの道のりの割合（`wave` の `lag` を配る）
    pub fn along(&self, j: usize) -> f64 {
        let d: Vec<f64> = self.pts.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).collect();
        d[..j].iter().sum::<f64>() / d.iter().sum::<f64>()
    }
}

/// 層の付け先: 骨の番号と、受け持つ区間（最初と最後。None なら全部）
pub type At = (usize, Option<(usize, usize)>);

#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
    pub bones: Vec<Bone>,
}

impl Rig {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    /// 層の `bone=` の値 `骨`・`骨:区間`・`骨:最初-最後` を、骨の番号と受け持つ区間にする（GDR-ANIM-050 の追記）
    pub fn attach(&self, v: &str) -> Result<At, String> {
        let (name, range) = v.split_once(':').map_or((v, None), |(n, r)| (n, Some(r)));
        let i = self.find(name).ok_or_else(|| format!("知らない骨です: {name}（ある骨: {}）", self.names()))?;
        let Some(r) = range else { return Ok((i, None)) };
        let b = &self.bones[i];
        if !b.is_line() {
            return Err(format!("区間を書けるのは線の骨だけです（{name} は点の骨）: {v}"));
        }
        let (a, z) = r.split_once('-').unwrap_or((r, r));
        let n = b.joints();
        match (a.parse::<usize>(), z.parse::<usize>()) {
            (Ok(a), Ok(z)) if a <= z && z < n => Ok((i, Some((a, z)))),
            _ => Err(format!("骨 {name} の区間は 0〜{} の番号か、最初-最後 です: {v}", n - 1)),
        }
    }

    /// 骨の名前を並べた文（誤りの文に添える）
    pub fn names(&self) -> String {
        self.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join("・")
    }
}

/// 動かす値の種類
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ch {
    /// 番号なしの角度（点の骨はその角度、線の骨は全部の関節に同じ角度）
    Angle,
    /// 線の骨の関節 j の角度（0 が根元）
    Joint(usize),
    X,
    Y,
    Sx,
    Sy,
}

impl Ch {
    pub fn is_scale(self) -> bool {
        matches!(self, Ch::Sx | Ch::Sy)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    Smooth,
    Linear,
    Hold,
}

/// `key` の 1 行: 決まった時刻の値
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub bone: usize,
    pub ch: Ch,
    pub ease: Ease,
    /// （時刻, 値）。時刻の順
    pub pts: Vec<(f64, f64)>,
}

/// `wave` の 1 行: 繰り返す揺れ
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    pub bone: usize,
    pub ch: Ch,
    pub amp: f64,
    pub sec: f64,
    pub phase: f64,
    pub lag: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub len: f64,
    pub looped: bool,
    pub keys: Vec<Key>,
    pub waves: Vec<Wave>,
}

/// 有限の数
fn number(v: &str) -> Option<f64> {
    v.parse().ok().filter(|x: &f64| x.is_finite())
}

/// 骨のファイル: 1 行に 1 本 `名前 親 x y [x y …] [キー=値 …]`
pub fn parse_rig(text: &str) -> Result<Rig, String> {
    let mut rig = Rig { bones: Vec::new() };
    for (no, words) in split_lines(text)? {
        let bone = parse_bone(&words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), &rig).map_err(|e| format!("{no} 行目: {e}"))?;
        rig.bones.push(bone);
    }
    if rig.bones.is_empty() {
        return Err("骨が 1 つもありません".into());
    }
    Ok(rig)
}

fn parse_bone(ws: &[&str], rig: &Rig) -> Result<Bone, String> {
    let name = ws[0];
    if !valid_name(name) {
        return Err(format!("骨の名前は英字で始まる英数字・_・- です: {name}"));
    }
    if rig.find(name).is_some() {
        return Err(format!("骨の名前が重なっています: {name}"));
    }
    let parent = match ws.get(1).copied() {
        None => return Err(format!("骨 {name} に親と座標がありません（名前 親 x y …。根元の骨の親は -）")),
        Some("-") => None,
        Some(p) => {
            let i = rig.find(p).ok_or_else(|| {
                let known = if rig.bones.is_empty() { "まだありません".to_string() } else { rig.names() };
                format!("知らない親です: {p}（親は先の行に書く。根元の骨の親は -。ここまでの骨: {known}）")
            })?;
            if rig.bones[i].is_line() {
                return Err(format!("線の骨 {p} は親にできません（点が 1 つの骨を親にする）"));
            }
            Some(i)
        }
    };
    let rest = &ws[2..];
    let n = rest.iter().position(|w| w.contains('=')).unwrap_or(rest.len());
    let xs: Vec<f64> = rest[..n].iter().map(|v| number(v).ok_or_else(|| format!("座標が読めません: {v}"))).collect::<Result<_, _>>()?;
    if xs.is_empty() || !xs.len().is_multiple_of(2) {
        return Err(format!("骨 {name} の座標は x y の組で書きます（今は数が {} 個）", xs.len()));
    }
    let pts: Vec<(f64, f64)> = xs.chunks(2).map(|c| (c[0], c[1])).collect();
    if let Some(i) = (1..pts.len()).find(|&i| pts[i] == pts[i - 1]) {
        return Err(format!("骨 {name} の隣り合う点が同じ場所です: {} {}", pts[i].0, pts[i].1));
    }
    let (mut soft, mut seen) = (None, Vec::new());
    for w in &rest[n..] {
        let (k, v) = w.split_once('=').ok_or_else(|| format!("座標はキーより前に書きます: {w}"))?;
        once(&mut seen, k)?;
        match k {
            "soft" if pts.len() < 2 => return Err(format!("soft は線の骨だけです（{name} は点の骨）")),
            "soft" => soft = Some(number(v).filter(|x| (SOFT.0..=SOFT.1).contains(x)).ok_or_else(|| format!("soft は {}〜{} です: {v}", SOFT.0, SOFT.1))?),
            _ => return Err(format!("知らないキーです: {k}（soft）")),
        }
    }
    Ok(Bone { name: name.to_string(), parent, pts, soft })
}

/// 動きのファイル: 1 行目に `len=秒 loop=on|off`（省ける）、続けて `key`・`wave` の行
pub fn parse_motion(text: &str, rig: &Rig) -> Result<Motion, String> {
    let mut m = Motion { len: 4.0, looped: true, keys: Vec::new(), waves: Vec::new() };
    for (i, (no, words)) in split_lines(text)?.into_iter().enumerate() {
        let ws: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        parse_line(&ws, i == 0, rig, &mut m).map_err(|e| format!("{no} 行目: {e}"))?;
    }
    // 倍率が 0 以下になると絵が裏返る・消えるので、波の幅の合計で確かめる
    for w in m.waves.iter().filter(|w| w.ch.is_scale()) {
        let sum: f64 = m.waves.iter().filter(|v| v.bone == w.bone && v.ch == w.ch).map(|v| v.amp.abs()).sum();
        if sum >= 1.0 {
            return Err(format!("骨 {} の倍率の wave の amp の合計は 1 より小さくします（今は {sum}）", rig.bones[w.bone].name));
        }
    }
    Ok(m)
}

fn parse_line(ws: &[&str], first: bool, rig: &Rig, m: &mut Motion) -> Result<(), String> {
    match ws[0] {
        "key" => {
            let k = parse_key(ws, rig, m.len)?;
            if m.keys.iter().any(|o| (o.bone, o.ch) == (k.bone, k.ch)) {
                return Err(format!("{} の key が 2 行あります（1 行にまとめる）", ws[1]));
            }
            m.keys.push(k);
        }
        "wave" => m.waves.push(parse_wave(ws, rig)?),
        w if w.starts_with("len=") || w.starts_with("loop=") => {
            if !first {
                return Err("len・loop は最初の行に書きます".into());
            }
            let mut seen = Vec::new();
            for w in ws {
                let (k, v) = pair(w)?;
                once(&mut seen, k)?;
                match k {
                    "len" => m.len = number(v).filter(|x| *x > 0.0 && *x <= LEN_MAX).ok_or_else(|| format!("len は 0 より大きく {LEN_MAX} 以下の秒です: {v}"))?,
                    "loop" => {
                        m.looped = match v {
                            "on" => true,
                            "off" => false,
                            _ => return Err(format!("loop は on・off です: {v}")),
                        }
                    }
                    _ => return Err(format!("知らないキーです: {k}（len・loop）")),
                }
            }
        }
        w => return Err(format!("行の頭は key・wave です（最初の行だけ len=・loop=）: {w}")),
    }
    Ok(())
}

fn pair(w: &str) -> Result<(&str, &str), String> {
    w.split_once('=').ok_or_else(|| format!("キー=値 の形ではありません: {w}"))
}

fn once<'a>(seen: &mut Vec<&'a str>, k: &'a str) -> Result<(), String> {
    if seen.contains(&k) {
        return Err(format!("{k} が 2 回あります"));
    }
    seen.push(k);
    Ok(())
}

/// 動かす値の名前 `骨`・`骨.値`
fn target(ws: &[&str], rig: &Rig) -> Result<(usize, Ch), String> {
    let w = ws.get(1).ok_or_else(|| format!("{} に骨の名前がありません", ws[0]))?;
    let (name, v) = w.split_once('.').map_or((*w, None), |(n, v)| (n, Some(v)));
    let i = rig.find(name).ok_or_else(|| format!("知らない骨です: {name}（ある骨: {}）", rig.names()))?;
    let b = &rig.bones[i];
    let ch = match v {
        None => Ch::Angle,
        Some(v) if b.is_line() => {
            let n = b.joints();
            Ch::Joint(v.parse().ok().filter(|j| *j < n).ok_or_else(|| format!("線の骨 {name} で動かせるのは、関節の番号 0〜{} と、番号なし（全部の関節）です: {w}（ずらす・倍率は、親の点の骨で）", n - 1))?)
        }
        Some("x") => Ch::X,
        Some("y") => Ch::Y,
        Some("sx") => Ch::Sx,
        Some("sy") => Ch::Sy,
        Some(_) => return Err(format!("点の骨 {name} で動かせるのは、値の名前なし（角度）・x・y・sx・sy です: {w}")),
    };
    Ok((i, ch))
}

fn parse_key(ws: &[&str], rig: &Rig, len: f64) -> Result<Key, String> {
    let (bone, ch) = target(ws, rig)?;
    let mut k = Key { bone, ch, ease: Ease::Smooth, pts: Vec::new() };
    let mut seen = Vec::new();
    for w in &ws[2..] {
        if let Some((key, v)) = w.split_once('=') {
            once(&mut seen, key)?;
            k.ease = match (key, v) {
                ("ease", "smooth") => Ease::Smooth,
                ("ease", "linear") => Ease::Linear,
                ("ease", "hold") => Ease::Hold,
                ("ease", _) => return Err(format!("ease は smooth・linear・hold です: {v}")),
                _ => return Err(format!("知らないキーです: {key}（key の行は ease だけ）")),
            };
            continue;
        }
        let (t, v) = w.split_once(':').and_then(|(t, v)| Some((number(t)?, number(v)?))).ok_or_else(|| format!("時刻:数 の形ではありません: {w}"))?;
        if !(0.0..=len).contains(&t) {
            return Err(format!("時刻は 0〜{len}（len）の秒です: {w}"));
        }
        if k.pts.last().is_some_and(|p| p.0 >= t) {
            return Err(format!("時刻は増える順に書きます: {w}"));
        }
        if ch.is_scale() && !(SCALE.0..=SCALE.1).contains(&v) {
            return Err(format!("倍率は {}〜{} です: {w}", SCALE.0, SCALE.1));
        }
        k.pts.push((t, v));
    }
    if k.pts.is_empty() {
        return Err(format!("{} の key に 時刻:数 がありません", ws[1]));
    }
    Ok(k)
}

fn parse_wave(ws: &[&str], rig: &Rig) -> Result<Wave, String> {
    let (bone, ch) = target(ws, rig)?;
    let (mut amp, mut sec, mut phase, mut lag) = (None, None, 0.0, 0.0);
    let mut seen = Vec::new();
    for w in &ws[2..] {
        let (k, v) = pair(w)?;
        once(&mut seen, k)?;
        let x = number(v).ok_or_else(|| format!("値が読めません: {w}"))?;
        match k {
            "amp" => amp = Some(x),
            "sec" if x > 0.0 => sec = Some(x),
            "sec" => return Err(format!("sec は 0 より大きい秒です: {v}")),
            "phase" => phase = x,
            "lag" if !rig.bones[bone].is_line() => return Err(format!("lag は線の骨だけです（{} は点の骨。ずらすなら phase）", rig.bones[bone].name)),
            "lag" => lag = x,
            _ => return Err(format!("知らないキーです: {k}（amp・sec・phase・lag）")),
        }
    }
    let need = |v: Option<f64>, k: &str| v.ok_or_else(|| format!("{} の wave に {k}= がありません", ws[1]));
    Ok(Wave { bone, ch, amp: need(amp, "amp")?, sec: need(sec, "sec")?, phase, lag })
}

impl Motion {
    /// 繰り返し（`loop=on`）で、終わりと頭がつながらない所の知らせ
    pub fn seams(&self, rig: &Rig, fps: f64) -> Vec<String> {
        let mut out = Vec::new();
        if !self.looped {
            return out;
        }
        let name = |b: usize, ch: Ch| {
            let n = &rig.bones[b].name;
            match ch {
                Ch::Angle => n.clone(),
                Ch::Joint(j) => format!("{n}.{j}"),
                Ch::X => format!("{n}.x"),
                Ch::Y => format!("{n}.y"),
                Ch::Sx => format!("{n}.sx"),
                Ch::Sy => format!("{n}.sy"),
            }
        };
        let whole = |x: f64| (x - x.round()).abs() < 1e-6;
        for k in &self.keys {
            let (a, b) = (k.pts[0].1, k.pts[k.pts.len() - 1].1);
            // 点の骨の角度は、1 周（360 度）の違いなら同じ向き
            let turn = k.ch == Ch::Angle && !rig.bones[k.bone].is_line() && whole((b - a) / 360.0);
            if a != b && !turn {
                out.push(format!("key {} の最初の値 {a} と最後の値 {b} が違う", name(k.bone, k.ch)));
            }
        }
        for w in self.waves.iter().filter(|w| w.amp != 0.0 && !whole(self.len / w.sec)) {
            out.push(format!("wave {} の sec={} が len={} を割り切らない", name(w.bone, w.ch), w.sec, self.len));
        }
        if !whole(self.len * fps) {
            out.push(format!("len={} が {fps} コマ毎秒のコマの数に割り切れない", self.len));
        }
        out
    }
}
