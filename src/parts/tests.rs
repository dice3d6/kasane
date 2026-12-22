use super::*;

const AV: Option<&AvTime> = Some(&AvTime::DEFAULT);

/// 画面の中の描く場所（GDR-FIT-025）: ストリーム UI・撃ち込む UI は画面に収まる大きさで真ん中・箱 UI は配置のまま
#[test]
fn pic_rects() {
    assert_eq!(pic_rect(Ui::Stream, 400, 300, false, false, None), ((720, 1280), (0.0, 370.0, 720.0, 540.0)));
    assert_eq!(pic_rect(Ui::Shot, 300, 400, true, false, None), ((1280, 720), (370.0, 0.0, 540.0, 720.0)));
    let l = layout_m(400, 300, false, true, None);
    assert_eq!(pic_rect(Ui::Box, 400, 300, false, true, None), (l.dim, (l.ox, l.oy, l.pw, l.ph)));
}

#[test]
fn groups_and_timing() {
    // 面積の境目でグループに分かれる
    assert_eq!([5.0, 3.0, 1.0, 0.2, 0.05, 0.01].map(group), [0, 0, 1, 2, 3, 4]);
    // 空のグループは箱を出さず、時刻は場面の順に増える
    let grp = vec![0, 0, 2, 2, 2, 4];
    let s = scenes(&grp, PAUSE, None);
    assert_eq!(s.len(), 3 + 3);
    assert!(s.windows(2).all(|w| w[0].start < w[1].start && w[0].start <= w[0].end));
    // 場面はすき間なく続く（しめの間 → はじける → 完成形）。終わりは全体の長さ
    let k = s.len();
    assert!((s[k - 2].start - s[k - 3].end).abs() < 1e-9 && (s[k - 1].start - s[k - 2].end).abs() < 1e-9);
    assert!((s[k - 1].end * FPS).ceil() as usize == frames(&grp, PAUSE, None));
    // 止める所ごとにコマが増える（箱 3 つ・しめの間・完成形 = 5 か所）
    assert_eq!(frames(&grp, 0.5, None) - frames(&grp, 0.0, None), 75);
    // 止めている間は時刻が進まない
    let p = plan(&grp, None);
    let (s0, _) = p.stops[0];
    assert_eq!(warp(s0 + 0.2, &p.stops, 0.5), s0);
    assert!((warp(s0 + 0.7, &p.stops, 0.5) - (s0 + 0.2)).abs() < 1e-9);
}

#[test]
fn meter_layouts() {
    // メーターの帯: top・bottom は帯を取って箱が縮み、画面に収まる。overlay は配置を変えない（GDR-ANIM-028）
    for &(w, h) in &[(800, 448), (448, 800)] {
        for land in [false, true] {
            let base = layout(w, h, land, true);
            for pos in [MeterPos::Top, MeterPos::Bottom, MeterPos::Overlay] {
                let l = layout_m(w, h, land, true, Some((pos, 36.0)));
                let (x0, y0, x1, y1) = l.meter.unwrap();
                let (sw, sh) = (l.dim.0 as f64, l.dim.1 as f64);
                assert!(x0 >= 0.0 && y0 >= 0.0 && x1 <= sw && y1 <= sh && y1 - y0 == 36.0);
                assert_eq!((l.ox, l.oy, l.pw, l.ph), (base.ox, base.oy, base.pw, base.ph));
                if pos == MeterPos::Overlay {
                    assert_eq!((l.ly, l.by0, l.by1), (base.ly, base.by0, base.by1));
                } else {
                    assert!(l.by1 - l.by0 < base.by1 - base.by0 && l.by0 < l.by1);
                    // 帯はラベル・箱と重ならない
                    assert!(y1 <= l.ly || y0 >= l.by1 || x1 <= l.bx0);
                }
            }
        }
    }
    assert_eq!(meter_text("完成度 {p}% {n}/{N}", 37, 5, 9), "完成度 37% 5/9");
    assert_eq!(rainbow(0.0), [255.0, 0.0, 0.0]);
}

