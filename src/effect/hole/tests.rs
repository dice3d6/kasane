use super::super::sweep::place;
use super::super::tests::{sh, PINK};
use super::*;
use crate::fit::Params as FitParams;

#[test]
fn swallows_and_builds() {
    let (w, h) = (60, 40);
    let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
    let shapes: Vec<Shape> = (0..30).map(|i| sh(5.0 + (i % 10) as f64 * 5.0, 8.0 + (i / 10) as f64 * 10.0, 3.0 + (i % 3) as f64, PINK)).collect();
    let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
    let (scr, _, _) = place(w, h, None);
    let blank = vec![0u8; scr.fw * scr.fh * 3];
    let frame = |b: &BlackHole, f: usize| {
        let mut buf = blank.clone();
        b.draw(&mut buf, f as f64 / 30.0);
        buf
    };
    for (len, order) in [(10.0, "near"), (60.0, "far"), (12.0, "random")] {
        let o = Opts { len, ..Opts::default() };
        let (n, total) = o.frames();
        let mut s = defaults();
        s.force("order", order).unwrap();
        // 小さい絵なので前の既定の半径（0.09）で見る
        s.force("radius", "0.09").unwrap();
        let p = Params::from(&s);
        p.check(len).unwrap();
        let mk = |name| BlackHole::new(name, &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, (30.0, 20.0), &o, p.clone());
        let (away, build) = (mk("blackhole-away"), mk("blackhole-build"));
        let (ph, cv) = (scr.render(&photo), scr.render(&away.canvas));
        // 最初は写真・最後のコマはキャンバスだけ（穴は閉じている）・2 秒ちょうどは描き終えた絵
        assert!(frame(&away, 0) == ph && frame(&away, n - 1) == cv, "len {len}");
        assert!(frame(&away, 60) == scr.render(&away.full));
        // 穴が閉じ始める前に図形は全部消える
        assert!(away.start[0].iter().all(|s| s + p.fade <= total - p.hold - p.close + 1e-9), "len {len}");
        // 開いている間は穴の中心が穴の色
        let mid = ((20 + scr.oy) * scr.fw + 30 + scr.ox) * 3;
        assert!(frame(&away, (4.0 * 30.0) as usize)[mid..mid + 3] == [0, 0, 0]);
        // 組み上げる: 時間の逆
        for f in [0, 37, n / 2, n - 1] {
            let mut b = blank.clone();
            away.draw(&mut b, total - f as f64 / 30.0);
            assert!(frame(&build, f) == b, "len {len} f {f}");
        }
    }
    // 吸い込まれる図形: 縁で keep、終わりで中心へ・不透明さ 0 に近づく
    let o = Opts { len: 12.0, ..Opts::default() };
    let p = Params::from(&defaults());
    let b = BlackHole::new("blackhole-away", &t, &shapes, &photo, [0.0; 3], scr, (30.0, 20.0), &o, p.clone());
    let (m, al) = b.flying(0, p.fade * 0.999, b.g, b.dirs[0]).unwrap();
    let c = seed_of(&m);
    assert!((c.x - 30.0).hypot(c.y - 20.0) < 0.1 && al < 0.01);
    assert!(b.flying(0, p.fade, b.g, b.dirs[0]).is_none());
    let (_, al) = b.flying(0, p.fade * p.rim_at, b.g, b.dirs[0]).unwrap();
    assert!((al - b.alpha * p.keep).abs() < 1e-9);
}

