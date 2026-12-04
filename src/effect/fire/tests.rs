use super::*;
use crate::effect::Opts;

fn set(args: &[(&str, &str)]) -> Params {
    let mut s = defaults();
    for (k, v) in args {
        let mut it = std::iter::once(v.to_string());
        assert!(s.take(&format!("{PREFIX}{k}"), &mut it).unwrap());
    }
    Params::from(&s)
}

#[test]
fn end_and_spread() {
    let p = Params::default();
    // 既定で終わりはちょうど 4 秒
    assert!((p.end() - 4.0).abs() < 1e-9, "{}", p.end());
    assert!((p.spread(15.0) - 9.5).abs() < 1e-9);
    let q = set(&[("burn", "3"), ("char", "5"), ("fade", "3")]);
    assert!((q.end() - 11.5).abs() < 1e-9);
    assert!(q.plan(1, Some(10.0)).is_err());
}

#[test]
fn spread_sets_speed() {
    // 燃え広がる時間を付けると、長さを付けなければ合わせる・付けたら足りるか確かめる。いちばん遅い画素は hold + spread
    let len = |p: &Params, n: usize, g: Option<f64>| p.plan(n, g).map(|x| x.1);
    let p = set(&[("spread", "20")]);
    assert_eq!(len(&p, 1, None).unwrap(), 25.5);
    assert!(len(&p, 1, Some(25.0)).is_err() && len(&p, 1, Some(30.0)).unwrap() == 30.0);
    assert_eq!(len(&set(&[("spread", "3")]), 1, None).unwrap(), 10.0);
    // 上限は段の数によらず 180 秒（GDR-ANIM-032）
    assert!(len(&set(&[("spread", "55")]), 1, None).unwrap() == 60.5 && len(&set(&[("spread", "55")]), 4, None).is_err());
    assert!(len(&Params::default(), 1, None).unwrap() == 15.0 && len(&Params::default(), 1, Some(30.0)).unwrap() == 30.0);
    let total = 30.0;
    let f = Front::new(60, 40, (30.0, 36.0), 90.0, &p, 1, total);
    let hi = f.tc.iter().cloned().fold(0.0, f64::max);
    assert!(hi <= p.hold + 20.0 + 1e-9 && hi > p.hold + 20.0 - p.rough - 0.01 && hi <= total - p.end(), "{hi}");
}

#[test]
fn stage_plan() {
    // 段の表: [hold][S][E] を並べる・足りない段は最後の値・長さの決め方 3 通り
    let d = Params::default();
    let (st, l) = d.plan(1, None).unwrap();
    assert!(st == vec![(1.5, 9.5)] && l == 15.0);
    let (st, l) = d.plan(3, None).unwrap();
    assert!(l == 45.0 && st.iter().all(|s| (s.1 - 9.5).abs() < 1e-9) && (st[1].0 - (1.5 + 9.5 + 4.0 + 1.5)).abs() < 1e-9);
    let p = set(&[("spread", "25,15"), ("hold", "1,2")]);
    let (st, l) = p.plan(3, None).unwrap();
    assert_eq!(st, vec![(1.0, 25.0), (1.0 + 25.0 + 4.0 + 2.0, 15.0), (32.0 + 15.0 + 4.0 + 2.0, 15.0)]);
    assert!((l - (st[2].0 + 15.0 + 4.0)).abs() < 1e-9);
    let (st, l) = d.plan(2, Some(40.0)).unwrap();
    assert!(l == 40.0 && (st[0].1 - (40.0 - 3.0 - 8.0) / 2.0).abs() < 1e-9);
    assert!(d.plan(3, Some(20.0)).is_err());
}