#[test]
fn cue_table() {
    use crate::fit::{Ellipse, Shape};
    // 大きな図形 2 つ（特大）と小さな図形をたくさん。雪崩あり（GDR-ANIM-029）
    let mut sh = vec![Shape { e: Geom::Ellipse(Ellipse { x: 40.0, y: 40.0, rx: 30.0, ry: 20.0, a: 0.0 }), color: [1.0; 3], delta: 0.0 }; 2];
    for k in 0..60 {
        sh.push(Shape { e: Geom::Ellipse(Ellipse { x: 5.0 + k as f64, y: 50.0 + (k % 7) as f64, rx: 0.6, ry: 0.5, a: 0.0 }), color: [1.0; 3], delta: 0.0 });
    }
    let c = CueCfg { merge: 0.08, merge_av: 0.1, full: 20.0, big_to: 2 };
    let q = cues(&sh, 100, 100, PAUSE, AV, None, true, &c);
    let count = |k: CueKind, q: &[Cue]| q.iter().filter(|x| x.kind == k).count();
    assert_eq!((count(CueKind::Charge, &q), count(CueKind::Reveal, &q), count(CueKind::Finale, &q)), (1, 1, 1));
    // 時刻はコマの時刻・増える順・強さは 0〜1
    assert!(q.iter().all(|x| ((x.t * FPS).round() - x.t * FPS).abs() < 1e-9 && x.strength > 0.0 && x.strength <= 1.0));
    assert!(q.windows(2).all(|w| w[0].t <= w[1].t));
    // 区切りの表と同じ時刻（charge はしめの間の始まり・reveal ははじけるの始まり）
    let grp = groups(&sh, 100, 100);
    let sc = scenes(&grp, PAUSE, AV);
    let at = |n: &str| sc.iter().find(|x| x.name == n).unwrap().start;
    let tq = |k: CueKind| q.iter().find(|x| x.kind == k).unwrap().t;
    assert!((tq(CueKind::Charge) - at("しめの間")).abs() < 1.0 / FPS + 1e-9);
    assert!((tq(CueKind::Reveal) - at("はじける")).abs() < 1.0 / FPS + 1e-9);
    // 全画面の finale は止めた後（完成形の場面の始まり + 止める長さ）
    assert!(tq(CueKind::Finale) >= at("完成形（写真）") + PAUSE - 1e-9);
    assert!((cues(&sh, 100, 100, PAUSE, AV, None, false, &c).iter().find(|x| x.kind == CueKind::Finale).unwrap().t - at("完成形（写真）")).abs() < 1.0 / FPS + 1e-9);
    // 着地: 全部で図形の数ぶん（まとめた数の和）。land と big は分かれ、big_to 0 で big なし
    let n_land = |q: &[Cue], full: f64| q.iter().filter(|x| x.kind == CueKind::Land).map(|x| (x.strength * full).round()).sum::<f64>();
    let c1 = CueCfg { full: 1000.0, ..c };
    let q1 = cues(&sh, 100, 100, PAUSE, AV, None, true, &c1);
    assert_eq!(n_land(&q1, 1000.0) as usize, 60);
    assert!(count(CueKind::Big, &q1) >= 1);
    let q0 = cues(&sh, 100, 100, PAUSE, AV, None, true, &CueCfg { big_to: 0, full: 1000.0, ..c });
    assert_eq!(count(CueKind::Big, &q0), 0);
    assert_eq!(n_land(&q0, 1000.0) as usize, 62);
    // 幅を広げると行が減る
    let wide = cues(&sh, 100, 100, PAUSE, AV, None, true, &CueCfg { merge: 1.0, merge_av: 1.0, ..c });
    assert!(count(CueKind::Land, &wide) < count(CueKind::Land, &q));
    // 止める長さを変えると、実際の時刻で後ろへ動く
    let q2 = cues(&sh, 100, 100, 1.0, AV, None, true, &c);
    assert!(q2.iter().find(|x| x.kind == CueKind::Reveal).unwrap().t > tq(CueKind::Reveal));
}

#[test]
fn hype_shake() {
    // 揺れ: 揺らす大きさの図形が着いた直後だけ、経過で小さくなる。大の箱の外（中）は揺らさない（GDR-ANIM-028）
    let h = crate::hype::Hype::from(&crate::hype::defaults());
    let (grp, land) = (vec![0, 2], vec![1.0, 1.0]);
    let mag = |tr: f64| { let (x, y) = shake_offset(&h, &grp, &land, tr, 10.0); (x * x + y * y).sqrt() };
    assert_eq!(mag(0.99), 0.0);
    assert_eq!(mag(1.01 + h.shake_time), 0.0);
    let env = |e: f64| 10.0 * (1.0 - e / h.shake_time).powf(h.shake_curve) * 2f64.sqrt();
    assert!(mag(1.05) <= env(0.05) + 1e-9 && mag(1.2) <= env(0.2) + 1e-9 && env(0.2) < env(0.05));
    assert_eq!(shake_offset(&h, &[2], &[1.0], 1.05, 10.0), (0.0, 0.0));
    // ずらす: 空いた所は地の色
    let mut b = vec![0.0; 4 * 3];
    b[0] = 9.0;
    shift(&mut b, (4, 1), (0.0, 0.0, 4.0, 1.0), 1.0, 0.0, [5.0; 3]);
    assert_eq!((b[0], b[3]), (5.0, 9.0));
}

