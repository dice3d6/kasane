use super::file::Ch;
use super::*;

const BONES: &str = "# 名前 親 関節\nbody - 20 28\nhead body 20 12   # 首\nearL head 24 6\ntail body 8 20 4 14 6 6\n";

fn rig() -> Rig {
    parse_rig(BONES).unwrap()
}

fn motion(t: &str) -> Motion {
    parse_motion(t, &rig()).unwrap()
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

/// 奥の層（動かない）と、箱の形の手前の層
fn imgs() -> Vec<LayerImg> {
    let (w, h) = (40, 30);
    let back: Vec<f64> = (0..w * h * 3).map(|i| (i % 7) as f64 * 10.0).collect();
    let front: Vec<f64> = (0..w * h * 3).map(|i| 200.0 + (i % 5) as f64).collect();
    let bg: Vec<bool> = (0..w * h).map(|i| i % w > 2).collect();
    let m: Vec<bool> = (0..w * h).map(|i| (12..28).contains(&(i % w)) && (4..20).contains(&(i / w))).collect();
    vec![camera::prepare(&back, &bg, w, h, 0.0), camera::prepare(&front, &m, w, h, 0.0)]
}

/// 奥の層は動かず、手前の層を骨 at（`bone=` の値）に付ける
fn parts(at: Option<&str>) -> Vec<Part> {
    let (r, set) = (rig(), defaults());
    let at = [None, at.map(|v| r.attach(v).unwrap())];
    imgs().into_iter().zip(at).map(|(img, at)| Part::new(img, at, &r, (40, 30), 1.0, &set)).collect()
}

fn frame(ps: &[Part], t: &str, sec: f64, back: [f64; 3]) -> Vec<f64> {
    compose(ps, &rig(), &motion(t), sec, 1.0, (40, 30), back, &mut Sheet::default()).0
}

#[test]
fn reads_bones() {
    let r = rig();
    assert_eq!(r.names(), "body・head・earL・tail");
    assert_eq!((r.bones[0].parent, r.bones[2].parent), (None, Some(1)));
    assert!(r.bones[3].is_line() && !r.bones[1].is_line());
    for (t, msg) in [
        ("# だけ", "1 つもありません"),
        ("1a - 1 2", "骨の名前"),
        ("a - 1 2\na - 3 4", "2 行目: 骨の名前が重なって"),
        ("a", "親と座標がありません"),
        ("a - 1 2\nb c 3 4", "2 行目: 知らない親です: c"),
        ("b a 3 4\na - 1 2", "親は先の行に書く"),
        ("a - 1 2 3 4\nb a 5 6", "線の骨 a は親にできません"),
        ("a - 1 2 3", "x y の組"),
        ("a -", "x y の組"),
        ("a - 1 x", "座標が読めません: x"),
        ("a - 1 inf", "座標が読めません"),
        ("a - 1 2 1 2", "同じ場所"),
        ("a - 1 2 size=3", "知らないキー"),
        ("a - 1 2 soft=1", "soft は線の骨だけ"),
        ("a - 1 2 3 4 soft=0", "soft は 0.01〜1"),
        ("a - 1 2 soft=1 3 4", "soft は線の骨だけ"),
        ("a - 1 2 3 4 soft=1 5 6", "座標はキーより前"),
        ("a - 1 2 3 4 soft=1 soft=1", "2 回あります"),
    ] {
        let e = parse_rig(t).unwrap_err();
        assert!(e.contains(msg), "{t}: {e}");
    }
}

#[test]
fn reads_motion() {
    let m = motion("# 待つ\nlen=2 loop=off\nkey head ease=linear 0:0 1:10 2:-10\nwave tail amp=4 sec=2 lag=0.5\nwave tail.1 amp=1 sec=1");
    assert_eq!((m.len, m.looped, m.keys.len(), m.waves.len()), (2.0, false, 1, 2));
    assert_eq!(m.waves[1].ch, Ch::Joint(1));
    let d = motion("key head 0:0");
    assert_eq!((d.len, d.looped, d.frames(30.0)), (4.0, true, 120));
    for (t, msg) in [
        ("key head 0:0\nlen=3", "2 行目: len・loop は最初の行"),
        ("len=0", "len は 0 より大きく"),
        ("loop=yes", "on・off"),
        ("len=2 size=1", "知らないキー"),
        ("len=2 len=3", "2 回あります"),
        ("turn head 1", "行の頭は key・wave"),
        ("key", "骨の名前がありません"),
        ("key leg 0:0", "知らない骨です: leg（ある骨: body・head・earL・tail）"),
        ("key head.z 0:0", "点の骨 head で動かせるのは"),
        ("key tail.x 0:0", "線の骨 tail で動かせるのは、関節の番号 0〜1"),
        ("key tail.2 0:0", "関節の番号 0〜1"),
        ("key head", "時刻:数 がありません"),
        ("key head 1", "時刻:数 の形"),
        ("key head 0:0 5:1", "0〜4（len）"),
        ("key head 1:0 1:1", "増える順"),
        ("key head ease=fast 0:0", "smooth・linear・hold"),
        ("key head 0:0\nkey head 1:0", "key が 2 行あります"),
        ("key head.sx 0:0", "倍率は"),
        ("wave head sec=1", "amp= がありません"),
        ("wave head amp=1", "sec= がありません"),
        ("wave head amp=1 sec=0", "sec は 0 より大きい"),
        ("wave head amp=1 sec=1 lag=1", "lag は線の骨だけ"),
        ("wave head.sy amp=0.6 sec=1\nwave head.sy amp=-0.5 sec=2", "amp の合計は 1 より小さく"),
    ] {
        let e = parse_motion(t, &rig()).unwrap_err();
        assert!(e.contains(msg), "{t}: {e}");
    }
}

#[test]
fn values_at_a_time() {
    // smooth は両端で止まり真ん中が半分、範囲の外は端の値
    let m = motion("len=4\nkey head 1:0 2:10 3:-10");
    let v = |t| m.value(1, Ch::Angle, t, 0.0);
    assert_eq!((v(0.0), v(1.5), v(2.0), v(2.5), v(4.0)), (0.0, 5.0, 10.0, 0.0, -10.0));
    assert!(v(1.1) < 1.0 && v(2.05) <= 10.0);
    assert_eq!(motion("key head ease=linear 0:0 4:8").value(1, Ch::Angle, 1.0, 0.0), 2.0);
    assert_eq!(motion("key head ease=hold 0:3 2:8").value(1, Ch::Angle, 1.99, 0.0), 3.0);
    // 角度は足し算（何行でも足せる）
    let m = motion("key head 0:5\nwave head amp=2 sec=4\nwave head amp=1 sec=4 phase=0.25");
    assert!((m.value(1, Ch::Angle, 1.0, 0.0) - 7.0).abs() < 1e-9 && (m.value(1, Ch::Angle, 0.0, 0.0) - 6.0).abs() < 1e-9);
    // 倍率の wave は 1 のまわりで振れ、key には掛かる
    let m = motion("wave body.sy amp=0.02 sec=4\nkey head.sx 0:2\nwave head.sx amp=0.1 sec=4");
    let sy: Vec<f64> = (0..120).map(|f| m.value(0, Ch::Sy, f as f64 / 30.0, 0.0)).collect();
    assert!((sy.iter().sum::<f64>() / 120.0 - 1.0).abs() < 1e-9);
    assert!((sy[30] - 1.02).abs() < 1e-9 && (sy[90] - 0.98).abs() < 1e-9);
    assert!((m.value(1, Ch::Sx, 1.0, 0.0) - 2.2).abs() < 1e-9);
    assert_eq!(m.value(0, Ch::Sx, 1.0, 0.0), 1.0);
    // lag は道のりの割合で遅れる
    let m = motion("wave tail amp=1 sec=4 lag=1");
    assert!((m.value(3, Ch::Angle, 2.0, 1.0) - m.value(3, Ch::Angle, 1.0, 0.0)).abs() < 1e-9);
}

#[test]
fn seams_are_told() {
    let n = |t: &str| motion(t).seams(&rig(), 30.0);
    assert!(n("len=4\nkey head 0:0 1:9 4:0\nwave tail amp=1 sec=2\nwave body.sy amp=0.1 sec=0.8").is_empty());
    assert!(n("key head 0:0 4:360").is_empty() && n("key head.x 0:0 4:360").len() == 1);
    let v = n("len=4\nkey head 0:0 1:9\nwave tail.1 amp=1 sec=3");
    assert!(v.len() == 2 && v[0].contains("key head の最初の値 0 と最後の値 9") && v[1].contains("wave tail.1 の sec=3"), "{v:?}");
    assert!(n("len=4 loop=off\nkey head 0:0 1:9").is_empty());
    assert!(n("len=1.01")[0].contains("割り切れない"));
}

#[test]
fn children_follow_parents() {
    let r = rig();
    // 体を 90 度（時計回り）回すと、首の点も体の点のまわりに回る: (20,28) から上へ 16 → 右へ 16
    let w = r.world(&motion("key body 0:90"), 0.0, 1.0);
    assert!(near(w[1].apply(20.0, 12.0), (36.0, 28.0)));
    // 頭をさらに 90 度回すと、耳の点は 2 つの動きを合わせた所へ
    let w = r.world(&motion("key body 0:90\nkey head 0:90"), 0.0, 1.0);
    // 首から見た耳 (4,-6) → 頭で (6,4) → 体で (-4,6)
    assert!(near(w[2].apply(24.0, 6.0), (32.0, 34.0)));
    // 線の骨の根元も親に付いていく
    assert!(near(w[3].apply(8.0, 20.0), (28.0, 16.0)));
    // 親の倍率は子に伝わる（呼吸で頭が持ち上がる）
    let w = r.world(&motion("key body.sy 0:1.5"), 0.0, 1.0);
    assert!(near(w[1].apply(20.0, 12.0), (20.0, 4.0)));
    // x・y は親の向きに沿う: 体が 90 度なら、頭の x は下向き
    let w = r.world(&motion("key body 0:90\nkey head.x 0:5"), 0.0, 1.0);
    assert!(near(w[1].apply(20.0, 12.0), (36.0, 33.0)));
    // 評価の大きさ（k 倍）でも同じ所
    let m = motion("key body 0:30\nkey head.x 0:5\nkey head 0:20");
    let (a, b) = (r.world(&m, 0.0, 1.0)[2].apply(24.0, 6.0), r.world(&m, 0.0, 0.5)[2].apply(12.0, 3.0));
    assert!(near((a.0 / 2.0, a.1 / 2.0), b));
    // 逆の変形で元の点に戻る
    let x = r.world(&m, 0.0, 1.0)[2];
    let (u, v) = x.apply(3.0, 4.0);
    assert!(near(x.inverse().apply(u, v), (3.0, 4.0)));
}

#[test]
fn still_is_the_same_picture() {
    // 全部 0・動きなし・骨なしは、カメラの合成（止めた絵）とビットまで同じ
    let back = [20.0; 3];
    let ps = parts(Some("head"));
    let still = camera::compose(&imgs(), 40, 30, &[0.0; 2], &[1.0; 2]);
    for t in ["len=1", "key head 0:0\nkey body.sy 0:1\nkey body.x 0:0"] {
        assert_eq!(frame(&ps, t, 0.5, back), still, "{t}");
        assert_eq!(frame(&parts(Some("tail")), t, 0.5, back), still, "{t}");
    }
    // 骨に付いた層だけが動く
    assert_eq!(frame(&parts(None), "key head.x 0:5", 0.0, back), still);
    let moved = frame(&ps, "key head.x 0:5", 0.0, back);
    let at = |v: &[f64], x: usize, y: usize| v[(y * 40 + x) * 3];
    assert_eq!(at(&moved, 22, 10), at(&still, 17, 10));
    assert_eq!(at(&moved, 30, 25), at(&still, 30, 25));
    // 覆われない所は指定の色
    assert_eq!(at(&frame(&ps, "key head.x 0:5", 0.0, [7.0; 3]), 0, 0), 7.0);
}

#[test]
fn writes_frames() {
    let (r, m) = (rig(), motion("len=0.5\nwave head amp=20 sec=0.5\nwave body.sy amp=0.1 sec=0.25"));
    let (ps, scr) = (parts(Some("head")), Screen::new(40, 30, None));
    let run = |t: usize, m: &Motion, set: &Set| write(&ps, &r, m, 1.0, set, &scr, &FrameCfg { threads: t, memory: 1 << 30 }, crate::movie::mem).unwrap().0;
    let set = defaults();
    let out = run(3, &m, &set);
    // スレッドの数によらず同じ
    assert_eq!(out, run(1, &m, &set));
    let size = |o: &[u8]| (u32::from_be_bytes(o[20..24].try_into().unwrap()) as usize - 8) / (scr.fw * scr.fh * 3);
    assert_eq!(size(&out), 15);
    let mut f = defaults();
    f.force("fps", "60").unwrap();
    assert_eq!(size(&run(2, &m, &f)), 30);
    // 繰り返しのつなぎ目: 最後のコマの次（len の時刻）は最初のコマと同じ
    let (a, b) = (r.world(&m, 0.0, 1.0), r.world(&m, m.len, 1.0));
    assert!(a.iter().zip(&b).all(|(a, b)| near(a.apply(9.0, 9.0), b.apply(9.0, 9.0))));
}

/// 線の骨の試しに使う骨（まっすぐ右へ 2 区間）と、それに沿った帯の層（120×80）
const ARM: &str = "body - 10 70\narm body 20 40 50 40 90 40";
const SIZE: (usize, usize) = (120, 80);

fn band(y0: usize, y1: usize) -> LayerImg {
    let (w, h) = SIZE;
    let c: Vec<f64> = (0..w * h * 3).map(|i| 60.0 + (i / 3 % w) as f64 + (i / 3 / w) as f64).collect();
    let m: Vec<bool> = (0..w * h).map(|i| (16..94).contains(&(i % w)) && (y0..y1).contains(&(i / w))).collect();
    camera::prepare(&c, &m, w, h, 0.0)
}

fn bend(rig_text: &str, at: &str, img: &LayerImg, set: &Set) -> Bend {
    let r = parse_rig(rig_text).unwrap();
    let (b, range) = r.attach(at).unwrap();
    Bend::new(&r.bones[b], range, img, SIZE, 1.0, set)
}

fn painted(b: &Bend, img: &LayerImg, deg: &[f64]) -> (Vec<f64>, usize) {
    let mut out = vec![0.0; SIZE.0 * SIZE.1 * 3];
    let n = b.draw(img, deg, Mat::ID, SIZE, &mut Sheet::default(), &mut out);
    (out, n)
}

#[test]
fn attaches_layers() {
    let r = rig();
    assert_eq!((r.attach("head"), r.attach("tail"), r.attach("tail:1"), r.attach("tail:0-1")), (Ok((1, None)), Ok((3, None)), Ok((3, Some((1, 1)))), Ok((3, Some((0, 1))))));
    for (v, msg) in [("leg", "知らない骨です: leg（ある骨: body"), ("head:0", "区間を書けるのは線の骨だけ"), ("tail:2", "0〜1 の番号"), ("tail:1-0", "0〜1 の番号"), ("tail:", "0〜1 の番号"), ("tail:0-", "0〜1 の番号")] {
        let e = r.attach(v).unwrap_err();
        assert!(e.contains(msg), "{v}: {e}");
    }
}

#[test]
fn joint_angles() {
    // 番号なし（全部の関節）と関節だけの角度を足す。点の骨は空
    let r = rig();
    let j = r.joints(&motion("key tail 0:10\nkey tail.1 0:5"), 0.0);
    assert_eq!((j[1].len(), &j[3]), (0, &vec![10.0, 15.0]));
    // lag は関節までの道のりの割合で配る（根元は遅れない）
    let m = motion("wave tail amp=10 sec=4 lag=1");
    let a = r.bones[3].along(1);
    assert!(a > 0.4 && a < 0.5, "{a}");
    let (j, k) = (r.joints(&m, 1.0), r.joints(&m, 1.0 + a));
    assert!((j[3][0] - 10.0).abs() < 1e-9 && j[3][1] < 10.0 && (k[3][1] - 10.0).abs() < 1e-9);
}

#[test]
fn bend_by_nothing_is_the_same() {
    // 網目を通しても、角度 0 なら元の絵と同じ。1 画素の細い層も落とさない
    let set = defaults();
    for img in [band(32, 48), band(40, 41), band(45, 46)] {
        let (out, n) = painted(&bend(ARM, "arm", &img, &set), &img, &[0.0, 0.0]);
        let mut want = vec![0.0; out.len()];
        draw_rigid(&img, Mat::ID, SIZE, &mut want);
        assert_eq!(n, 0);
        assert!(want.iter().any(|v| *v > 0.0) && out.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-6));
    }
}