#[test]
fn stages_frames() {
    // 段: 段 2 の火の前は 1 枚目の絵で止まり、最後のコマは最後の絵。1 段目の始めは写真
    let (w, h) = (40, 30);
    let l0: Vec<f64> = (0..w * h * 3).map(|i| (i % 200) as f64).collect();
    let (l1, l2) = (vec![60.0; w * h * 3], vec![200.0; w * h * 3]);
    let p = set(&[("spread", "4"), ("hold", "1")]);
    let (plan, len) = p.plan(2, None).unwrap();
    let o = Opts { len, ..Opts::default() };
    let (n, total) = o.frames();
    let scr = Screen::new(w, h, None);
    let fr: Vec<Front> = plan.iter().enumerate().map(|(k, &(st, sp))| Front::new(w, h, (20.0, 27.0), 90.0, &p.stage(st, sp), k as u64, total)).collect();
    let layers = [&l0, &l1, &l2];
    let stages = (0..2).map(|k| Wildfire::new(&fr[k], layers[k], layers[k + 1].clone(), scr, &p.stage(plan[k].0, plan[k].1), [255.0, 140.0, 40.0], 90.0, 1.0, k as u64)).collect();
    let ends = plan.iter().map(|&(st, sp)| st + sp + p.end()).collect();
    let fx = Stages::new(stages, ends, 1.0);
    let at = |t: f64| {
        let mut b = vec![0u8; scr.fw * scr.fh * 3];
        fx.draw(&mut b, t);
        b
    };
    assert!(at(0.0) == scr.render(&l0));
    assert!(at(plan[1].0 - 0.05) == scr.render(&l1));
    assert!(at((n - 1) as f64 / 30.0) == scr.render(&l2));
    assert!(fx.stages[1].fade_in.is_none());
}

#[test]
fn overlap_plan_and_frames() {
    // 重ね: 次の火を overlap 秒早め、長さもその分短い。早めすぎ（前の火から 1 秒未満）は誤り
    let p = set(&[("spread", "10"), ("hold", "1"), ("overlap", "8")]);
    let (plan, len) = p.plan(2, None).unwrap();
    assert!((plan[1].0 - (1.0 + 10.0 + 4.0 + 1.0 - 8.0)).abs() < 1e-9 && (len - (plan[1].0 + 10.0 + 4.0)).abs() < 1e-9);
    assert!(set(&[("spread", "10"), ("overlap", "15")]).plan(2, None).is_err());
    let (pl, l) = set(&[("overlap", "6")]).plan(2, Some(30.0)).unwrap();
    assert!(l == 30.0 && (pl[0].1 - (30.0 - 3.0 - 8.0 + 6.0) / 2.0).abs() < 1e-9);
    // 前の段が燃えている間に次の段が燃え始め、前の段の燃え尽きた所には次の段の絵が見える
    let (w, h) = (40, 30);
    let l0 = vec![30.0; w * h * 3];
    let (l1, l2) = (vec![60.0; w * h * 3], vec![200.0; w * h * 3]);
    let p = set(&[("spread", "4"), ("hold", "1"), ("overlap", "7"), ("smoke", "0"), ("sparks", "0"), ("flame", "0"), ("glow", "0"), ("bloom", "0"), ("haze", "0"), ("ignite", "0"), ("ash", "0")]);
    let (plan, len) = p.plan(2, None).unwrap();
    let o = Opts { len, ..Opts::default() };
    let (n, total) = o.frames();
    let scr = Screen::new(w, h, None);
    let fr: Vec<Front> = plan.iter().enumerate().map(|(k, &(st, sp))| Front::new(w, h, (20.0, 27.0), 90.0, &p.stage(st, sp), k as u64, total)).collect();
    let layers = [&l0, &l1, &l2];
    let stages = (0..2).map(|k| Wildfire::new(&fr[k], layers[k], layers[k + 1].clone(), scr, &p.stage(plan[k].0, plan[k].1), [255.0, 140.0, 40.0], 90.0, 1.0, k as u64)).collect();
    let ends: Vec<f64> = plan.iter().map(|&(st, sp)| st + sp + p.end()).collect();
    assert!(plan[1].0 < ends[0]);
    let fx = Stages::new(stages, ends.clone(), 1.0);
    assert!(fx.stages[1].fade_in == Some(1.0));
    let t = plan[1].0 + 1.3;
    assert!(t < ends[0]);
    let mut b = vec![0u8; scr.fw * scr.fh * 3];
    fx.draw(&mut b, t);
    let next = fx.stages[1].picture(t, None);
    let done = (0..w * h).filter(|&i| t - fr[0].tc[i] > p.burn + p.char_ + p.fade).collect::<Vec<_>>();
    let unburnt = (0..w * h).filter(|&i| fr[0].tc[i] > t + p.heat).collect::<Vec<_>>();
    assert!(!done.is_empty() && !unburnt.is_empty());
    // 段 2 の画素で、まだ写真（60）でないものが前の段の燃え尽きた所に見える
    assert!(done.iter().all(|&i| (0..3).all(|q| b[i * 3 + q] as f64 == next[i * 3 + q].round())));
    assert!(done.iter().any(|&i| next[i * 3] != 60.0));
    assert!(unburnt.iter().all(|&i| b[i * 3] == 30));
    let mut last = vec![0u8; scr.fw * scr.fh * 3];
    fx.draw(&mut last, (n - 1) as f64 / 30.0);
    assert!(last == scr.render(&l2));
}

