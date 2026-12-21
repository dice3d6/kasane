use super::*;

/// 点 (px, py) が図形の内側か（楕円は式、多角形は辺ごとの外積の符号）
fn inside(g: &Geom, px: f64, py: f64) -> bool {
    let poly = |v: &[(f64, f64)]| {
        let cr: Vec<f64> = (0..v.len())
            .map(|i| {
                let (a, b) = (v[i], v[(i + 1) % v.len()]);
                (b.0 - a.0) * (py - a.1) - (b.1 - a.1) * (px - a.0)
            })
            .collect();
        cr.iter().all(|&v| v >= 0.0) || cr.iter().all(|&v| v <= 0.0)
    };
    match g {
        Geom::Ellipse(e) => {
            let (c, s) = (e.a.cos(), e.a.sin());
            let (dx, dy) = (px - e.x, py - e.y);
            let u = (dx * c + dy * s) / e.rx;
            let v = (-dx * s + dy * c) / e.ry;
            u * u + v * v <= 1.0
        }
        Geom::Rect(e) => poly(&e.corners()),
        Geom::Tri(p) => poly(p),
        Geom::Glyph { .. } => unreachable!("数字は digit_cover_matches_fine_sampling で確かめる"),
    }
}

/// 基準 1: 画素を 64×64 の点に分けて、内側の点の割合を数える
fn cover_points(t: &Target, g: &Geom) -> std::collections::HashMap<usize, f64> {
    let b = g.bbox();
    let mut out = std::collections::HashMap::new();
    for y in (b[1].floor().max(0.0) as usize)..(b[3].ceil().max(0.0) as usize).min(t.h) {
        for x in (b[0].floor().max(0.0) as usize)..(b[2].ceil().max(0.0) as usize).min(t.w) {
            let mut n = 0;
            for j in 0..64 {
                for i in 0..64 {
                    if inside(g, x as f64 + (i as f64 + 0.5) / 64.0, y as f64 + (j as f64 + 0.5) / 64.0) {
                        n += 1;
                    }
                }
            }
            if n > 0 && t.mask[y * t.w + x] {
                out.insert((y * t.w + x) * 3, n as f64 / 4096.0);
            }
        }
    }
    out
}

/// 基準 2: 線を 64 本にして、線ごとの区間の重なりの長さで数える（区間の計算そのものの確かめ）
fn cover_lines(t: &Target, g: &Geom) -> std::collections::HashMap<usize, f64> {
    let prep = Prep::new(g);
    let b = g.bbox();
    let mut out = std::collections::HashMap::new();
    for y in (b[1].floor().max(0.0) as usize)..(b[3].ceil().max(0.0) as usize).min(t.h) {
        for x in 0..t.w {
            let mut w = 0.0;
            for j in 0..64 {
                if let Some((lo, hi)) = prep.interval(y as f64 + (j as f64 + 0.5) / 64.0) {
                    w += (hi.min(x as f64 + 1.0) - lo.max(x as f64)).max(0.0);
                }
            }
            if w > 0.0 && t.mask[y * t.w + x] {
                out.insert((y * t.w + x) * 3, w / 64.0);
            }
        }
    }
    out
}

fn target(w: usize, h: usize, f: impl Fn(usize, usize, usize) -> f64, alpha: f64) -> Target {
    let px = (0..w * h * 3).map(|i| f((i / 3) % w, (i / 3) / w, i % 3)).collect();
    Target { w, h, px, mask: vec![true; w * h], params: Params { alpha, ..Params::default() }, palette: Vec::new(), digit: None }
}

