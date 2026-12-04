//! クイズの演出の動画（GDR-IO-005）。題 → 図形が飛んできて収まる → 白黒から色へ・だんだん鮮明に → ヒントで止める →
//! 「正解は…」→ 図形がはじけて飛び散り元の写真が現れて答え。置いた図形の並びを、描き終えた後に下地から重ね直して作る。
//! 文字は描く指示の列を Swift の層で背景が透明な絵にして重ねる（GDR-IO-014）。

use crate::fit::{Shape, Target};
use crate::rng::{mix, seed_for};
use crate::movie::{Open, Screen, Sink};

/// 流れの値（コマの数は 30 コマ毎秒）。出来た動画を見て決める（起票の文書 §4.1・§7）
pub const TITLE: usize = 45;
/// 飛んできて収まる図形の数・現れる間隔・動きの長さ
pub const FLY_K: usize = 30;
pub const FLY_GAP: usize = 3;
pub const FLY_MOVE: usize = 15;
/// ずれの大きさ（絵の長い辺に対する割合）と回転（ラジアン）
pub const FLY_OFFSET: f64 = 0.35;
pub const FLY_ROT: f64 = 0.8;
pub const REVEAL: usize = 270;
/// 近さの刻みの曲げ方（しきい値の指数）と、色の付け方の指数
pub const REVEAL_Q: f64 = 2.0;
pub const COLOR_EXP: f64 = 2.0;
/// ヒントで止める位置（鮮明にする部分の割合）と長さ
pub const HINTS: [f64; 2] = [1.0 / 3.0, 2.0 / 3.0];
pub const HINT: usize = 45;
pub const SEIKAI: usize = 45;
pub const SCATTER: usize = 45;
/// 飛び散る大きさ（絵の長い辺に対する割合）
pub const SCATTER_DIST: f64 = 0.6;
pub const ANSWER: usize = 45;
pub const DEFAULT_TITLE: &str = "これは何でしょう？";
/// 3 つの席（ヒント 1・ヒント 2・正解は…）の既定の文言（GDR-IO-015。`--quiz-texts` で変えられる）
pub const DEFAULT_WORDS: [&str; 3] = ["ヒント 1", "ヒント 2", "正解は…"];

/// 飛んできて収まる区間のコマの数（最後のコマで全部が収まる）
pub fn fly_frames(k: usize) -> usize {
    if k == 0 { 0 } else { (k - 1) * FLY_GAP + FLY_MOVE + 1 }
}

/// 流れ全体のコマの数（.mov に渡す数）。color は線画から始めるときの色の区間のコマの数（GDR-ANIM-004。None は既定のクイズ）
pub fn total_frames(k: usize, color: Option<usize>) -> usize {
    TITLE + fly_frames(k) + reveal_frames(color) + HINT * HINTS.len() + SEIKAI + SCATTER + ANSWER
}

/// だんだん鮮明にする区間のコマの数
pub fn reveal_frames(color: Option<usize>) -> usize {
    color.map_or(REVEAL, |c| LINES_PART + c)
}

/// 線画のクイズの色の区間のコマの数（倍率 × 180。GDR-ANIM-004）
pub fn color_frames(scale: f64) -> usize {
    ((REVEAL - LINES_PART) as f64 * scale).round() as usize
}

/// 文字を重ねる絵（RGBA。コマと同じ大きさ）
pub struct Overlay {
    pub px: Vec<[u8; 4]>,
}

/// 文字の絵の描く指示（GDR-IO-014）。座標は左上が原点で下向き、色は 0〜255、a は不透明度（0〜1）
pub enum Item {
    /// 四角を塗る
    Rect { x: f64, y: f64, w: f64, h: f64, rgb: [u8; 3], a: f64 },
    /// x を真ん中・y を基準線にして文字を書く（weight は 600 か 700）
    Text { x: f64, y: f64, size: f64, weight: u32, rgb: [u8; 3], a: f64, text: String },
}

/// 文言の制御文字（改行を含む）を空白にする
pub fn clean_text(s: &str) -> String {
    s.chars().map(|c| if (c as u32) < 0x20 || c as u32 == 0x7f { ' ' } else { c }).collect()
}

/// 描く指示の列を Swift の層に渡す文字列にする（数は小数 1 桁。文言は行の最後）
pub fn spec(items: &[Item]) -> String {
    items
        .iter()
        .map(|it| match it {
            Item::Rect { x, y, w, h, rgb: [r, g, b], a } => format!("R {x:.1} {y:.1} {w:.1} {h:.1} {r} {g} {b} {a}\n"),
            Item::Text { x, y, size, weight, rgb: [r, g, b], a, text } => format!("T {x:.1} {y:.1} {size:.1} {weight} {r} {g} {b} {a} {}\n", clean_text(text)),
        })
        .collect()
}