/// 燃えている最中のコマの値（FNV-1a。GDR-ANIM-033 の前の見た目の控え。ちらつき 0 で同じになる）
fn look_hashes(extra: &[(&str, &str)]) -> Vec<u64> {
    look_at(extra, &[1.5, 2.5, 4.0])
}

/// まわりへの効き（GDR-ANIM-034）を全部なしにする値
const QUIET: [(&str, &str); 5] = [("glow", "0"), ("bloom", "0"), ("haze", "0"), ("ignite", "0"), ("ash", "0")];

fn look_at(extra: &[(&str, &str)], times: &[f64]) -> Vec<u64> {
    let (w, h) = (64, 48);
    let photo: Vec<f64> = (0..w * h * 3).map(|i| ((i * 7) % 230) as f64).collect();
    let under = vec![90.0; w * h * 3];
    let mut args = vec![("spread", "4"), ("hold", "0.5")];
    args.extend_from_slice(extra);
    let p = set(&args);
    let scr = Screen::new(w, h, None);
    let f = Front::new(w, h, (32.0, 44.0), 70.0, &p.stage(0.5, 4.0), 3, 10.0);
    let fx = Wildfire::new(&f, &photo, under, scr, &p.stage(0.5, 4.0), [255.0, 140.0, 40.0], 70.0, 1.0, 3);
    times
        .iter()
        .map(|&t| {
            let mut b = vec![0u8; scr.fw * scr.fh * 3];
            fx.draw(&mut b, t);
            b.iter().fold(0xcbf29ce484222325u64, |h, &v| (h ^ v as u64).wrapping_mul(0x100000001b3))
        })
        .collect()
}

#[test]
fn flame_colors() {
    // 色の組の解決（GDR-ANIM-033）: natural は渡した色・組の色・直接の指定が優先・auto は組から・足りない段は最後の値
    let nat = [255.0, 140.0, 40.0];
    let d = Params::default().colors(nat);
    assert!(d.flame == nat && d.deep == nat.map(|c| c * 0.45) && d.core == core_of(nat) && !d.rainbow);
    let p = set(&[("palette", "natural,blue"), ("core-color", "auto,ffffff"), ("deep-color", "102030")]);
    let (c0, c1, c2) = (p.clone().nth(0).colors(nat), p.clone().nth(1).colors(nat), p.clone().nth(2).colors(nat));
    assert!(c0.flame == nat && c0.core == core_of(nat) && c0.deep == [16.0, 32.0, 48.0]);
    assert!(c1.flame == [60.0, 140.0, 255.0] && c1.core == [255.0; 3] && c1 == c2);
    assert!(set(&[("palette", "rainbow")]).colors(nat).rainbow);
    // 寿命で終わりの長さが延びる
    assert!(set(&[("smoke-life", "6")]).end() > Params::default().end());
    // ちらつき・突風・色を変えるとコマが変わる。rainbow は場所で色が変わる
    let base = look_hashes(&[("flicker", "0")]);
    for extra in [vec![("flicker", "0.5")], vec![("gust", "1"), ("flicker", "0")], vec![("palette", "rainbow"), ("flicker", "0")], vec![("cool", "1"), ("flicker", "0")], vec![("tint", "1"), ("flicker", "0")], vec![("rise", "500"), ("flicker", "0")]] {
        assert_ne!(look_hashes(&extra), base, "{extra:?}");
    }
}