#[test]
fn golden_trail() {
    // 区切りの線の片方の端は弧の端（正方形の角）に乗る（もう片方は弧の中心）・目は原点・外の長方形は横 φ
    let g = Golden::new(10, false);
    assert_eq!(g.spiral.len(), 10 * 24 + 1);
    let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-9;
    for &(a, b) in &g.grid[4..] {
        assert!(g.spiral.iter().any(|&p| close(p, a)) != g.spiral.iter().any(|&p| close(p, b)));
    }
    let xs: Vec<f64> = g.grid[..4].iter().map(|l| l.0 .0).collect();
    let w = xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    assert!((w - PHI).abs() < 1e-9);
    // 目は外の長方形の中（横 72.4% の所）・螺旋は内へ近づく
    let left = g.grid[0].0 .0;
    assert!(((0.0 - left) / PHI - 0.7236).abs() < 1e-3);
    let (a, b) = (g.spiral[0], *g.spiral.last().unwrap());
    assert!(b.0.hypot(b.1) < 0.02 * a.0.hypot(a.1));
    // 上下を返すと y の符号が逆
    let m = Golden::new(10, true);
    assert!(g.spiral.iter().zip(&m.spiral).all(|(p, q)| (p.0 - q.0).abs() < 1e-12 && (p.1 + q.1).abs() < 1e-12));
    // 描く: none は軌跡なし・golden は穴の外の線の所が変わる・spin の符号で巻く向きが替わる
    let (w, h) = (120, 80);
    let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
    let shapes: Vec<Shape> = vec![sh(10.0, 10.0, 3.0, PINK)];
    let photo = vec![100.0; w * h * 3];
    let (scr, _, _) = place(w, h, None);
    let o = Opts { len: 12.0, ..Opts::default() };
    let mk = |kv: &[(&str, &str)]| {
        let mut s = defaults();
        for (k, v) in kv {
            s.force(k, v).unwrap();
        }
        let p = Params::from(&s);
        p.check(12.0).unwrap();
        BlackHole::new("blackhole-away", &t, &shapes, &photo, [100.0; 3], scr, (60.0, 40.0), &o, p)
    };
    let draw = |b: &BlackHole, tt: f64| {
        let mut buf = vec![0u8; scr.fw * scr.fh * 3];
        b.draw(&mut buf, tt);
        buf
    };
    let none = mk(&[]);
    assert!(none.shape.is_none());
    let gold = mk(&[("trail", "golden")]);
    assert!(draw(&gold, 6.0) != draw(&none, 6.0));
    assert!(draw(&gold, 1.5) == draw(&none, 1.5));
    assert!(mk(&[("trail", "spiral"), ("spin", "-0.1")]).shape.unwrap().spiral[3].1 * gold.shape.as_ref().unwrap().spiral[3].1 < 0.0);
    assert!(mk(&[("trail", "spiral"), ("trail-flip", "on")]).shape.unwrap().spiral[3].1 * gold.shape.as_ref().unwrap().spiral[3].1 < 0.0);
    // 画面全体（既定）: 外の長方形の辺はどれも、穴の中心から画面のいちばん遠い角より遠い・螺旋の内の端は穴の中
    let gd = gold.shape.as_ref().unwrap();
    let far = [(0.0, 0.0), (120.0, 0.0), (0.0, 80.0), (120.0, 80.0)].iter().map(|&(x, y): &(f64, f64)| (x - 60.0).hypot(y - 40.0)).fold(0.0, f64::max);
    assert!(gd.grid[..4].iter().all(|&(a, b)| seg_dist(0.0, 0.0, a, b) * gold.trail_sc >= far));
    let last = gd.spiral.last().unwrap();
    assert!(last.0.hypot(last.1) * gold.trail_sc < gold.r0 && gold.trail_from > 0.0);
    // 数を書けば その倍率
    let fixed = mk(&[("trail", "golden"), ("trail-size", "9")]);
    assert!((fixed.trail_sc - fixed.r0 * 9.0 / PHI).abs() < 1e-9 && fixed.shape.as_ref().unwrap().spiral.len() == 10 * 24 + 1);
}