fn rand_ellipse(r: &mut Rng, w: usize, h: usize) -> Geom {
    let e = Ellipse {
        x: r.f() * (w as f64 + 40.0) - 20.0,
        y: r.f() * (h as f64 + 40.0) - 20.0,
        rx: 0.5 + r.f() * 60.0 * r.f() * r.f(),
        ry: 0.5 + r.f() * 60.0 * r.f() * r.f(),
        a: r.f() * 2.0 * PI,
    };
    // 3 回に 1 回ずつ、楕円・長方形・三角形（はみ出し・細い形・水平な辺を含む）
    match r.n(3) {
        0 => Geom::Ellipse(e),
        1 => Geom::Rect(e),
        _ => {
            let mut p = [(0.0, 0.0); 3];
            for q in &mut p {
                *q = (e.x + (r.f() - 0.5) * 80.0 * r.f(), e.y + (r.f() - 0.5) * 80.0 * r.f());
            }
            if r.n(4) == 0 {
                p[1].1 = p[0].1;
            }
            Geom::Tri(p)
        }
    }
}

#[test]
fn coverage_matches_reference() {
    let mut t = target(120, 90, |_, _, _| 0.0, 0.5);
    let mut r = Rng::new(7);
    for i in 0..t.mask.len() {
        t.mask[i] = r.n(5) != 0;
    }
    let (mut sum, mut cnt) = (0.0, 0usize);
    for _ in 0..300 {
        let g = rand_ellipse(&mut r, t.w, t.h);
        let (pts, lines) = (cover_points(&t, &g), cover_lines(&t, &g));
        // 線 64 本は副標本 64×64 と 0.04 以内（区間の計算が正しい）
        for (i, &w) in &lines {
            assert!((w - pts.get(i).copied().unwrap_or(0.0)).abs() <= 0.04, "{g:?} {i} {w}");
        }
        // S 本の線は 64 本と 1/S 以内
        let mut got = std::collections::HashMap::new();
        t.cover(&g, |i, w| {
            got.insert(i, w);
        });
        for (i, &w) in &got {
            let l = lines.get(i).copied().unwrap_or(0.0);
            assert!((w - l).abs() <= 1.0 / SUB as f64 + 1e-9, "{g:?} {i} {w} {l}");
            sum += w - l;
            cnt += 1;
        }
        for (i, &l) in &lines {
            if !got.contains_key(i) {
                assert!(l <= 1.0 / SUB as f64 + 1e-9);
            }
        }
    }
    // 片寄りがない
    assert!((sum / cnt as f64).abs() < 0.01, "{}", sum / cnt as f64);
}

