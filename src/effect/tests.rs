use super::*;
use crate::geom::Ellipse;

pub fn sh(x: f64, y: f64, r: f64, c: [f64; 3]) -> Shape {
    Shape { e: Geom::Ellipse(Ellipse { x, y, rx: r, ry: r, a: 0.3 }), color: c, delta: 0.0 }
}

pub const PINK: [f64; 3] = [250.0, 220.0, 230.0];

pub fn place(fw: usize, fh: usize) -> Place {
    Place { ox: 0.0, oy: 0.0, scale: 1.0, fw, fh, iw: fw, ih: fh }
}

/// 種類 name を作り、長さ 10・15・23.4 秒で、周期のコマが最初のコマと同じかを確かめる
pub fn loops(name: &str, seeds: &[Seed]) {
    let pl = place(216, 384);
    let base: Vec<u8> = (0..216 * 384 * 3).map(|i| ((i / 3 % 216) * 5 + (i / 3 / 216) * 3 + i % 3 * 40) as u8).collect();
    let inf = info(name).unwrap();
    for len in [10.0, 15.0, 23.4] {
        let o = Opts { len, wind: inf.wind.unwrap_or(180.0), ..Opts::default() };
        let (n, _) = o.frames();
        let c = Ctx { name, seeds, pl, o, region: Region::rect(&pl, inf.rect), colors: default_colors(name), base: &base, at: None };
        let fx = build(&c);
        let a = frame(&base, fx.as_ref(), 0);
        assert!(a == frame(&base, fx.as_ref(), n), "{name} len {len} does not loop");
        // 何か描いている（どこかのコマが背景と違う）
        assert!((0..n).step_by(7).any(|f| frame(&base, fx.as_ref(), f) != base), "{name} len {len} draws nothing");
    }
}

#[test]
fn picks_seeds() {
    // 長い辺 1000 なら大きさ 1.56〜13.54。色は sakura の条件・範囲は inside
    let ss = vec![sh(10.0, 10.0, 5.0, PINK), sh(20.0, 10.0, 1.0, PINK), sh(30.0, 10.0, 20.0, PINK), sh(40.0, 10.0, 5.0, [120.0, 160.0, 140.0]), sh(600.0, 10.0, 5.0, PINK)];
    let v = pick(&ss, |x, _| x < 500.0, None, sakura_color, 1000.0, 0);
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].x, v[0].size), (10.0, 5.0));
    // 色を指定: 48 以内
    let v = pick(&ss, |_, _| true, Some(&[[125.0, 160.0, 140.0]]), sakura_color, 1000.0, 0);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].x, 40.0);
    // 上限で間引く（順は元のまま・種で変わる）
    let many: Vec<Shape> = (0..6000).map(|i| sh(i as f64 * 0.15, 0.0, 5.0, PINK)).collect();
    let a = pick(&many, |_, _| true, None, sakura_color, 1000.0, 1);
    assert_eq!(a.len(), MAX_SEEDS);
    assert!(a.windows(2).all(|w| w[0].x < w[1].x));
    assert_ne!(a, pick(&many, |_, _| true, None, sakura_color, 1000.0, 2));
    // 三角形: 面積の同じ円の半径・いちばん長い辺の向き
    let t = Shape { e: Geom::Tri([(0.0, 0.0), (4.0, 0.0), (0.0, 2.0)]), color: PINK, delta: 0.0 };
    let s = seed_of(&t);
    assert!((s.size - (4.0 / std::f64::consts::PI).sqrt()).abs() < 1e-9);
    assert!((s.angle - (2.0f64).atan2(-4.0)).abs() < 1e-9);
    assert_eq!(parse_colors("f4c6d4, #FFFFFF", "--effect-color ").unwrap(), vec![[244.0, 198.0, 212.0], [255.0; 3]]);
    assert_eq!(parse_colors("f4c6", "--effect-color ").unwrap_err(), "--effect-color の色は rrggbb（16 進 6 桁）をカンマで並べます: f4c6");
    assert!(super::sway_group("zz:amp=1").unwrap_err().starts_with("--effect-sway の組"));
}