#[test]
fn moves_and_rebuilds() {
    // blackhole-move: 前半は 1 つ目の場所の away・後半は 2 つ目の場所の away の時間の逆・動く間も穴は開いたまま
    let (w, h) = (80, 40);
    let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
    let shapes: Vec<Shape> = (0..40).map(|i| sh(4.0 + (i % 10) as f64 * 8.0, 6.0 + (i / 10) as f64 * 9.0, 3.0 + (i % 3) as f64, PINK)).collect();
    let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
    let (scr, _, _) = place(w, h, None);
    let frame = |b: &BlackHole, tt: f64| {
        let mut buf = vec![0u8; scr.fw * scr.fh * 3];
        b.draw(&mut buf, tt);
        buf
    };
    let (g1, g2) = ((24.0, 20.0), (56.0, 20.0));
    // 長さはコマに割り切れる値（前半 11 秒・比べる away は 12.5 秒）
    let o = Opts { len: 24.5, ..Opts::default() };
    let mut ds = defaults();
    for (k, v) in [("flow", "sequential"), ("path", "straight"), ("streak", "0")] {
        ds.force(k, v).unwrap();
    }
    let p = Params::from(&ds);
    p.check_move(24.5).unwrap();
    let mv = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g1, None, &o, p.clone());
    // 2 つ目を書かなければ左右に返した所
    assert!(mv.mv.as_ref().unwrap().g2 == g2);
    let (n, total) = o.frames();
    let ta = mv.mv.as_ref().unwrap().ta;
    assert!((ta - (total - p.mv) / 2.0).abs() < 1e-9);
    // 最初と最後のコマは写真
    let ph = scr.render(&photo);
    assert!(frame(&mv, 0.0) == ph && frame(&mv, (n - 1) as f64 / 30.0) == ph);
    // 前半・後半は、長さ Ta + close + hold の away（1 つ目・2 つ目の場所）と同じコマ
    let oa = Opts { len: ta + p.close + p.hold, ..Opts::default() };
    let a1 = BlackHole::new("blackhole-away", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g1, &oa, p.clone());
    let a2 = BlackHole::new("blackhole-away", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g2, &oa, p.clone());
    for lt in [0.5, 2.5, 4.0, 6.0, ta - 0.2] {
        assert!(frame(&mv, lt) == frame(&a1, lt), "前半 {lt}");
        assert!(frame(&mv, total - lt) == frame(&a2, lt), "後半 {lt}");
    }
    // 動く間: 穴は開いたまま・中心は 1 つ目から 2 つ目へ・角度は途切れない
    for f in 0..=20 {
        let tt = ta + p.mv * f as f64 / 20.0;
        let st = mv.state(tt);
        assert!((mv.radius_at(&st) - mv.r0).abs() < 1e-9);
        assert!(st.c.0 >= g1.0 - 1e-9 && st.c.0 <= g2.0 + 1e-9);
    }
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(near(mv.state(ta - 1e-9).rot, mv.state(ta).rot) && near(mv.state(ta + p.mv - 1e-9).rot, mv.state(ta + p.mv).rot));
    // same: 後半も同じ向きに回り続ける・渦の向きも逆
    let mut s = ds.clone();
    s.force("move-spin", "same").unwrap();
    let same = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g1, Some(g2), &o, Params::from(&s));
    assert!(same.state(total - 1.0).rot > same.state(ta + p.mv).rot && same.dirs[1] == -same.dirs[0]);
    // 長さの検査: 既定の値で 14.5 秒が要る
    assert!(p.check_move(14.0).is_err() && p.check_move(15.0).is_ok());
}