/// 描く指示の列を fw×fh の文字の絵にする（Swift の層）
pub fn render(items: &[Item], fw: usize, fh: usize) -> Result<Overlay, String> {
    let px = crate::platform::text_render(&spec(items), fw, fh).map_err(|e| format!("文字の絵: {e}"))?;
    Ok(Overlay { px })
}

/// 文字の大きさ: 高さ × 0.1 と、幅 × 0.9 ÷ 文字の幅の合計（全角 1・半角 0.6）の小さいほう
pub fn font_size(text: &str, fw: usize, fh: usize) -> f64 {
    let units: f64 = text.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum::<f64>().max(1.0);
    (fh as f64 * 0.1).min(fw as f64 * 0.9 / units)
}

/// 文字の帯の上の端: 絵のすぐ下の余白に置く。余白が足りなければ絵の下の端に重ねる（GDR-IO-006）
pub fn band_top(scr: &Screen, band: f64) -> f64 {
    let bottom = scr.image_bottom() as f64;
    if scr.fh as f64 - bottom >= band { bottom } else { bottom - band }
}

/// 文字と半透明の黒の帯。文字の大きさは絵の大きさで決める
pub fn text_items(text: &str, scr: &Screen) -> Vec<Item> {
    let fw = scr.fw;
    let fs = font_size(text, scr.w, scr.h);
    let band = fs * 1.8;
    let top = band_top(scr, band);
    vec![
        Item::Rect { x: 0.0, y: top, w: fw as f64, h: band, rgb: [0, 0, 0], a: 0.55 },
        Item::Text { x: fw as f64 / 2.0, y: top + band / 2.0 + fs * 0.35, size: fs, weight: 600, rgb: [255, 255, 255], a: 1.0, text: text.to_string() },
    ]
}

/// 文字の絵を作る
pub fn render_text(text: &str, scr: &Screen) -> Result<Overlay, String> {
    render(&text_items(text, scr), scr.fw, scr.fh)
}

/// クイズの文字の絵（題・ヒント 1・ヒント 2・正解は…・答え）。描く前に作る（失敗を早く知る）
pub struct Texts {
    title: Overlay,
    hints: Vec<Option<Overlay>>,
    seikai: Option<Overlay>,
    answer: Option<Overlay>,
}

impl Texts {
    /// words は 3 つの席（ヒント 1・ヒント 2・正解は…）の文言。空の席は文字も帯も出さない（GDR-IO-015）
    pub fn render(title: &str, answer: Option<&str>, words: &[String; 3], scr: &Screen) -> Result<Texts, String> {
        let one = |w: &str| if w.is_empty() { Ok(None) } else { render_text(w, scr).map(Some) };
        Ok(Texts {
            title: render_text(title, scr)?,
            hints: words[..HINTS.len()].iter().map(|w| one(w)).collect::<Result<_, _>>()?,
            seikai: one(&words[2])?,
            answer: answer.map(|a| render_text(a, scr)).transpose()?,
        })
    }
}

/// 色の割合 s で白黒に寄せる（Y = 0.299R + 0.587G + 0.114B）。s ≥ 1 なら元のまま
pub fn gray(cur: &[f64], s: f64) -> Vec<f64> {
    if s >= 1.0 {
        return cur.to_vec();
    }
    let mut out = cur.to_vec();
    for p in out.as_chunks_mut::<3>().0 {
        let y = 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
        for c in p.iter_mut() {
            *c = y + s * (*c - y);
        }
    }
    out
}

/// 8 bit のコマに文字を α で重ねる
pub fn overlay(f: &mut [u8], o: &Overlay) {
    for (p, q) in f.as_chunks_mut::<3>().0.iter_mut().zip(&o.px) {
        let a = q[3] as f64 / 255.0;
        for k in 0..3 {
            p[k] = (p[k] as f64 * (1.0 - a) + q[k] as f64 * a).round() as u8;
        }
    }
}

/// 図形 i ごとの乱数（0〜1 を 3 つ）。探索の乱数とは別の系列
fn rand3(seed: u64, i: usize, tag: u64) -> [f64; 3] {
    let mut z = seed_for(seed, 1_000_000_000 + i as u64, tag);
    [0, 1, 2].map(|_| {
        z = mix(z.wrapping_add(0x9E37_79B9_7F4A_7C15));
        (z >> 11) as f64 / (1u64 << 53) as f64
    })
}