#[test]
fn wind_matches_prototype() {
    // θ = 180 で試作の (−風, 重さ)。θ = 0 は左右の鏡、θ = 90 は上へ
    let (vx, vy) = velocity(180.0, 200.0, 50.0);
    assert!((vx + 200.0).abs() < 1e-9 && (vy - 50.0).abs() < 1e-9);
    let (vx, vy) = velocity(0.0, 200.0, 50.0);
    assert!((vx - 200.0).abs() < 1e-9 && (vy - 50.0).abs() < 1e-9);
    let (vx, vy) = velocity(90.0, 200.0, 50.0);
    assert!(vx.abs() < 1e-9 && (vy + 150.0).abs() < 1e-9);
}

#[test]
fn table() {
    // 24 種類・名前は重ならない・降る族と揺らす族は範囲を使わない／揺らす族は色を使わない
    assert_eq!(INFOS.len(), 34);
    for (i, a) in INFOS.iter().enumerate() {
        assert!(INFOS[i + 1..].iter().all(|b| b.name != a.name));
        assert!(!(a.family == Family::Fall && a.region));
        // 揺らす族で色を使うのは sway・motion だけ（動かす図形の色。GDR-ANIM-027・047）
        assert!(!(a.family == Family::Warp && a.color) || matches!(a.name, "sway" | "motion"));
    }
    assert!(info("snow").is_some() && info("hail").is_none());
}