#[test]
fn surroundings() {
    // まわりへの効き（GDR-ANIM-034）: 1 つずつ付けるとコマが変わる。火が付く瞬間は火の直後のコマで見る
    fn q<'a>(more: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        let mut v: Vec<(&str, &str)> = QUIET.iter().filter(|(k, _)| !more.iter().any(|(m, _)| m == k)).cloned().collect();
        v.extend_from_slice(more);
        v
    }
    let base = look_hashes(&q(&[]));
    for one in ["glow", "bloom", "haze", "ash"] {
        assert_ne!(look_hashes(&q(&[(one, "1")])), base, "{one}");
    }
    let at0 = look_at(&q(&[]), &[0.6]);
    assert_ne!(look_at(&q(&[("ignite", "1")]), &[0.6]), at0);
    assert_ne!(look_at(&q(&[("ignite-shake", "20")]), &[0.52]), look_at(&q(&[]), &[0.52]));
    // 既定の E は 4 秒のまま・灰の寿命で延びる
    assert!(Params::default().end() == 4.0 && set(&[("ash-life", "4")]).end() > 4.0);
    // 熱の場: 燃えている升のそばで 1 に近く、遠くで 0
    let mut g = vec![0.0; 40 * 40];
    for y in 0..40 {
        g[y * 40 + 5] = 1.0;
    }
    let hf = Heat::new(g, 40, 40, 8, 4);
    let (a, b, c) = (hf.at(5.5 * 8.0, 160.0), hf.at(30.0 * 8.0, 160.0), hf.at(8.5 * 8.0, 160.0));
    assert!(a > 0.9 && b == 0.0 && c > 0.2 && c < a, "{a} {b} {c}");
    // 照り返しは燃えた後の所（下のもの）に掛からない: 照り返しだけ付けても、燃え尽きたコマは下のもの
    let (w, h) = (48, 32);
    let photo = vec![120.0; w * h * 3];
    let p = set(&q(&[("glow", "2")]));
    let f = Front::new(w, h, (24.0, 28.0), 90.0, &p.stage(0.5, 3.0), 1, 10.0);
    let fx = Wildfire::new(&f, &photo, vec![50.0; w * h * 3], Screen::new(w, h, None), &p.stage(0.5, 3.0), [255.0, 140.0, 40.0], 90.0, 1.0, 1);
    let pic = fx.picture(3.0, None);
    let i = 28 * w + 24;
    assert!(f.tc[i] + p.burn + p.char_ + p.fade < 3.0 && pic[i * 3] == 50.0);
    assert!(f.ignitions[0].3 && f.ignitions[0].2 == 0.5);
}

#[test]
fn paper_style() {
    // 紙の型（GDR-ANIM-035）: 書かなかった値は組の値・書いた値が優先（forest の既定と同じ値でも）・E は 4 秒のまま
    let paper = set(&[("style", "paper")]);
    let mut all: Vec<(&str, &str)> = PAPER.to_vec();
    all.push(("style", "paper"));
    assert_eq!(paper, set(&all));
    // 組の 18 の値を全部書いた forest と、型のほかは同じ
    let f = set(PAPER);
    assert!(!f.paper && paper.paper && Params { paper: true, ..f } == paper);
    assert_eq!(set(&[("style", "paper"), ("burn", "0.45")]).burn, 0.45);
    assert!(paper.end() == 4.0 && paper.spots == 0);
    // 焦げの値でコマが変わる
    assert_ne!(look_hashes(&[("scorch", "0.9")]), look_hashes(&[]));
}

#[test]
fn look_unchanged() {
    assert_eq!(look_hashes(&[[("flicker", "0")].as_slice(), &QUIET].concat()), vec![18380196959126940402, 3051585032570186980, 4976567531724974642]);
}

#[test]
fn round_without_fuel_wind() {
    // むら・風・飛び火なしでは升の時刻 ÷ 距離が 1〜1.03 倍（16 方向）
    let p = set(&[("fuel", "0"), ("bias", "0"), ("spots", "0"), ("rough", "0")]);
    let (w, h) = (400, 300);
    let f = Front::new(w, h, (200.0, 150.0), 90.0, &p, 1, 15.0);
    let (cs, nx, ny) = f.cells();
    let (gx, gy) = (200 / cs, 150 / cs);
    let k = f.cell.iter().cloned().fold(0.0, f64::max) - p.hold;
    let far = (0..nx * ny).map(|i| ((i % nx) as f64 - gx as f64).hypot((i / nx) as f64 - gy as f64)).fold(0.0, f64::max);
    let mut ratios = Vec::new();
    for i in 0..nx * ny {
        let d = ((i % nx) as f64 - gx as f64).hypot((i / nx) as f64 - gy as f64);
        if d > 5.0 {
            ratios.push((f.cell[i] - p.hold) / k / (d / far));
        }
    }
    let (lo, hi) = ratios.iter().fold((f64::MAX, 0.0f64), |(a, b), &r| (a.min(r), b.max(r)));
    assert!(hi / lo < 1.03 + 1e-9, "{lo} {hi}");
}