/// 動画の材料
pub struct Input<'a> {
    pub t: &'a Target,
    /// 置いた順の図形
    pub shapes: &'a [Shape],
    /// 下地（図形を置く前の絵）と元の写真（評価の大きさ）
    pub base: &'a [f64],
    pub photo: &'a [f64],
    pub w: usize,
    pub h: usize,
    pub seed: u64,
    pub scr: Screen,
    /// 線画から始めるとき（GDR-ANIM-003）: 線の図形を描いた探索の設定・置いた順の線の図形・白い紙
    pub lines: Option<Lines<'a>>,
}

/// 線画から始めるクイズの線（`sketch` の組で描いたもの）
pub struct Lines<'a> {
    pub t: &'a Target,
    pub shapes: &'a [Shape],
    pub base: &'a [f64],
    /// 色の区間のコマの数（color_frames。GDR-ANIM-004）
    pub color: usize,
}

/// 線画から始めるときの、線を描く区間（だんだん鮮明にする区間 REVEAL の初めの 1/3。残りが色の区間）
pub const LINES_PART: usize = REVEAL / 3;
/// 色が紙の白から出てくる長さ（色の区間に対する割合）
const COLOR_IN: f64 = 0.3;

/// 線の色の図形か（明るさが半分より暗い）
fn ink(s: &Shape) -> bool {
    0.299 * s.color[0] + 0.587 * s.color[1] + 0.114 * s.color[2] < 128.0
}