#[test]
fn eval_matches_direct() {
    let mut r = Rng::new(11);
    let noise: Vec<f64> = (0..120 * 90 * 3).map(|_| r.f() * 255.0).collect();
    for alpha in [0.5, 0.1, 0.333, 1.0] {
        // 雑音 / 平らな面 / 今の絵が元に近い / 色が切り詰められる
        let cases: Vec<(Target, Vec<f64>)> = vec![
            (target(120, 90, |x, y, c| noise[(y * 120 + x) * 3 + c], alpha), vec![128.0; 120 * 90 * 3]),
            (target(120, 90, |_, _, c| 90.0 + c as f64, alpha), vec![87.0; 120 * 90 * 3]),
            (target(120, 90, |x, y, c| noise[(y * 120 + x) * 3 + c], alpha), noise.iter().map(|v| v + 0.5).collect()),
            (target(120, 90, |x, _, _| if x % 2 == 0 { 255.0 } else { 0.0 }, alpha), vec![250.0; 120 * 90 * 3]),
        ];
        for (t, cur) in &cases {
            for _ in 0..200 {
                let g = rand_ellipse(&mut r, t.w, t.h);
                let s = t.eval(cur, g);
                let mut px = Vec::new();
                t.cover(&g, |i, w| px.push((i, w)));
                // 2 回目の走査: 色 col で置いたときの Δ を直接数える
                let direct = |col: [f64; 3]| {
                    let mut d = 0.0;
                    for &(i, w) in &px {
                        for k in 0..3 {
                            let a = t.px[i + k] - cur[i + k];
                            let b = t.px[i + k] - (cur[i + k] + alpha * w * (col[k] - cur[i + k]));
                            d += b * b - a * a;
                        }
                    }
                    d
                };
                let d0 = direct(s.color);
                let n = px.len() as f64;
                assert!((s.delta - d0).abs() <= 1e-9 * d0.abs() + 1e-11 * n * 255.0 * 255.0 + 1e-9, "{s:?} {d0}");
                // 色は最適（0〜255 の中で少しずらすと悪くなる）
                for k in 0..3 {
                    for dv in [-0.5, 0.5] {
                        let mut c = s.color;
                        c[k] = (c[k] + dv).clamp(0.0, 255.0);
                        assert!(direct(c) >= d0 - 1e-6 * d0.abs().max(1.0), "{s:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn palette_color_minimizes_delta() {
    // パレットのとき、選んだ色は全色の中で Δ が最小で、Δ は apply の前後の差と一致する
    let mut r = Rng::new(21);
    let mut t = target(80, 60, |x, y, c| ((x * 7 + y * 3 + c * 50) % 256) as f64, 0.7);
    t.palette = vec![[10.0, 20.0, 30.0], [200.0, 40.0, 90.0], [128.0, 128.0, 128.0], [250.0, 250.0, 10.0]];
    let mut cur = vec![100.0; 80 * 60 * 3];
    for _ in 0..100 {
        let g = rand_ellipse(&mut r, t.w, t.h);
        let s = t.eval(&cur, g);
        if s.delta == 0.0 {
            continue;
        }
        assert!(t.palette.contains(&s.color));
        for p in &t.palette {
            assert!(t.eval_with(&cur, g, Some(*p)).delta >= s.delta - 1e-6 * s.delta.abs().max(1.0));
        }
        let sse = |c: &[f64]| c.iter().zip(&t.px).map(|(a, b)| (a - b) * (a - b)).sum::<f64>();
        let before = sse(&cur);
        t.apply(&mut cur, &s);
        assert!((sse(&cur) - before - s.delta).abs() <= 1e-9 * before);
    }
}

#[test]
fn delta_matches_apply() {
    let mut r = Rng::new(3);
    let t = target(80, 60, |x, y, c| ((x * 7 + y * 3 + c * 50) % 256) as f64, 0.4);
    let mut cur = vec![100.0; 80 * 60 * 3];
    for _ in 0..200 {
        let e = rand_ellipse(&mut r, t.w, t.h);
        let s = t.eval(&cur, e);
        let sse = |c: &[f64]| c.iter().zip(&t.px).map(|(a, b)| (a - b) * (a - b)).sum::<f64>();
        let before = sse(&cur);
        t.apply(&mut cur, &s);
        let after = sse(&cur);
        assert!((after - before - s.delta).abs() <= 1e-9 * before, "{} {}", after - before, s.delta);
    }
}

fn plan(shapes: usize, batch: usize, threads: usize) -> Plan {
    Plan { shapes, searches: 3, threads, seed: 42, max_r0: 8.0, pow: 3.0, batch, reseed: None }
}

fn run_all(t: &Target, p: &Plan) -> (Vec<Option<Shape>>, Vec<f64>, Stats) {
    let mut cur = vec![128.0; t.w * t.h * 3];
    let mut out = Vec::new();
    let st = t
        .run(&mut cur, p, |n, s, _| {
            assert_eq!(n, out.len() + 1);
            out.push(s.copied());
            Ok(())
        })
        .unwrap();
    (out, cur, st)
}

/// 10 画素四方の区画ごとに色がばらばらの絵（図形が局所にとどまる）
fn stripes() -> Target {
    target(160, 120, |x, y, c| (mix(((x / 10) * 100 + y / 10) as u64 * 3 + c as u64) % 256) as f64, 0.5)
}

#[test]
fn kinds_same_result_for_any_threads() {
    // 種類ごとと混ぜるときも、-j によらず同じ。三角形は最小の高さの下限を守る
    for ks in ["triangle", "rect", "mix"] {
        let mut t = stripes();
        t.params.kinds = Kinds::parse(ks).unwrap();
        let one = run_all(&t, &plan(30, 6, 1));
        assert!(one.0.iter().flatten().count() > 5, "{ks}");
        for s in one.0.iter().flatten() {
            if let Geom::Tri(p) = s.e {
                assert!(min_height(&p) >= MIN_H - 1e-9);
            }
        }
        if ks == "mix" {
            let kinds: std::collections::HashSet<_> = one.0.iter().flatten().map(|s| s.e.kind()).collect();
            assert!(kinds.len() >= 2, "{kinds:?}");
        }
        for j in [3, 8] {
            assert_eq!(one, run_all(&t, &plan(30, 6, j)), "{ks} threads {j}");
        }
    }
}

#[test]
fn same_result_for_any_threads() {
    let t = stripes();
    for batch in [1, 7] {
        // 43 は 7 の倍数でない（最後のラウンドは残りの数）
        let one = run_all(&t, &plan(43, batch, 1));
        assert_eq!(one.0.len(), 43);
        assert!(one.0.iter().flatten().count() > 10);
        for j in [2, 4, 8] {
            assert_eq!(one, run_all(&t, &plan(43, batch, j)), "batch {batch} threads {j}");
        }
    }
}

#[test]
fn grid_is_kept() {
    // 格子（GDR-FIT-015）: 置いた長方形は向き 0・左上と大きさが升目の倍数。升目の市松の絵は差 0 まで描けて止まる
    let g = 4usize;
    let mut t = target(32, 24, |x, y, c| if (x / g + y / g).is_multiple_of(2) { [220.0, 40.0, 40.0][c] } else { [30.0, 60.0, 200.0][c] }, 1.0);
    t.params.kinds = Kinds::parse("rect").unwrap();
    t.params.grid = g as f64;
    let mut cur = vec![128.0; 32 * 24 * 3];
    let mut shapes = Vec::new();
    let st = t.run(&mut cur, &plan(400, 4, 2), |_, b, _| { if let Some(b) = b { shapes.push(*b); } Ok(()) }).unwrap();
    for s in &shapes {
        let Geom::Rect(e) = s.e else { panic!() };
        let (l, tp, w, h) = (e.x - e.rx, e.y - e.ry, 2.0 * e.rx, 2.0 * e.ry);
        for v in [l, tp, w, h] {
            assert!((v / g as f64 - (v / g as f64).round()).abs() < 1e-9 && e.a == 0.0, "{e:?}");
        }
    }
    assert!(st.stopped.is_some() && t.max_diff(&cur) < 1.0, "{:?} {}", st.stopped, t.max_diff(&cur));
}

#[test]
fn cap_and_circle_are_kept() {
    // 半径の上限と円の縛り（GDR-FIT-013）: 乱択・山登り・丸めの後も守られる
    let mut t = stripes();
    t.params.cap = 4.0;
    t.params.circle = true;
    let (shapes, _, _) = run_all(&t, &plan(40, 4, 2));
    let mut n = 0;
    for s in shapes.iter().flatten() {
        if let Geom::Ellipse(e) = s.e {
            assert!(e.rx <= 4.0 && e.ry <= 4.0 && e.rx == e.ry, "{e:?}");
            n += 1;
        }
    }
    assert!(n > 5);
}

#[test]
fn late_searches_use_one_try() {
    // GDR-FIT-012: 最大の半径が下の限りに着いた後だけ、s ≥ 1 の探索は乱択 LATE_TRIES。前半と s = 0 は今のまま
    let p = Plan { shapes: 1000, searches: 4, threads: 1, seed: 0, max_r0: 100.0, pow: 2.0, batch: 1, reseed: None };
    let late = (1..=1000).find(|&n| p.max_r(n) <= MAX_R_FLOOR).unwrap();
    assert!(late > 1 && late < 1000);
    assert_eq!(p.tries(late - 1, 1, 60), 60);
    assert_eq!(p.tries(late, 0, 60), 60);
    assert_eq!((p.tries(late, 1, 60), p.tries(1000, 3, 60)), (LATE_TRIES, LATE_TRIES));
}

#[test]
fn stops_when_close_everywhere() {
    // 2 色の平たい絵は、上限より前に、評価の RMSE が STOP_RMSE 以下・差がどこでも STOP_DIFF 以下になって止まる（GDR-FIT-010）
    let t = target(30, 20, |x, _, c| if x < 12 { [200.0, 40.0, 40.0][c] } else { [30.0, 90.0, 160.0][c] }, 0.5);
    let mut cur = vec![128.0; 30 * 20 * 3];
    let mut last = 0;
    // ラウンドの終わりの絵ごとに、条件を満たしたか（最後の番号で見る）
    let mut met = Vec::new();
    let st = t
        .run(&mut cur, &plan(3000, 4, 2), |n, _, now| {
            last = n;
            if n % 4 == 0 {
                met.push((n, t.max_diff(now) <= STOP_DIFF && t.rmse(now) <= STOP_RMSE));
            }
            Ok(())
        })
        .unwrap();
    let n = st.stopped.expect("止まらなかった");
    assert!(n < 3000 && last == n, "{n} {last}");
    assert!(t.max_diff(&cur) <= STOP_DIFF && t.rmse(&cur) <= STOP_RMSE);
    // 止めたラウンドより前のラウンドの終わりでは、条件を満たしていない（止めどころが条件どおり）
    assert!(met.iter().all(|&(k, ok)| k == n || !ok), "{met:?}");
    // 縞の絵（写真の代わり）は止まらない
    assert!(run_all(&stripes(), &plan(43, 7, 1)).2.stopped.is_none());
}

#[test]
fn elongation_is_kept() {
    // 細長さの下限（GDR-FIT-008）: 置いた楕円は、丸めた後も長い半径 ≥ 短い半径 × elong（rx が長い軸）
    let mut t = stripes();
    t.params.elong = 4.0;
    t.params.min_r = 1.5;
    let (shapes, _, _) = run_all(&t, &plan(30, 4, 2));
    let mut n = 0;
    for s in shapes.iter().flatten() {
        if let Geom::Ellipse(e) = s.e {
            assert!(e.rx >= e.ry * 4.0 - 1e-9 && e.ry >= 1.5, "{e:?}");
            n += 1;
        }
    }
    assert!(n > 5);
}

#[test]
fn batch_one_is_sequential() {
    // M = 1 は、1 枚ずつ探して置く動きと同じ
    let t = stripes();
    let p = plan(30, 1, 3);
    let mut cur = vec![128.0; t.w * t.h * 3];
    let mut seq = Vec::new();
    for n in 1..=p.shapes {
        let b = t.search_best(&cur, &p, n).map(|b| t.rounded(&cur, &b)).filter(|b| b.delta < 0.0);
        if let Some(b) = &b {
            t.apply(&mut cur, b);
        }
        seq.push(b);
    }
    let got = run_all(&t, &p);
    assert_eq!((got.0, got.1), (seq, cur));
}

#[test]
fn round_deltas_add_up() {
    // 1 ラウンドで置いた図形の Δ の和は、前後の二乗誤差の差に等しい（重ならなければ独立）
    let t = stripes();
    let p = plan(24, 24, 4);
    let (shapes, cur, st) = run_all(&t, &p);
    let sse = |c: &[f64]| c.iter().zip(&t.px).map(|(a, b)| (a - b) * (a - b)).sum::<f64>();
    let before = sse(&vec![128.0; t.w * t.h * 3]);
    let sum: f64 = shapes.iter().flatten().map(|s| s.delta).sum();
    assert!(st.placed > 1);
    assert!((sse(&cur) - before - sum).abs() <= 1e-9 * before);
}

#[test]
fn disjoint_boxes_have_disjoint_pixels() {
    let t = target(200, 150, |_, _, _| 0.0, 0.5);
    let mut r = Rng::new(5);
    for _ in 0..3000 {
        let (a, b) = (rand_ellipse(&mut r, t.w, t.h), rand_ellipse(&mut r, t.w, t.h));
        if overlap(&bbox(&a), &bbox(&b)) {
            continue;
        }
        // 覆われた割合では、箱を画素の境目まで広げて判定する（GDR-FIT-005）
        let mut pa = std::collections::HashSet::new();
        t.cover(&a, |i, _| {
            pa.insert(i);
        });
        t.cover(&b, |i, _| assert!(!pa.contains(&i), "{a:?} {b:?}"));
    }
}

#[test]
fn errmap_update_matches_rebuild() {
    let t = stripes();
    let mut cur = vec![100.0; t.w * t.h * 3];
    let mut em = ErrMap::new(&t, &cur);
    let mut r = Rng::new(9);
    for _ in 0..50 {
        let s = t.eval(&cur, rand_ellipse(&mut r, t.w, t.h));
        let mut rows = vec![false; t.h];
        t.apply(&mut cur, &s);
        mark_rows(&s.e, &mut rows);
        em.update(&t, &cur, &rows);
    }
    let fresh = ErrMap::new(&t, &cur);
    assert_eq!((em.cum, em.rows), (fresh.cum, fresh.rows));
}

#[test]
fn errmap_samples_only_where_wrong() {
    let mut t = target(30, 20, |_, _, _| 50.0, 0.5);
    // 差があるのは (7, 3) と (20, 15) だけ。(20, 15) は描いてはいけない画素
    t.px[(3 * 30 + 7) * 3] = 200.0;
    t.px[(15 * 30 + 20) * 3] = 200.0;
    t.mask[15 * 30 + 20] = false;
    let cur = vec![50.0; 30 * 20 * 3];
    let em = ErrMap::new(&t, &cur);
    let mut r = Rng::new(1);
    for _ in 0..200 {
        assert_eq!(em.sample(&mut r), Some((7, 3)));
    }
    let flat = ErrMap::new(&t, &t.px.clone());
    assert_eq!(flat.sample(&mut r), None);
}

/// 人工の字形（穴・同じ向きの入れ子・重なる輪郭・斜めの辺）の表。10 字とも同じ形
fn odd_digits(seq: &str) -> std::sync::Arc<crate::digit::Digits> {
    let mut t = String::new();
    for d in 0..10 {
        // 外の四角・逆向きの穴・同じ向きの入れ子・はみ出して重なる三角
        t += &format!("G {d}\nM 0 0\nL 100 0\nL 100 200\nL 0 200\nZ\nM 20 20\nL 20 80\nL 80 80\nL 80 20\nZ\nM 30 120\nL 70 120\nL 70 180\nL 30 180\nZ\nM 60 90\nL 140 150\nL 60 190\nZ\n");
    }
    let g = crate::glyph::Glyphs::parse(&t, "test", 4).unwrap();
    std::sync::Arc::new(crate::digit::Digits::new(g, seq, 50).unwrap())
}

/// 点が字形の中か（非零の巻き数。細かい点で数える基準）
fn inside_edges(ed: &[(f64, f64, f64, f64)], x: f64, y: f64) -> bool {
    let mut wn = 0;
    for &(x0, y0, x1, y1) in ed {
        if (y0 <= y) != (y1 <= y) {
            let xi = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
            if xi < x {
                wn += if y1 > y0 { 1 } else { -1 };
            }
        }
    }
    wn != 0
}

#[test]
fn digit_cover_matches_fine_sampling() {
    let mut t = target(40, 40, |_, _, _| 0.0, 0.5);
    t.digit = Some(odd_digits("free"));
    for (i, &(x, y, s, a)) in [(20.0, 20.0, 12.0, 0.0), (17.3, 21.9, 15.5, 0.7), (3.0, 35.0, 9.0, 2.5)].iter().enumerate() {
        let d = i as u8;
        let g = Geom::Glyph { e: Ellipse { x, y, rx: s * t.digit.as_ref().unwrap().glyphs.g[0].hw, ry: s, a }, d };
        let ed = crate::glyph::edges(&t.digit.as_ref().unwrap().glyphs.g[0], x, y, s, a);
        let mut got = vec![0.0; 40 * 40];
        t.cover(&g, |i, w| got[i / 3] += w);
        // 基準: 線は覆う割合と同じ 6 本、x は 400 等分の点
        for py in 0..40 {
            for px in 0..40 {
                let mut n = 0;
                for yc in SUB_Y {
                    for k in 0..400 {
                        if inside_edges(&ed, px as f64 + (k as f64 + 0.5) / 400.0, py as f64 + yc) {
                            n += 1;
                        }
                    }
                }
                let want = n as f64 / (SUB * 400) as f64;
                assert!((got[py * 40 + px] - want).abs() < 0.01, "({px}, {py}): {} と {want}", got[py * 40 + px]);
            }
        }
    }
}

#[test]
fn digit_order_places_in_sequence() {
    let mut t = target(48, 32, |x, y, k| if (x / 6 + y / 6 + k) % 2 == 0 { 230.0 } else { 20.0 }, 0.5);
    t.params.kinds = Kinds::parse("digit").unwrap();
    t.params.digit_min = 2.0;
    t.digit = Some(odd_digits("31415"));
    let mut ds = Vec::new();
    let mut cur = vec![128.0; 48 * 32 * 3];
    t.run(&mut cur, &plan(40, 4, 3), |_, b, _| {
        if let Some(Shape { e: Geom::Glyph { d, .. }, .. }) = b {
            ds.push(*d);
        }
        Ok(())
    })
    .unwrap();
    assert!(ds.len() > 10);
    for (i, d) in ds.iter().enumerate() {
        assert_eq!(*d, [3, 1, 4, 1, 5][i % 5]);
    }
}

/// 文の順を置き終えたら図形で補う（GDR-FIT-021）: 並びの字が順に、その後は補う種類だけ。補う間は --batch が効き、スレッドの数によらない
#[test]
fn fill_after_sequence() {
    let run = |threads: usize| {
        let mut t = target(48, 32, |x, y, k| if (x / 6 + y / 6 + k) % 2 == 0 { 230.0 } else { 20.0 }, 0.5);
        t.params.kinds = Kinds::parse("digit").unwrap();
        t.params.digit_min = 2.0;
        let mut d = (*odd_digits("314")).clone();
        d.order.rule = crate::order::Rule::Text { len: 3, tail: crate::order::Tail::Shapes(Kinds::parse("rect,triangle").unwrap()) };
        t.digit = Some(std::sync::Arc::new(d));
        let mut out = Vec::new();
        let mut cur = vec![128.0; 48 * 32 * 3];
        let mut p = plan(30, 4, threads);
        p.batch = 4;
        t.run(&mut cur, &p, |_, b, _| {
            if let Some(b) = b {
                out.push(b.e);
            }
            Ok(())
        })
        .unwrap();
        out
    };
    let a = run(1);
    assert_eq!(a, run(3));
    let digits: Vec<u8> = a.iter().filter_map(|e| if let Geom::Glyph { d, .. } = e { Some(*d) } else { None }).collect();
    assert_eq!(digits, vec![3, 1, 4]);
    assert!(a[..3].iter().all(|e| matches!(e, Geom::Glyph { .. })));
    assert!(a.len() > 10 && a[3..].iter().all(|e| matches!(e, Geom::Rect(_) | Geom::Tri(_))));
    assert!(a.iter().any(|e| matches!(e, Geom::Rect(_))) && a.iter().any(|e| matches!(e, Geom::Tri(_))));
}

/// 文の字を置く時（GDR-FIT-026）: tail は最後のラウンドに文の字が順に・spread は間に散らす・差が増えても置く字は描いてよい画素に掛かる・
/// 止めどころの後も残りの文の字を置く
#[test]
fn text_at_tail_spread_force_and_stop() {
    use crate::order::{At, Rule, Tail};
    let mk = |at: At, mask_left: bool, flat: bool| {
        let mut t = target(48, 32, |x, y, k| if flat { 128.0 } else if (x / 6 + y / 6 + k) % 2 == 0 { 230.0 } else { 20.0 }, 0.5);
        if mask_left {
            // 左半分は描かない（描いてよい画素に掛からない字を置かない）
            for y in 0..32 {
                for x in 0..24 {
                    t.mask[y * 48 + x] = false;
                }
            }
        }
        t.params.kinds = Kinds::parse("digit").unwrap();
        t.params.digit_min = 2.0;
        t.params.text_min = 3.0;
        t.params.text_max = 4.0;
        let mut d = (*odd_digits("314")).clone();
        d.order.rule = Rule::Text { len: 3, tail: Tail::Shapes(Kinds::parse("ellipse").unwrap()) };
        d.order.at = at;
        d.force = true;
        t.digit = Some(std::sync::Arc::new(d));
        t
    };
    let go = |t: &Target, batch: usize| {
        let mut out: Vec<(usize, Geom)> = Vec::new();
        let mut cur = vec![128.0; 48 * 32 * 3];
        let st = t
            .run(&mut cur, &plan(30, batch, 2), |n, b, _| {
                if let Some(b) = b {
                    out.push((n, b.e));
                }
                Ok(())
            })
            .unwrap();
        (out, st)
    };
    let glyphs = |o: &[(usize, Geom)]| o.iter().filter_map(|(n, e)| if let Geom::Glyph { d, e } = e { Some((*n, *d, e.ry)) } else { None }).collect::<Vec<_>>();
    // tail: 番号 28・29・30 に 3・1・4。--batch 4 でも番を越えない。大きさは文の字の下限〜上限
    let t = mk(At::Tail, true, false);
    let (o, st) = go(&t, 4);
    let g = glyphs(&o);
    assert_eq!(g.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), vec![(28, 3), (29, 1), (30, 4)]);
    assert!(g.iter().all(|x| (3.0..=4.0).contains(&x.2)), "{g:?}");
    assert_eq!(st.text_lost, 0);
    // 差が増えても置いた字は、描いてよい画素（右半分）に掛かる
    for (_, e) in o.iter().filter(|(_, e)| matches!(e, Geom::Glyph { .. })) {
        let mut w = 0.0;
        t.cover(e, |_, x| w += x);
        assert!(w > 0.0, "{e:?}");
    }
    // spread: 番は ⌊(i + 0.5)·30 ÷ 3⌋ + 1 = 6・16・26
    let (o, _) = go(&mk(At::Spread, false, false), 4);
    assert_eq!(glyphs(&o).iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), vec![(6, 3), (16, 1), (26, 4)]);
    // 平らな絵: すぐ止めどころに着くが、残りの文の字は置く
    let (o, st) = go(&mk(At::Tail, false, true), 4);
    assert!(st.stopped.is_some());
    assert_eq!(st.text_after_stop, 3);
    assert_eq!(glyphs(&o).iter().map(|x| x.1).collect::<Vec<_>>(), vec![3, 1, 4]);
}

/// 文のブロックの色（GDR-FIT-027）: 見える色を明暗の反対へ寄せ、不透明度で割り戻す（明るい下地は暗く・暗い下地は明るく・頭打ち）
#[test]
fn contrast_color_by_visible_color() {
    use super::eval::contrast_color;
    // 明るさ 200（≥ 128）: 見える色 200·0.4 = 80。α 1 ならそのまま、α 0.5 なら 200 + (80 − 200) ÷ 0.5 = −40 → 0
    assert_eq!(contrast_color([200.0; 3], 0.6, 128.0, 1.0), [80.0; 3]);
    assert_eq!(contrast_color([200.0; 3], 0.6, 128.0, 0.5), [0.0; 3]);
    // 明るさ 50: 見える色 50 + 205·0.3 = 111.5・α 0.5 で 50 + 61.5 ÷ 0.5 = 173
    assert_eq!(contrast_color([50.0; 3], 0.3, 128.0, 0.5), [173.0; 3]);
    // pivot の両側
    assert!(contrast_color([100.0; 3], 0.5, 90.0, 1.0)[0] < 100.0);
    assert!(contrast_color([100.0; 3], 0.5, 110.0, 1.0)[0] > 100.0);
}