#[test]
fn bend_at_the_root_is_a_turn() {
    // 根元の関節だけを、折れるように（soft を小さく）回すと、丸ごと回した絵に近い
    let img = band(32, 48);
    let mut set = defaults();
    set.force("soft", "0.01").unwrap();
    let b = bend(ARM, "arm", &img, &set);
    let (out, n) = painted(&b, &img, &[30.0, 0.0]);
    let mut want = vec![0.0; out.len()];
    draw_rigid(&img, Mat::about((20.0, 40.0), 30.0, (0.0, 0.0), (1.0, 1.0)), SIZE, &mut want);
    // 根元より先（回した後の x が 30 より右）を比べる
    let far: Vec<usize> = (0..out.len()).filter(|i| i / 3 % SIZE.0 > 30).collect();
    let rmse = (far.iter().map(|&i| (out[i] - want[i]).powi(2)).sum::<f64>() / far.len() as f64).sqrt();
    assert!(n == 0 && rmse < 2.0, "裏返り {n}・違い {rmse}");
    // soft は骨のキーがオプションより強い。1 なら根元ではまだ向きが変わらず、先は同じ向きになる
    let soft = bend(&format!("{ARM} soft=1"), "arm", &img, &set);
    let (p, q) = (soft.moved(&[30.0, 0.0], 90.0, 40.0), b.moved(&[30.0, 0.0], 90.0, 40.0));
    assert!(p.1 > 45.0 && p.1 < q.1 - 3.0, "{p:?} {q:?}");
}