#[test]
fn wind_and_spots_and_ends() {
    let (w, h) = (200, 120);
    // 風下（上へ）が風上より先
    let p = set(&[("fuel", "0"), ("spots", "0"), ("rough", "0"), ("bias", "0.6")]);
    let f = Front::new(w, h, (100.0, 60.0), 90.0, &p, 3, 15.0);
    assert!(f.time_at(100.0, 20.0) < f.time_at(100.0, 100.0));
    // 同じ種で同じ・違う種で違う
    let d = Params::default();
    let a = Front::new(w, h, (100.0, 108.0), 90.0, &d, 5, 15.0);
    let b = Front::new(w, h, (100.0, 108.0), 90.0, &d, 5, 15.0);
    let c = Front::new(w, h, (100.0, 108.0), 90.0, &d, 6, 15.0);
    assert!(a.tc == b.tc && a.tc != c.tc);
    // 両端: いちばん早いのは hold・いちばん遅い画素は T − E まで（10 秒と 30 秒・値の端でも）
    for (len, q) in [(10.0, d.clone()), (30.0, d.clone()), (30.0, set(&[("fuel", "0.9"), ("bias", "0.9"), ("spots", "10"), ("heat", "0"), ("char", "0")]))] {
        for at in [(0.0, 0.0), (w as f64, h as f64), (100.0, 108.0)] {
            let f = Front::new(w, h, at, 0.0, &q, 9, len);
            let lo = f.cell.iter().cloned().fold(f64::MAX, f64::min);
            let hi = f.tc.iter().cloned().fold(0.0, f64::max);
            assert!((lo - q.hold).abs() < 1e-9 && hi <= len - q.end() + 1e-9 && f.tc.iter().all(|t| t.is_finite()), "{len} {at:?} {lo} {hi}");
        }
    }
}

#[test]
fn spots_not_later() {
    // 飛び火を足した表は、どの升も本火だけの表より遅くない（伸び縮みの前の時刻で）
    let (w, h) = (240, 160);
    let d = Params::default();
    let a = Front::new(w, h, (120.0, 150.0), 90.0, &d, 2, 15.0);
    let b = Front::new(w, h, (120.0, 150.0), 90.0, &Params { spots: 0, ..d.clone() }, 2, 15.0);
    assert!(a.spots >= 1 && b.spots == 0);
    let raw = |f: &Front, i: usize| (f.cell[i] - d.hold) / f.scale;
    assert!((0..a.cell.len()).all(|i| raw(&a, i) <= raw(&b, i) + 1e-9));
    assert!((0..a.cell.len()).any(|i| raw(&a, i) < raw(&b, i) - 1e-6));
}

fn frames(fx: &Wildfire, scr: Screen, fs: &[usize]) -> Vec<Vec<u8>> {
    fs.iter()
        .map(|&f| {
            let mut b = vec![0u8; scr.fw * scr.fh * 3];
            fx.draw(&mut b, f as f64 / 30.0);
            b
        })
        .collect()
}

#[test]
fn starts_photo_ends_under() {
    let (w, h) = (80, 50);
    let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
    let under = vec![10.0; w * h * 3];
    for (len, p, aspect) in [(10.0, Params::default(), None), (10.0, set(&[("style", "paper")]), None), (30.0, set(&[("heat", "2"), ("burn", "3"), ("smoke", "3"), ("sparks", "3"), ("flame", "3")]), Some((9, 16)))] {
        let o = Opts { len, ..Opts::default() };
        let (n, total) = o.frames();
        let scr = Screen::new(w, h, aspect);
        let f = Front::new(w, h, (40.0, 45.0), 90.0, &p, 4, total);
        let fx = Wildfire::new(&f, &photo, under.clone(), scr, &p, [255.0, 140.0, 40.0], 90.0, 1.0, 4);
        let v = frames(&fx, scr, &[0, n - 1]);
        assert!(v[0] == scr.render(&photo), "len {len}");
        assert!(v[1] == scr.render(&under), "len {len}");
        // 燃え尽きた画素は、その後どのコマでも下のもの
        let t0 = f.tc[0] + p.burn + p.char_ + p.fade;
        for t in [t0 + 0.01, t0 + 0.5] {
            if t < total {
                assert_eq!(fx.at(&fx.under, 0, 0, 0, t), [10.0; 3]);
            }
        }
    }
}