#[test]
fn palettes_from_photo() {
    // 赤 70%・青 25%・灰 5%（鮮やかさが足りない）: 赤と青を取り、3 色に満たない分を補う。赤が先
    let mut px = Vec::new();
    for i in 0..100 {
        px.extend_from_slice(&if i < 70 { [200.0, 30.0, 40.0] } else if i < 95 { [30.0, 60.0, 200.0] } else { [128.0; 3] });
    }
    let p = photo_palette(&px, None, &[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
    assert_eq!(p.len(), 3);
    let (h0, s0, v0) = hsv(p[0]);
    assert!((h0 < 15.0 || h0 > 345.0) && s0 >= 0.55 - 1e-9 && v0 >= 0.75 - 1e-9, "{h0} {s0} {v0}");
    assert!((hsv(p[1]).0 - 230.0).abs() < 20.0);
    assert_eq!(p[2], [1.0, 2.0, 3.0]);
    // 透明な所は数えない
    let op: Vec<bool> = (0..100).map(|i| i >= 70).collect();
    assert!((hsv(photo_palette(&px, Some(&op), &[])[0]).0 - 230.0).abs() < 20.0);
}

#[test]
fn regions() {
    let pl = Place { ox: 10.0, oy: 20.0, scale: 1.0, fw: 100, fh: 100, iw: 80, ih: 60 };
    let r = Region::rect(&pl, (0.0, 0.0, 1.0, 0.5));
    assert_eq!(r.bbox, (10.0, 20.0, 90.0, 50.0));
    assert!(r.inside(15.0, 25.0) && !r.inside(15.0, 55.0) && !r.inside(5.0, 25.0));
    let mut g = Rng(0, 0, 0);
    assert!((0..50).all(|_| {
        let (x, y) = r.sample(&mut g);
        r.inside(x, y)
    }));
}

#[test]
fn writes_all_frames() {
    let pl = place(16, 8);
    let o = Opts { len: 10.0, ..Opts::default() };
    let base = vec![0u8; 16 * 8 * 3];
    let c = Ctx { name: "sakura", seeds: &[], pl, o: o.clone(), region: Region::rect(&pl, ALL), colors: vec![], base: &base, at: None };
    let fx = build(&c);
    let out = write(&base, &pl, fx.as_ref(), &o, 2, crate::movie::mem).unwrap();
    let mdat = u32::from_be_bytes(out[20..24].try_into().unwrap()) as usize;
    assert_eq!(mdat, 8 + 300 * 16 * 8 * 3);
}

/// 透明のコマを地 base に重ねる
fn over(rgba: &[u8], base: &[u8]) -> Vec<u8> {
    rgba.chunks(4).zip(base.chunks(3)).flat_map(|(c, p)| (0..3).map(move |k| (c[k] as f64 * c[3] as f64 / 255.0 + p[k] as f64 * (1.0 - c[3] as f64 / 255.0)).round() as u8)).collect()
}

#[test]
fn alpha_frames() {
    // GDR-ANIM-021: 透明のコマを写真に重ねたものと、写真に描いたコマを比べる
    let pl = place(216, 384);
    let base: Vec<u8> = (0..216 * 384 * 3).map(|i| ((i / 3 % 216) * 5 + (i / 3 / 216) * 3 + i % 3 * 40) as u8).collect();
    let seeds: Vec<Seed> = (0..40).map(|i| seed_of(&sh(10.0 + i as f64 * 5.0, 30.0 + i as f64 * 8.0, 4.0, PINK))).collect();
    let make = |name: &str, dimv: f64| {
        let inf = info(name).unwrap();
        let o = Opts { len: 10.0, wind: inf.wind.unwrap_or(180.0), dim: dimv, ..Opts::default() };
        let mut dimmed = base.clone();
        dim(&mut dimmed, dimv);
        let c = Ctx { name, seeds: &seeds, pl, o: o.clone(), region: Region::rect(&pl, inf.rect), colors: default_colors(name), base: &dimmed, at: None };
        (build(&c), dimmed, o)
    };
    let frames = [0, 37, 150, 299];
    // 半透明の種類（と dim）: 差は最大 4・平均 1 未満
    for (name, dimv) in [("snow", 0.0), ("petals", 0.0), ("confetti", 0.0), ("tornado", 0.0), ("snow", 0.4)] {
        let (fx, dimmed, _) = make(name, dimv);
        let mut drawn = false;
        for f in frames {
            let want = frame(&dimmed, fx.as_ref(), f);
            let a = frame_alpha(fx.as_ref(), base.len(), dimv, f);
            drawn |= a.chunks(4).any(|p| p[3] > 0);
            let d: Vec<i32> = want.iter().zip(&over(&a, &base)).map(|(x, y)| (*x as i32 - *y as i32).abs()).collect();
            let (worst, mean) = (*d.iter().max().unwrap(), d.iter().sum::<i32>() as f64 / d.len() as f64);
            assert!(worst <= 4 && mean < 1.0, "{name} dim {dimv} frame {f}: {worst} {mean}");
        }
        assert!(drawn, "{name} draws nothing");
    }
    // 光る種類に dim 0.5: 光が弱い所（黒の地の結果が 127 以下）は差 1 以内
    for name in ["fireflies", "aurora"] {
        let (fx, dimmed, _) = make(name, 0.5);
        for f in frames {
            let want = frame(&dimmed, fx.as_ref(), f);
            let black = frame(&vec![0u8; base.len()], fx.as_ref(), f);
            let got = over(&frame_alpha(fx.as_ref(), base.len(), 0.5, f), &base);
            for i in (0..want.len()).filter(|&i| black[i / 3 * 3..i / 3 * 3 + 3].iter().all(|&v| v <= 127)) {
                assert!((want[i] as i32 - got[i] as i32).abs() <= 1, "{name} frame {f} at {i}: {} {}", want[i], got[i]);
            }
        }
    }
    // どの種類も: 何かを描く・ループ（コマ 0 と周期のコマが同じ）
    for name in ["bubbles", "moon", "lightning", "fireflies", "snow"] {
        let (fx, _, o) = make(name, 0.0);
        let (n, _) = o.frames();
        assert!((0..n).step_by(5).any(|f| frame_alpha(fx.as_ref(), base.len(), 0.0, f).chunks(4).any(|p| p[3] > 0)), "{name} draws nothing");
        assert_eq!(frame_alpha(fx.as_ref(), base.len(), 0.0, 0), frame_alpha(fx.as_ref(), base.len(), 0.0, n), "{name} does not loop");
    }
    // 式の単体: 黒の地で 0・白の地で 255 なら透明。灰を 50% で重ねたもの
    assert_eq!(matte(&[0, 0, 0], &[255, 255, 255]), vec![0, 0, 0, 0]);
    assert_eq!(matte(&[64, 64, 64], &[191, 191, 191]), vec![128, 128, 128, 128]);
    assert_eq!(matte(&[200, 100, 50], &[200, 100, 50]), vec![200, 100, 50, 255]);
}

#[test]
fn slides_and_loops() {
    // 花びらの組が流れる（GDR-ANIM-026）: 速さを丸めればループがつながる・絵が動く
    let pl = place(216, 384);
    let base: Vec<u8> = (0..216 * 384 * 3).map(|i| ((i / 3 % 216) * 5 + (i / 3 / 216) * 3 + i % 3 * 40) as u8).collect();
    let seeds: Vec<Seed> = (0..40).map(|i| seed_of(&sh(10.0 + i as f64 * 5.0, 30.0 + i as f64 * 8.0, 4.0, PINK))).collect();
    for (dir, len) in [(180.0, 10.0), (45.0, 15.0), (270.0, 23.4)] {
        let o = Opts { len, ..Opts::default() };
        let (n, period) = o.frames();
        let vel = loop_slide(dir, 30.0, 216, 384, period);
        assert!(((vel.0 * period / 432.0).fract().abs() < 1e-9) && ((vel.1 * period / 768.0).fract().abs() < 1e-9) && vel != (0.0, 0.0));
        let c = Ctx { name: "petals", seeds: &seeds, pl, o, region: Region::rect(&pl, ALL), colors: vec![], base: &base, at: None };
        let fx = build_slide(&c, vel);
        assert!(frame(&base, fx.as_ref(), 0) == frame(&base, fx.as_ref(), n), "dir {dir} len {len}");
        assert!(frame(&base, fx.as_ref(), 0) != frame(&base, fx.as_ref(), n / 3));
    }
    assert_eq!(loop_slide(180.0, 0.001, 100, 50, 10.0), (20.0, 0.0));
}

#[test]
fn dims() {
    let mut b = vec![200u8, 100, 0];
    dim(&mut b, 0.25);
    assert_eq!(b, vec![150, 75, 0]);
}

/// sway・motion の透明（GDR-ANIM-057）: 絵の画素に重みを付け、絵の外は透明
#[test]
fn masked_puts_weights() {
    let pl = Place { ox: 1.0, oy: 0.0, scale: 1.0, fw: 4, fh: 2, iw: 2, ih: 2 };
    let rgb: Vec<u8> = (0..4 * 2 * 3).map(|i| i as u8).collect();
    let f = masked(&rgb, &pl, &[1.0, 0.5, 0.0, 1.0]);
    assert_eq!(f.len(), 4 * 2 * 4);
    // 余白の列（x = 0・3）は透明
    assert_eq!((&f[0..4], &f[12..16]), (&[0u8; 4][..], &[0u8; 4][..]));
    // 絵の (0, 0) は画面の (1, 0)。色はそのまま・不透明度は重み
    assert_eq!(&f[4..8], &[3, 4, 5, 255]);
    assert_eq!(&f[8..12], &[6, 7, 8, 128]);
    // 重み 0 は色も 0
    assert_eq!(&f[(4 + 1) * 4..(4 + 2) * 4], &[0u8; 4]);
}