#[test]
fn split_layers_meet_at_the_joint() {
    // 2 つの層に分けた腕の継ぎ目（ひじの点とそのまわり）は、どちらの層でも同じ場所へ動く
    let (img, set) = (band(32, 48), defaults());
    let (u, f) = (bend(ARM, "arm:0", &img, &set), bend(ARM, "arm:1", &img, &set));
    for deg in [[-30.0, 0.0], [-30.0, -60.0], [40.0, 20.0]] {
        for y in [36.0, 40.0, 44.0] {
            let (a, b) = (u.moved(&deg, 50.0, y), f.moved(&deg, 50.0, y));
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.7, "{deg:?} {y}: {a:?} {b:?}");
        }
        // 上腕は、ひじの角度では動かない
        assert_eq!(u.moved(&deg, 35.0, 40.0), u.moved(&[deg[0], 0.0], 35.0, 40.0));
    }
}

#[test]
fn folds_are_counted() {
    let img = band(20, 60);
    let set = defaults();
    let b = bend(&format!("{ARM} soft=0.01"), "arm", &img, &set);
    assert_eq!(painted(&bend(ARM, "arm", &img, &set), &img, &[0.0, 20.0]).1, 0);
    assert!(painted(&b, &img, &[0.0, 150.0]).1 > 0);
    // 頂点 1 つが付く点の数の上限
    assert!(b.size().1 > 4);
    let mut few = defaults();
    few.force("blend-max", "4").unwrap();
    assert_eq!(bend(ARM, "arm", &img, &few).size().1, 4);
    // 動画では、骨ごとにいちばん多かった時刻と数を 1 行で知らせ、スレッドの数によらない
    let r = parse_rig(&format!("{ARM} soft=0.01")).unwrap();
    let m = parse_motion("len=1 loop=off\nkey arm.1 0:0 0.5:150 1:0", &r).unwrap();
    let ps = [Part::new(img, Some(r.attach("arm").unwrap()), &r, SIZE, 1.0, &set)];
    let run = |t: usize| write(&ps, &r, &m, 1.0, &set, &Screen::new(SIZE.0, SIZE.1, None), &FrameCfg { threads: t, memory: 1 << 30 }, crate::movie::mem).unwrap();
    let (a, b) = (run(3), run(1));
    assert_eq!(a, b);
    assert!(a.1.len() == 1 && a.1[0].contains("骨 arm: ") && a.1[0].contains("0.50 秒で"), "{:?}", a.1);
}