#[test]
fn overlaps_while_moving() {
    // overlap（GDR-ANIM-044）: 穴はうねりながらずっと動き、図形は吸い込まれてから lag 秒後に戻る
    let (w, h) = (80, 40);
    let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
    let shapes: Vec<Shape> = (0..40).map(|i| sh(4.0 + (i % 10) as f64 * 8.0, 6.0 + (i / 10) as f64 * 9.0, 3.0 + (i % 3) as f64, PINK)).collect();
    let photo: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
    let (scr, _, _) = place(w, h, None);
    let frame = |b: &BlackHole, tt: f64| {
        let mut buf = vec![0u8; scr.fw * scr.fh * 3];
        b.draw(&mut buf, tt);
        buf
    };
    let o = Opts { len: 24.0, ..Opts::default() };
    let p = Params::from(&defaults());
    assert!(p.overlap && p.snake && (p.radius - 0.06).abs() < 1e-12);
    p.check_move(24.0).unwrap();
    assert!(p.check_move(11.0).is_err() && p.check_move(12.0).is_ok());
    let (g1, g2) = ((24.0, 20.0), (56.0, 20.0));
    let b = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [20.0, 30.0, 40.0], scr, g1, None, &o, p.clone());
    let m = b.mv.as_ref().unwrap();
    // 既定の遅れ (E1 − S0) ÷ 3 = 6 秒・S0 3・E1 21
    assert!((m.s0 - 3.0).abs() < 1e-9 && (m.e1 - 21.0).abs() < 1e-9 && (m.lag - 6.0).abs() < 1e-9);
    let (n, total) = o.frames();
    let ph = scr.render(&photo);
    assert!(frame(&b, 0.0) == ph && frame(&b, (n - 1) as f64 / 30.0) == ph && frame(&b, total - 0.5) == ph);
    // どの図形も、吸い込まれて消えてから出てくる・最後の図形は E1 に戻り終わる
    assert!(b.start[0].iter().all(|s| s + m.lag - p.fade >= s + p.fade - 1e-9));
    assert!(b.start[0].iter().all(|s| s + m.lag <= m.e1 + 1e-9));
    // 重なり: 吸い込まれる図形と出てくる図形が同時に飛ぶ時刻がある
    let both = (0..200).map(|j| m.s0 + (m.e1 - m.s0) * j as f64 / 200.0).any(|tt| {
        let sucking = b.start[0].iter().any(|s| tt > *s && tt < s + p.fade);
        let coming = b.start[0].iter().any(|s| tt > s + m.lag - p.fade && tt < s + m.lag);
        sucking && coming
    });
    assert!(both);
    // 穴: S0〜E1 は開いたまま・道筋は両端で 2 つの場所・横へ止まらず進む・うねりで縦に外れる・角度は途切れない
    let mut last_x = f64::MIN;
    let mut off = 0.0f64;
    for j in 0..=100 {
        let tt = m.s0 + (m.e1 - m.s0) * j as f64 / 100.0;
        let st = b.state(tt);
        assert!((b.radius_at(&st) - b.r0).abs() < 1e-9);
        assert!(st.c.0 >= last_x - 1e-9);
        last_x = st.c.0;
        off = off.max((st.c.1 - 20.0).abs());
        let (r0, r1) = (b.state(tt - 1e-6).rot, b.state(tt + 1e-6).rot);
        assert!((r0 - r1).abs() < 1e-4);
    }
    let near = |a: (f64, f64), c: (f64, f64)| (a.0 - c.0).hypot(a.1 - c.1) < 1e-9;
    assert!(near(b.path(0.0), g1) && near(b.path(1.0), g2) && off > 1.0);
    // 黒い筋: 通った後の道が暗くなる（筋なしと比べる）
    let mut ns = defaults();
    ns.force("streak", "0").unwrap();
    let nb = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [200.0, 200.0, 200.0], scr, g1, None, &o, Params::from(&ns));
    let sb = BlackHole::with_move("blackhole-move", &t, &shapes, &photo, [200.0, 200.0, 200.0], scr, g1, None, &o, p.clone());
    let tt = 12.0;
    let c = sb.path(smooth((tt - 1.5 - m.s0) / (m.e1 - m.s0)));
    let px = ((c.1.round() as usize + scr.oy) * scr.fw + c.0.round() as usize + scr.ox) * 3;
    let (fs, fnn) = (frame(&sb, tt), frame(&nb, tt));
    assert!(fs[px] < fnn[px]);
}