#[test]
fn burst_names() {
    // はじけないときは名前だけ変わり、時刻は同じ（GDR-ANIM-022）
    let grp = vec![0, 0, 2, 2, 2, 4];
    let a = scenes(&grp, PAUSE, AV);
    let b = without_burst(scenes(&grp, PAUSE, AV));
    assert!(a.iter().zip(&b).all(|(x, y)| x.start == y.start && x.end == y.end));
    assert!(a.iter().any(|s| s.name == "はじける") && b.iter().any(|s| s.name == "写真へ移る") && b.iter().all(|s| s.name != "はじける"));
    let r = without_burst(scenes_rev(&grp, PAUSE, AV));
    assert_eq!(r[1].name, "描いた絵へ移る（止める）");
}

#[test]
fn avalanche_plan() {
    // 大の箱の後、中・小・極小をまとめた箱で 3 つの雪崩。右下ほど早く飛び立ち、次の雪崩は前が終わる前に始まる（GDR-ANIM-008）
    let grp = vec![0, 1, 2, 2, 3, 3, 4, 4];
    let d = [0.5, 0.5, 0.1, 0.9, 0.0, 1.0, 0.2, 0.8];
    let pd: Vec<f64> = d.iter().map(|x| 1.0 - x).collect();
    let p = plan(&grp, Some((&pd[..], &AvTime::DEFAULT)));
    let av = p.av.as_ref().unwrap();
    assert_eq!(av.g, 2);
    assert_eq!(av.tiers.iter().map(|t| t.0).collect::<Vec<_>>(), vec![2, 3, 4]);
    assert!(p.launch[3] < p.launch[2] && p.launch[5] < p.launch[4]);
    // 3 つ目の雪崩の始まりは、1 つ目の最後が着く前
    let last1 = [2, 3].iter().map(|&i| p.launch[i] + p.dur[i]).fold(0.0, f64::max);
    assert!(av.tiers[2].1 < last1);
    assert!(p.box_in[3].is_nan() && p.box_in[4].is_nan() && !p.box_in[2].is_nan());
    // 中が空なら小から。中・小・極小がすべて空なら雪崩なし。特大・大が空ならまとめた箱が最初
    assert_eq!(plan(&[0, 3, 4], Some((&[0.5; 3], &AvTime::DEFAULT))).av.unwrap().g, 3);
    assert!(plan(&[0, 1], Some((&[0.5; 2], &AvTime::DEFAULT))).av.is_none());
    assert_eq!(plan(&[2, 4], Some((&[0.5; 2], &AvTime::DEFAULT))).av.unwrap().tiers.len(), 2);
    // 位置を変えてもコマの数は同じ（終わりは定数）
    let d2 = [1.0; 8];
    assert_eq!(plan(&grp, Some((&pd[..], &AvTime::DEFAULT))).end, plan(&grp, Some((&d2[..], &AvTime::DEFAULT))).end);
    // 雪崩の時間の値（GDR-ANIM-056）: 段の始まりは len × next ずつずれ、飛び立ちは len × spread の中に散る。spread 0・jitter 0 なら段の中は同時。終わりは順の値によらない
    let t = AvTime { len: 5.0, spread: 0.0, jitter: 0.0, next: 0.0 };
    let q = plan(&grp, Some((&pd[..], &t)));
    let qa = q.av.as_ref().unwrap();
    assert!(qa.tiers.windows(2).all(|w| (w[1].1 - w[0].1).abs() < 1e-9));
    assert!((q.launch[2] - q.launch[3]).abs() < 1e-9 && (q.launch[2] - q.launch[4]).abs() < 1e-9);
    let t2 = AvTime { len: 10.0, spread: 1.0, jitter: 0.0, next: 0.5 };
    let q2 = plan(&grp, Some((&pd[..], &t2)));
    let qa2 = q2.av.as_ref().unwrap();
    assert!((qa2.tiers[1].1 - qa2.tiers[0].1 - 5.0).abs() < 1e-9);
    assert!((q2.launch[2] - q2.launch[3] - 10.0 * (pd[2] - pd[3])).abs() < 1e-9);
    assert_eq!(q2.end, plan(&grp, Some((&d2[..], &t2))).end);
    let t3 = AvTime { len: 8.0, spread: 0.85, jitter: 8.0, next: 0.4 };
    assert_eq!(plan(&grp, Some((&pd[..], &t3))).end, plan(&grp, Some((&d2[..], &t3))).end);
    // 区切りの表は止める所とつながり、コマの数と合う
    let s = scenes(&grp, PAUSE, AV);
    assert!(s.iter().any(|x| x.name.starts_with("雪崩 3")) && s.iter().all(|x| x.start.is_finite() && x.end >= x.start));
    assert_eq!((s.last().unwrap().end * FPS).ceil() as usize, frames(&grp, PAUSE, AV));
}