#[test]
fn alpha_matches() {
    // 透明: 炎・火の粉なしなら下のものに重ねると付けないときと合う。ありなら暗い側にだけずれる（煙の丸めの分は許す）
    let (w, h) = (64, 40);
    let photo: Vec<f64> = (0..w * h * 3).map(|i| ((i * 37) % 251) as f64).collect();
    let under: Vec<f64> = (0..w * h * 3).map(|i| ((i * 11) % 200 + 30) as f64).collect();
    let scr = Screen::new(w, h, Some((16, 9)));
    let o = Opts { len: 10.0, ..Opts::default() };
    let (n, total) = o.frames();
    // 煙は半透明の円を何枚も重ね、そのたびに 8 ビットに丸めるので、許しを 6 にする（丸めの積み重ね。式は 1 次）
    // 陽炎は透けた所の下を揺らさないので、模様の下では haze 0、一様な下で haze あり（GDR-ANIM-034）
    let flat: Vec<f64> = vec![120.0; w * h * 3];
    for (exact, tol, p, uni) in [
        (true, 3, set(&[("flame", "0"), ("sparks", "0"), ("smoke", "0"), ("haze", "0"), ("ash", "0")]), false),
        (true, 6, set(&[("flame", "0"), ("sparks", "0"), ("haze", "0")]), false),
        (true, 6, set(&[("flame", "0"), ("sparks", "0"), ("haze", "2"), ("char", "0")]), true),
        (false, 3, set(&[("haze", "0")]), false),
    ] {
        let under = if uni { &flat } else { &under };
        let f = Front::new(w, h, (32.0, 36.0), 90.0, &p, 7, total);
        let mk = |u: Vec<f64>| Wildfire::new(&f, &photo, u, scr, &p, [255.0, 140.0, 40.0], 90.0, 1.0, 7);
        let (fx, fb, fw) = (mk(under.clone()), mk(vec![0.0; w * h * 3]).with_margin([0.0; 3]), mk(vec![255.0; w * h * 3]).with_margin([255.0; 3]));
        let len = scr.fw * scr.fh * 3;
        for fr in [0usize, 60, 100, 150, 200, n - 1] {
            let (mut a, mut b, mut c) = (vec![0u8; len], vec![0u8; len], vec![0u8; len]);
            let t = fr as f64 / 30.0;
            fx.draw(&mut a, t);
            fb.draw(&mut b, t);
            fw.draw(&mut c, t);
            let m = super::super::matte(&b, &c);
            let mut opaque = 0;
            for y in 0..h {
                for x in 0..w {
                    let i = (y + scr.oy) * scr.fw + x + scr.ox;
                    let px = &m[i * 4..i * 4 + 4];
                    opaque += (px[3] == 255) as usize;
                    for k in 0..3 {
                        let v = (px[k] as f64 * px[3] as f64 / 255.0 + under[(y * w + x) * 3 + k] * (1.0 - px[3] as f64 / 255.0)).round() as i32;
                        let d = v - a[i * 3 + k] as i32;
                        if exact {
                            assert!(d.abs() <= tol, "frame {fr}: {d}");
                        } else {
                            assert!(d <= tol + 3, "frame {fr}: {d}");
                        }
                    }
                }
            }
            if fr == 0 {
                assert_eq!(opaque, w * h);
            }
            if fr == n - 1 {
                assert!(m.chunks(4).all(|p| p[3] == 0));
            }
        }
    }
}

#[test]
fn small_and_edges() {
    // 小さい絵・端の火・値の端でも落ちない
    for (w, h) in [(3, 2), (60, 40)] {
        for at in [(0.0, 0.0), (w as f64, h as f64)] {
            let p = set(&[("fuel", "0.9"), ("bias", "0.9"), ("spots", "10"), ("heat", "0"), ("char", "0"), ("flame", "0"), ("smoke", "0"), ("sparks", "0")]);
            let f = Front::new(w, h, at, 270.0, &p, 1, 15.0);
            assert!(f.tc.iter().all(|t| t.is_finite()));
            let scr = Screen::new(w, h, None);
            let photo = vec![100.0; w * h * 3];
            let fx = Wildfire::new(&f, &photo, vec![0.0; w * h * 3], scr, &p, [255.0, 140.0, 40.0], 270.0, 1.0, 1);
            let _ = frames(&fx, scr, &[0, 100, 449]);
        }
    }
}