#[test]
fn builds_second_picture() {
    // 2 枚目（GDR-ANIM-045）: 最初は 1 枚目の写真・最後は 2 枚目の写真・地はなめらかに移る・2 枚目は 2 つ目の場所に近いほど遅く戻る
    let (w, h) = (80, 40);
    let t = Target { w, h, px: vec![0.0; w * h * 3], mask: vec![true; w * h], params: FitParams::default(), palette: Vec::new(), digit: None };
    let sa: Vec<Shape> = (0..40).map(|i| sh(4.0 + (i % 10) as f64 * 8.0, 6.0 + (i / 10) as f64 * 9.0, 3.0 + (i % 3) as f64, PINK)).collect();
    let sb: Vec<Shape> = (0..30).map(|i| sh(6.0 + (i % 10) as f64 * 7.5, 8.0 + (i / 10) as f64 * 11.0, 2.5 + (i % 2) as f64, [40.0, 90.0, 200.0])).collect();
    let pa: Vec<f64> = (0..w * h * 3).map(|i| (i % 251) as f64).collect();
    let pb: Vec<f64> = (0..w * h * 3).map(|i| (i % 97) as f64 + 100.0).collect();
    let (scr, _, _) = place(w, h, None);
    let frame = |b: &BlackHole, tt: f64| {
        let mut buf = vec![0u8; scr.fw * scr.fh * 3];
        b.draw(&mut buf, tt);
        buf
    };
    let (g1, g2) = ((24.0, 20.0), (56.0, 20.0));
    for flow in ["overlap", "sequential"] {
        let mut s = defaults();
        s.force("flow", flow).unwrap();
        s.force("streak", "0").unwrap();
        let p = Params::from(&s);
        let o = Opts { len: 24.0, ..Opts::default() };
        let (n, total) = o.frames();
        let b = BlackHole::with_move("blackhole-move", &t, &sa, &pa, [20.0, 30.0, 40.0], scr, g1, Some(g2), &o, p.clone()).with_second(&sb, &pb, [200.0, 180.0, 160.0], 0);
        assert!(frame(&b, 0.0) == scr.render(&pa), "{flow}");
        assert!(frame(&b, (n - 1) as f64 / 30.0) == scr.render(&pb), "{flow}");
        // 地: 1 枚目の地 → 2 枚目の地。途中で跳ねない
        let mut prev = b.canvas_at(0.0)[0];
        assert!((prev - 20.0).abs() < 1e-9 && (b.canvas_at(total)[0] - 200.0).abs() < 1e-9);
        for j in 1..=480 {
            let c = b.canvas_at(total * j as f64 / 480.0)[0];
            assert!(c >= prev - 1e-9 && c - prev < 8.0, "{flow} {j}");
            prev = c;
        }
        let sec = b.b.as_ref().unwrap();
        // 1 枚目の窓（GDR-ANIM-046）: overlap は既定 0.6 で縮み、sequential は既定で今と同じ
        let one = BlackHole::with_move("blackhole-move", &t, &sa, &pa, [20.0, 30.0, 40.0], scr, g1, Some(g2), &o, p.clone());
        let s0 = 2.0 + p.open;
        let k = if flow == "overlap" { 0.6 } else { 1.0 };
        assert!(b.start[0].iter().zip(&one.start[0]).all(|(x, y)| (x - (s0 + (y - s0) * k)).abs() < 1e-9), "{flow}");
        if flow == "overlap" {
            let m = b.mv.as_ref().unwrap();
            // e_j は S0 + lag〜E1・2 つ目の場所に近いほど遅い
            assert!(sec.times.iter().all(|e| *e >= m.s0 + m.lag - 1e-9 && *e <= m.e1 + 1e-9));
            // 順は近さ 7 割・小ささ 3 割なので、近い半分が遠い半分より平均して遅く戻る
            let d = |k: usize| (seed_of(&sb[k]).x - g2.0).hypot(seed_of(&sb[k]).y - g2.1);
            let mut idx: Vec<usize> = (0..sb.len()).collect();
            idx.sort_by(|&i, &j| d(i).total_cmp(&d(j)));
            let mean = |v: &[usize]| v.iter().map(|&k| sec.times[k]).sum::<f64>() / v.len() as f64;
            let (near, far) = idx.split_at(idx.len() / 2);
            assert!(mean(near) > mean(far));
            // 飛び始め・戻り終わりの前後で色が跳ねない（置いた順のまま重ねる）
            let s0 = b.start[0][3];
            let (f0, f1) = (frame(&b, s0 - 1e-4), frame(&b, s0 + 1e-4));
            assert!(f0.iter().zip(&f1).all(|(x, y)| (*x as i32 - *y as i32).abs() <= 2));
        }
    }
}

#[test]
fn length_check() {
    let p = Params::from(&defaults());
    assert!(p.check(10.0).is_ok());
    let mut s = defaults();
    s.force("fade", "8").unwrap();
    assert!(Params::from(&s).check(10.0).is_err() && Params::from(&s).check(15.0).is_ok());
    s.force("arms", "2.5").unwrap();
    assert!(Params::from(&s).check(30.0).is_err());
    // 2 枚の絵の lag の既定は窓の 0.6（T 24 で 10.8 秒）
    let mut s2 = defaults();
    s2.force("to", "b.png").unwrap();
    let p2 = Params::from(&s2);
    assert!((p2.overlap_times(24.0).2 - 10.8).abs() < 1e-9 && (p.overlap_times(24.0).2 - 6.0).abs() < 1e-9);
    assert!(p2.check_move(24.0).is_ok() && p2.check_suck(24.0).is_ok());
    // 軌跡: none のまま値を付けたら誤り・正方形は整数・描かれる長さは長さの内
    let mut s = defaults();
    s.force("trail-size", "5").unwrap();
    assert!(Params::trail_without(&s).as_deref() == Some("--effect-hole-trail-size"));
    s.force("trail", "golden").unwrap();
    assert!(Params::trail_without(&s).is_none());
    s.force("trail-squares", "3.5").unwrap();
    assert!(Params::from(&s).check(15.0).is_err());
    s.force("trail-squares", "4").unwrap();
    s.force("trail-in", "10").unwrap();
    assert!(Params::from(&s).check(12.0).is_err() && Params::from(&s).check(15.0).is_ok());
}