#[test]
fn reverse_plan() {
    // 逆向きの型: 区切りの表はつながり、終わりがコマの数と合う。雪崩は極小 → 小 → 中の順に戻る（GDR-ANIM-014）
    let grp = vec![0, 1, 2, 2, 3, 3, 4, 4];
    for av in [false, true] {
        let s = scenes_rev(&grp, PAUSE, av.then_some(&AvTime::DEFAULT));
        assert!(s.iter().all(|x| x.start.is_finite() && x.end >= x.start - 1e-9));
        assert_eq!((s.last().unwrap().end * FPS).ceil() as usize, frames_rev(&grp, PAUSE, av.then_some(&AvTime::DEFAULT)));
        assert_eq!(s[0].start, 0.0);
    }
    let s = scenes_rev(&grp, PAUSE, AV);
    let order: Vec<&str> = s.iter().filter(|x| x.name.starts_with("雪崩で戻る")).map(|x| x.name.as_str()).collect();
    assert!(order[0].contains("極小") && order[1].contains("（小") && order[2].contains("（中"));
    let st: Vec<f64> = s.iter().filter(|x| x.name.starts_with("雪崩で戻る")).map(|x| x.start).collect();
    assert!(st.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn full_rects() {
    // 比が同じなら画面と一致、近ければ覆う（はみ出す）、遠ければ収まる（GDR-ANIM-011）
    let r = full_rect(800.0, 450.0, 1280.0, 720.0);
    assert!((r.0).abs() < 1e-9 && (r.2 - 1280.0).abs() < 1e-9 && (r.3 - 720.0).abs() < 1e-9);
    let r = full_rect(800.0, 500.0, 1280.0, 720.0);
    assert!(r.2 >= 1280.0 - 1e-9 && r.3 >= 720.0 - 1e-9);
    // 遠い比は、幅で収める倍率の 1 / 0.75 まで広げ（左右を 12.5% ずつ切る）、上下はぼかしで埋める
    let r = full_rect(800.0, 448.0, 720.0, 1280.0);
    assert!((r.2 - 960.0).abs() < 1e-9 && r.3 < 1280.0 && r.1 > 0.0);
    // 4:3 を 16:9 に: 境目で倍率が連続（1 画素違いで大きく変わらない）
    let (a, b) = (full_rect(800.0, 599.0, 1280.0, 720.0), full_rect(800.0, 601.0, 1280.0, 720.0));
    assert!((a.2 - b.2).abs() < 5.0);
}

#[test]
fn finer_tier() {
    // 6 つ目（超極小）の箱は時刻が延び、雪崩では 4 段目。席は極小と同じ（GDR-ANIM-012）
    let grp = vec![0, 1, 2, 3, 4, 5, 5];
    let p = plan(&grp, Some((&[0.5; 7], &AvTime::DEFAULT)));
    assert_eq!(p.av.as_ref().unwrap().tiers.iter().map(|t| t.0).collect::<Vec<_>>(), vec![2, 3, 4, 5]);
    assert_eq!((seat(4), seat(5)), (4, 4));
    let s = scenes(&grp, PAUSE, None);
    assert!(s.iter().any(|x| x.name.starts_with("箱 6（超極小")));
    assert_eq!((s.last().unwrap().end * FPS).ceil() as usize, frames(&grp, PAUSE, None));
    assert!(frames(&grp, PAUSE, None) > frames(&grp[..5], PAUSE, None));
    // 超極小は図形が 3000 を超えるときだけ。極小のうち 0.01% 未満だけが移る
    assert_eq!([0.02, 0.005].map(|p| fine_group(p, false)), [4, 4]);
    assert_eq!([0.02, 0.005, 0.05].map(|p| fine_group(p, true)), [4, 5, 3]);
    // 超極小だけが残る絵でも雪崩になる
    assert_eq!(plan(&[0, 5, 5], Some((&[0.5; 3], &AvTime::DEFAULT))).av.unwrap().g, 5);
}

#[test]
fn title_layouts() {
    // 題: 縦長は帯の分だけ絵が下がって画面に収まる・横長は配置が同じで上下の余白に置く（GDR-ANIM-015）
    let (a, b) = (layout(445, 800, false, false), layout(445, 800, false, true));
    assert!(b.oy >= a.oy + TITLE_BAND - 1e-9 && b.ly + LH as f64 <= b.by0 && b.ph < a.ph);
    let (c, d) = (layout(800, 448, true, false), layout(800, 448, true, true));
    assert_eq!((c.ox, c.oy, c.pw, c.ph), (d.ox, d.oy, d.pw, d.ph));
    let t = ("何の絵でしょう？".to_string(), Some("当ててみて".to_string()));
    let v = title_places(&d, true, &t);
    assert_eq!(v.len(), 2);
    assert!(v[0].1 + v[0].3 <= d.oy as usize && v[1].1 >= (d.oy + d.ph) as usize);
    let v = title_places(&b, false, &t);
    assert_eq!(v.len(), 1);
    assert!(v[0].4.contains("　") && v[0].1 + v[0].3 <= b.oy as usize);
    // 横長で縦に長い絵は余白が狭く、2 行とも出さない。片方が空の行は出さない
    assert!(title_places(&layout(600, 600, true, true), true, &t).is_empty());
    assert_eq!(title_places(&d, true, &(String::new(), Some("下".into()))).len(), 1);
    assert_eq!(title_places(&b, false, &(String::new(), Some("下".into())))[0].4, "下");
}

#[test]
fn layouts() {
    // 横長・縦長とも、絵・ラベル・箱が画面に収まり、横長の絵は左の枠・箱は右の列（GDR-ANIM-010）
    for &(w, h) in &[(800, 448), (448, 800), (600, 600)] {
        for land in [false, true] {
            let l = layout(w, h, land, false);
            let (sw, sh) = (l.dim.0 as f64, l.dim.1 as f64);
            assert!(l.ox >= 0.0 && l.oy >= 0.0 && l.ox + l.pw <= sw && l.oy + l.ph <= sh);
            assert!(l.bx0 < l.bx1 && l.by0 < l.by1 && l.bx1 <= sw && l.by1 <= sh && l.ly >= 0.0);
            assert!(l.tx + l.tw as f64 <= sw);
            if land {
                assert_eq!(l.dim, (1280, 720));
                assert!(l.ox + l.pw <= l.bx0);
            } else {
                assert_eq!(l.dim, (W, H));
                assert!(l.oy + l.ph <= l.ly);
            }
        }
    }
}

#[test]
fn polygons() {
    use crate::fit::Ellipse;
    let e = Geom::Ellipse(Ellipse { x: 10.0, y: 5.0, rx: 4.0, ry: 2.0, a: 0.0 });
    let p = polygon(&e);
    assert_eq!(p.len(), 24);
    assert!((area(&p) - PI * 8.0).abs() < 1.0);
    let t = Geom::Tri([(0.0, 0.0), (4.0, 0.0), (0.0, 3.0)]);
    assert_eq!(area(&polygon(&t)), 6.0);
}

#[test]
fn fill_nonzero_leaves_holes() {
    // 外 2..18・穴 7..13（逆向き）。穴の真ん中は塗らず、輪の中は塗る
    let mut buf = vec![0.0; 20 * 20 * 3];
    let outer = vec![(2.0, 2.0), (18.0, 2.0), (18.0, 18.0), (2.0, 18.0)];
    let hole = vec![(7.0, 7.0), (7.0, 13.0), (13.0, 13.0), (13.0, 7.0)];
    fill_nonzero(&mut buf, (20, 20), &[outer, hole], [255.0; 3], 1.0, None, 1.0);
    let at = |x: usize, y: usize| buf[(y * 20 + x) * 3];
    assert_eq!(at(10, 10), 0.0);
    assert_eq!(at(4, 10), 255.0);
    assert_eq!(at(0, 0), 0.0);
}

#[test]
fn stretch_maps_both_ways() {
    // 10〜11 秒を 3 秒に延ばし、11 秒で 1 秒止める
    let st = Stretch { segs: vec![(10.0, 11.0, 10.0, 13.0), (11.0, 11.0, 13.0, 14.0)] };
    assert_eq!(st.extra(), 3.0);
    assert_eq!(st.to_video(5.0), 5.0);
    assert!((st.to_video(10.5) - 11.5).abs() < 1e-12);
    assert_eq!(st.to_video(12.0), 15.0);
    assert!((st.to_real(11.5) - 10.5).abs() < 1e-12);
    assert_eq!(st.to_real(13.5), 11.0);
    assert_eq!(st.to_real(15.0), 12.0);
}