/// クイズの動画のコマを .mov に書く
pub fn write<S: Sink>(inp: &Input, texts: &Texts, open: impl Open<S>) -> std::io::Result<S::Out> {
    let (w, h, t) = (inp.w, inp.h, inp.t);
    // 飛んでくる図形: 線画から始めるときは、線の色の図形の初めの FLY_K 本（紙の色の図形は黙って重ねる）
    let (ft, fshapes, fbase) = match &inp.lines {
        None => (t, inp.shapes, inp.base),
        Some(l) => (l.t, l.shapes, l.base),
    };
    let fly: Vec<usize> = match &inp.lines {
        None => (0..FLY_K.min(inp.shapes.len())).collect(),
        Some(l) => (0..l.shapes.len()).filter(|&i| ink(&l.shapes[i])).take(FLY_K).collect(),
    };
    let k = fly.len();
    let last_fly = fly.last().map_or(0, |&i| i + 1);
    let scr = inp.scr;
    let color = inp.lines.as_ref().map(|l| l.color);
    let reveal = reveal_frames(color);
    let mut mov = open(scr.fw, scr.fh, total_frames(k, color))?;
    let mut emit = |cur: &[f64], s: f64, text: Option<&Overlay>, times: usize| -> std::io::Result<()> {
        let g = gray(cur, s);
        let mut f = scr.render(&g);
        if let Some(o) = text {
            overlay(&mut f, o);
        }
        for _ in 0..times {
            mov.push(&f)?;
        }
        Ok(())
    };
    let long = w.max(h) as f64;

    // 1. 題
    emit(fbase, 0.0, Some(&texts.title), TITLE)?;

    // 2. 飛んできて収まる（最後のコマで全部が元の形）
    for f in 0..fly_frames(k) {
        let mut c = fbase.to_vec();
        for (j, s) in fshapes[..last_fly].iter().enumerate() {
            let Some(i) = fly.iter().position(|&q| q == j) else {
                ft.apply(&mut c, s);
                continue;
            };
            let start = i * FLY_GAP;
            if f < start {
                break;
            }
            let p = ((f - start) as f64 / FLY_MOVE as f64).min(1.0);
            if p >= 1.0 {
                ft.apply(&mut c, s);
            } else {
                let e = 1.0 - (1.0 - p).powi(3);
                let r = rand3(inp.seed, i, 1);
                let (ang, dist) = (r[0] * std::f64::consts::TAU, FLY_OFFSET * long * (0.5 + 0.5 * r[1]));
                let m = Shape { e: s.e.moved(dist * ang.cos() * (1.0 - e), dist * ang.sin() * (1.0 - e), FLY_ROT * (2.0 * r[2] - 1.0) * (1.0 - e)), ..*s };
                ft.apply(&mut c, &m);
            }
        }
        emit(&c, 0.0, Some(&texts.title), 1)?;
    }

    // 3・4. だんだん鮮明に（白黒から色へ）・ヒントで止める
    // 線画から始めるときは、色は下地から（線の区間の後に重ねる）。そうでなければ飛んできた分から
    let k0 = if inp.lines.is_some() { 0 } else { k };
    let mut cur = inp.base.to_vec();
    for s in &inp.shapes[..k0] {
        t.apply(&mut cur, s);
    }
    let mut lcur = fbase.to_vec();
    for s in &fshapes[..last_fly] {
        ft.apply(&mut lcur, s);
    }
    let mut lnext = last_fly;
    let n3: f64 = 3.0 * t.mask.iter().filter(|&&m| m).count() as f64;
    let sse0: f64 = (0..t.w * t.h).filter(|&i| t.mask[i]).map(|i| (0..3).map(|q| (t.px[i * 3 + q] - inp.base[i * 3 + q]).powi(2)).sum::<f64>()).sum();
    let psnr = |sse: f64| 10.0 * (255.0 * 255.0 * n3 / sse.max(1e-9)).log10();
    let mut sse = sse0 + inp.shapes[..k0].iter().map(|s| s.delta).sum::<f64>();
    let (p_k, p_end) = (psnr(sse), psnr(sse0 + inp.shapes.iter().map(|s| s.delta).sum::<f64>()));
    let mut next = k0;
    // ヒントの位置: 既定は HINTS の割合。線画から始めるときは線の区間の終わりと、色の区間の真ん中（切り捨て）
    let hint_at: Vec<usize> = match color {
        None => HINTS.iter().map(|&x| (x * REVEAL as f64).round() as usize).collect(),
        Some(c) => vec![LINES_PART, LINES_PART + (c / 2).max(1)],
    };
    for j in 1..=reveal {
        if let Some(l) = &inp.lines {
            // 線画から始める（GDR-ANIM-003）: 初めの 1/3 は残りの線を置いた順に描き、残りの 2/3 で色が紙から出てきて線が薄れる
            let (fr, sv) = if j <= LINES_PART {
                let upto = last_fly + (l.shapes.len() - last_fly) * j / LINES_PART;
                while lnext < upto {
                    l.t.apply(&mut lcur, &l.shapes[lnext]);
                    lnext += 1;
                }
                (lcur.clone(), 0.0)
            } else {
                let u = (j - LINES_PART) as f64 / (reveal - LINES_PART) as f64;
                let thr = p_k + (p_end - p_k) * u.powf(REVEAL_Q);
                while next < inp.shapes.len() && (psnr(sse) < thr || j == reveal) {
                    t.apply(&mut cur, &inp.shapes[next]);
                    sse += inp.shapes[next].delta;
                    next += 1;
                }
                // 色は白い紙から出てくる。線は掛け算で重ね、だんだん薄れる（最後のコマで消える）
                let s = if j == reveal { 1.0 } else { u.powf(COLOR_EXP) };
                let g = gray(&cur, s);
                let a = (u / COLOR_IN).min(1.0);
                let fade = 1.0 - u;
                ((0..g.len()).map(|q| (255.0 * (1.0 - a) + g[q] * a) * (1.0 - fade * (1.0 - lcur[q] / 255.0))).collect(), 1.0)
            };
            emit(&fr, sv, Some(&texts.title), 1)?;
            if let Some(h) = hint_at.iter().position(|&a| a == j) {
                emit(&fr, sv, texts.hints[h].as_ref(), HINT)?;
            }
            continue;
        }
        let u = j as f64 / REVEAL as f64;
        let thr = p_k + (p_end - p_k) * u.powf(REVEAL_Q);
        while next < inp.shapes.len() && (psnr(sse) < thr || j == REVEAL) {
            t.apply(&mut cur, &inp.shapes[next]);
            sse += inp.shapes[next].delta;
            next += 1;
        }
        let s = if j == REVEAL { 1.0 } else { u.powf(COLOR_EXP) };
        emit(&cur, s, Some(&texts.title), 1)?;
        if let Some(h) = hint_at.iter().position(|&a| a == j) {
            emit(&cur, s, texts.hints[h].as_ref(), HINT)?;
        }
    }

    // 5. 正解は…
    emit(&cur, 1.0, texts.seikai.as_ref(), SEIKAI)?;

    // 6. はじけて飛び散る: 下の絵を下地から写真へ混ぜ、図形を外へずらしながら薄くする
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    for f in 1..=SCATTER {
        let u = f as f64 / SCATTER as f64;
        if f == SCATTER {
            emit(inp.photo, 1.0, None, 1)?;
            break;
        }
        let e = u * u;
        let mut c: Vec<f64> = inp.base.iter().zip(inp.photo).map(|(b, p)| b * (1.0 - u) + p * u).collect();
        for (i, s) in inp.shapes.iter().enumerate() {
            let (sx, sy) = s.e.center();
            let r = rand3(inp.seed, i, 2);
            let (mut dx, mut dy) = (sx - cx, sy - cy);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1.0 {
                let a = r[0] * std::f64::consts::TAU;
                (dx, dy) = (a.cos(), a.sin());
            } else {
                (dx, dy) = (dx / len, dy / len);
            }
            let dist = SCATTER_DIST * long * (0.4 + 0.6 * r[1]) * e;
            let m = Shape { e: s.e.moved(dx * dist, dy * dist, 0.5 * (2.0 * r[2] - 1.0) * e), ..*s };
            t.apply_alpha(&mut c, &m, t.params.alpha * (1.0 - u));
        }
        emit(&c, 1.0, None, 1)?;
    }

    // 答え
    emit(inp.photo, 1.0, texts.answer.as_ref(), ANSWER)?;
    mov.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_sizes_text() {
        assert_eq!(clean_text("a&b<c>\u{1}d\ne"), "a&b<c> d e");
        // 縦長・長い題でも、見積もりの幅は絵の幅を超えない
        for (t, w, h) in [("これは何でしょう？", 450, 800), ("この人は誰でしょう？とても長い題名のクイズ", 800, 450), ("abc", 224, 124)] {
            let fs = font_size(t, w, h);
            let units: f64 = t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum();
            assert!(fs * units <= w as f64 * 0.9 + 1e-9, "{t}");
            assert!(fs <= h as f64 * 0.1 + 1e-9);
        }
        let s = spec(&text_items("A&B\nC", &Screen::new(80, 40, None)));
        assert_eq!(s.lines().count(), 2);
        assert!(s.starts_with("R 0.0 ") && s.contains(" 0 0 0 0.55\n"), "{s}");
        assert!(s.lines().nth(1).unwrap().starts_with("T 40.0 ") && s.ends_with(" 600 255 255 255 1 A&B C\n"), "{s}");
    }

    #[test]
    fn default_words_are_the_old_ones() {
        // 既定の文言は、以前の format!("ヒント {i}") と「正解は…」と文字まで同じ（GDR-IO-015）
        let old: Vec<String> = (1..=HINTS.len()).map(|i| format!("ヒント {i}")).chain(std::iter::once("正解は…".to_string())).collect();
        assert_eq!(DEFAULT_WORDS.to_vec(), old);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn empty_words_have_no_overlay() {
        let w = ["".to_string(), "青い空".to_string(), "".to_string()];
        let t = Texts::render("題", None, &w, &Screen::new(80, 40, None)).unwrap();
        assert!(t.hints[0].is_none() && t.hints[1].is_some() && t.seikai.is_none());
    }

    #[test]
    fn band_goes_below_the_picture() {
        // 縦長の画面では絵のすぐ下の余白、余白がなければ絵の下の端に重ねる
        let s = Screen::new(800, 450, Some((9, 16)));
        assert_eq!(band_top(&s, 80.0), s.image_bottom() as f64);
        let s = Screen::new(800, 450, None);
        assert_eq!(band_top(&s, 80.0), 450.0 - 80.0);
    }

    #[test]
    fn gray_mixes() {
        let c = [200.0, 100.0, 50.0];
        let g0 = gray(&c, 0.0);
        assert!((g0[0] - g0[1]).abs() < 1e-12 && (g0[1] - g0[2]).abs() < 1e-12);
        assert_eq!(gray(&c, 1.0), c.to_vec());
        let g5 = gray(&c, 0.5);
        assert!(g0[0] < g5[0] && g5[0] < c[0]);
    }

    #[test]
    fn frame_counts() {
        assert_eq!(fly_frames(0), 0);
        assert_eq!(fly_frames(30), 29 * FLY_GAP + FLY_MOVE + 1);
        assert_eq!(total_frames(30, None), 45 + 103 + 270 + 90 + 45 + 45 + 45);
        // 線画のクイズの色の区間（GDR-ANIM-004）: 倍率 1 は既定と同じ数、1.5 は 90 コマ増える
        assert_eq!(total_frames(30, Some(color_frames(1.0))), total_frames(30, None));
        assert_eq!(total_frames(30, Some(color_frames(1.5))), total_frames(30, None) + 90);
        assert_eq!(color_frames(1.25), 225);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn renders_text_with_alpha() {
        let o = render_text("テスト", &Screen::new(80, 40, None)).unwrap();
        // 上は透明、下の帯は半透明の黒
        assert_eq!(o.px[0][3], 0);
        let band = o.px[39 * 80 + 2];
        assert!(band[3] > 100 && band[3] < 180 && band[0] < 10, "{band:?}");
    }
}
