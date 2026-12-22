//! 投げる動画 `--toss`（GDR-ANIM-059）: 1 組の破片（`share`）が、重力と一定の回転だけで絵から絵へ飛び、着地するたびに次の絵になる。
//! 長さの単位は評価の画素で、y は下向き。画面に収まらないときは描くときだけ縮める。

use crate::fit::{Shape, Target};
use crate::geom::{Ellipse, Geom};
use crate::movie::{self, FrameCfg, Open, Screen, Sink};
use crate::opts::{Set, Spec, Ty};
use crate::rng::hash01;
use crate::share::{self, Piece, Side};
use std::f64::consts::PI;

/// オプションの頭の名前
pub const PREFIX: &str = "--toss-";

/// `-n` が無いときの破片の数
pub const DEFAULT_SHAPES: usize = 12000;

/// `-a` が無いときの不透明度（薄いと下の破片の、別の絵のための色がにじむ）
pub const DEFAULT_ALPHA: f64 = 0.94;

/// 絵の数の上限（入力を含む）
pub const MAX_PICS: usize = 12;

/// 動画のコマ毎秒（`movie` の出口と同じ）
const FPS: f64 = 30.0;

/// 画面の長いほうの上限（画素）
const MAX_LONG: f64 = 1920.0;

/// 1 枚目より前にさかのぼる長さの上限（飛行の長さの倍数）
const BACK_MAX: f64 = 3.0;

/// 裏返るときの幅の下限・コマの中でぶれを撮る割合
const THIN: f64 = 0.06;
const SHUTTER: f64 = 0.6;

/// 乱数の鍵（回転・裏返りの数・裏返りの軸）
const KEY_SPIN: u64 = 0x746f_7373_0001;
const KEY_FLIP: u64 = 0x746f_7373_0002;
const KEY_AXIS: u64 = 0x746f_7373_0003;
/// 飛び立つ・着く時刻のばらつきと、裏返る時刻のばらつき
const KEY_UP: u64 = 0x746f_7373_0004;
const KEY_LAND: u64 = 0x746f_7373_0005;
const KEY_LEAN: u64 = 0x746f_7373_0006;

/// オプションの表（GDR-ANIM-059 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "to", ty: Ty::Text(""), help: "次の絵（必ず書く。カンマで 11 枚まで。順に着地して見せる。同じ絵を何度書いてもよい）" },
    Spec { name: "dir", ty: Ty::Text("auto"), help: "飛ぶ向き。飛行ごとに down・up・right・left・hop（その場で跳ねる）をカンマで。足りなければ最後の語をくり返す。auto は最初が down・その後は hop" },
    Spec { name: "at", ty: Ty::Text(""), help: "絵ごとの表示位置（--toss-dir の代わり。入力の絵から順に「横,縦」を / で並べる。画面の % で、0,0 が左上・100,100 が右下。端でも絵は切れない。足りなければ最後の場所をくり返す。例 0,0/100,100/50,50）" },
    Spec { name: "screen", ty: Ty::Nums(1.0, 12.0, "2,2"), help: "--toss-at の画面の広さ（いちばん大きい絵の、横に何枚ぶん,縦に何枚ぶん。--aspect を付けると、その比まで広げた画面の中の % になる）" },
    Spec { name: "side", ty: Ty::Choice(&["each", "two", "one"], "each"), help: "破片の色の持ち方（each 絵ごとの色。次の色は破片が裏返って出る・two 表と裏の 2 色だけ・one 1 色のまま変わらない。少ないほど絵は粗くなる）" },
    Spec { name: "start", ty: Ty::Choice(&["fly", "rest"], "fly"), help: "1 枚目の見せ方（fly 画面の外から飛んできて、通り過ぎる一瞬だけ絵になる・rest 止まった絵から始まる）" },
    Spec { name: "sec", ty: Ty::Num(0.3, 10.0, 1.2), help: "1 回の飛行の長さ（秒）" },
    Spec { name: "hold", ty: Ty::Num(0.0, 30.0, 1.2), help: "着地して止まる長さ（秒。rest の 1 枚目と最後の絵も）" },
    Spec { name: "spread", ty: Ty::Num(0.0, 0.8, 0.5), help: "破片ごとの、飛び立つ時刻と着く時刻のばらつき（sec の倍数。0 で全部が同時。大きいほど散らばり、先に着いた破片から絵が組み上がる）" },
    Spec { name: "arc", ty: Ty::Num(0.0, 3.0, 0.25), help: "同じ高さへ跳ぶ弧の高さ（絵の高さの倍数。重力の強さが決まる。0.25 なら down の 1 枚目が弧の頂点になる。0 でまっすぐ）" },
    Spec { name: "gap", ty: Ty::Num(0.0, 1.0, 0.05), help: "絵の場所と場所の間（絵の長い辺の倍数）" },
    Spec { name: "slow", ty: Ty::Num(0.01, 1.0, 0.05), help: "1 枚目を通るときの速さ（1 でスローなし。start fly だけ）" },
    Spec { name: "slow-sec", ty: Ty::Num(0.05, 3.0, 0.35), help: "スローの効く幅（大きいほど長い。start fly だけ）" },
    Spec { name: "spin", ty: Ty::Num(0.0, 10.0, 1.0), help: "1 回の飛行で回る半回転の数の上限（破片ごとに乱数）" },
    Spec { name: "flip", ty: Ty::Num(0.0, 9.0, 3.0), help: "1 回の飛行で裏返る半回転の数の上限（破片ごとに乱数。each・two は奇数だけなので 1 以上）" },
    Spec { name: "flip-spread", ty: Ty::Num(0.0, 0.9, 0.7), help: "破片ごとの、裏返る時刻のばらつき（0 で全部が同時に真横を向く）" },
    Spec { name: "mix", ty: Ty::Num(0.0, 1.0, 0.25), help: "破片どうしの行き先の入り混じり（絵の長い辺の倍数。0 で絵の形のまま動く）" },
    Spec { name: "size", ty: Ty::Num(0.3, 3.0, 1.0), help: "破片の大きさの倍率" },
    Spec { name: "blur", ty: Ty::Num(1.0, 16.0, 6.0), help: "速い所で 1 コマを分けて描く数（1 でぶれなし）" },
    Spec { name: "back", ty: Ty::Color("121214"), help: "まわりの色" },
];

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 飛ぶ向き（隣のマスへの列と行）
fn step(w: &str) -> Option<(i32, i32)> {
    Some(match w {
        "down" => (0, 1),
        "up" => (0, -1),
        "right" => (1, 0),
        "left" => (-1, 0),
        "hop" => (0, 0),
        _ => return None,
    })
}

/// 表から読んだ値
#[derive(Clone, Debug, PartialEq)]
pub struct Cfg {
    pub to: Vec<String>,
    /// 飛行ごとの向き
    pub steps: Vec<(i32, i32)>,
    /// 絵ごとの表示位置（0〜1。--toss-at のとき）と、そのときの画面の広さ（絵の何枚ぶん）
    pub at: Option<Vec<(f64, f64)>>,
    pub room: (f64, f64),
    pub side: Side,
    pub rest: bool,
    /// 1 回の飛行と、止まる長さ（コマ）
    pub fly: usize,
    pub hold: usize,
    pub spread: f64,
    pub arc: f64,
    pub gap: f64,
    pub slow: f64,
    pub slow_sec: f64,
    pub spin: u32,
    pub flip: u32,
    pub flip_spread: f64,
    pub mix: f64,
    pub size: f64,
    pub blur: usize,
    pub back: [f64; 3],
}

impl Cfg {
    pub fn from(s: &Set) -> Result<Cfg, String> {
        let list = |k: &str| s.str(k).split(',').map(|x| x.trim().to_string()).collect::<Vec<_>>();
        if s.str("to").trim().is_empty() {
            return Err("--toss は --toss-to 絵,絵…（次の絵）と一緒に使います".into());
        }
        let to = list("to");
        if to.iter().any(|x| x.is_empty()) {
            return Err(format!("--toss-to に空の名前があります（絵をカンマで並べます。名前にカンマのある絵は使えません）: {}", s.str("to")));
        }
        if to.len() >= MAX_PICS {
            return Err(format!("--toss-to は {} 枚までです: {} 枚", MAX_PICS - 1, to.len()));
        }
        let dirs = list("dir");
        let mut steps = Vec::new();
        if dirs == ["auto"] {
            steps.push((0, 1));
            steps.resize(to.len(), (0, 0));
        } else {
            for d in &dirs {
                steps.push(step(d).ok_or_else(|| format!("--toss-dir は auto か、down・up・right・left・hop をカンマで並べます: {}", s.str("dir")))?);
            }
            if steps.len() > to.len() {
                return Err(format!("--toss-dir の数（{}）が、飛行の数（--toss-to の {} 枚）より多くあります", steps.len(), to.len()));
            }
            steps.resize(to.len(), steps[steps.len() - 1]);
        }
        let mut at = None;
        if s.is_given("at") {
            if s.is_given("dir") {
                return Err("--toss-at と --toss-dir は一緒に使えません（どちらも絵の場所を決めます）".into());
            }
            let bad = || format!("--toss-at は「横,縦」（0〜100）を / で並べます（例 0,0/100,100/50,50）: {}", s.str("at"));
            let mut v = Vec::new();
            for p in s.str("at").split('/') {
                let n: Vec<f64> = p.split(',').map(|x| x.trim().parse::<f64>().ok().filter(|x| (0.0..=100.0).contains(x)).ok_or_else(bad)).collect::<Result<_, _>>()?;
                let [x, y] = n[..] else { return Err(bad()) };
                v.push((x / 100.0, y / 100.0));
            }
            if v.len() > to.len() + 1 {
                return Err(format!("--toss-at の数（{}）が、絵の数（入力を入れて {} 枚）より多くあります", v.len(), to.len() + 1));
            }
            v.resize(to.len() + 1, v[v.len() - 1]);
            at = Some(v);
        } else if s.is_given("screen") {
            return Err("--toss-screen は --toss-at と一緒に使います".into());
        }
        let [rx, ry] = s.nums("screen")[..] else {
            return Err(format!("--toss-screen は「横,縦」の 2 つの数です（例 2,1）: {}", s.str("screen")));
        };
        for k in ["spin", "flip", "blur"] {
            if s.num(k).fract() != 0.0 {
                return Err(format!("{PREFIX}{k} は整数です: {}", s.num(k)));
            }
        }
        let side = match s.str("side") {
            "two" => Side::Two,
            "one" => Side::One,
            _ => Side::Each,
        };
        if side != Side::One && s.num("flip") < 1.0 {
            return Err(format!("--toss-flip 0 は --toss-side one と一緒に使います（{} は、裏返って次の絵の色を出す）", s.str("side")));
        }
        let rest = s.str("start") == "rest";
        if rest && let Some(k) = ["slow", "slow-sec"].iter().find(|k| s.is_given(k)) {
            return Err(format!("{PREFIX}{k} は --toss-start fly と一緒に使います（rest には通り過ぎる絵が無い）"));
        }
        let f = |k: &str| ((s.num(k) * FPS).round() as usize).max(1);
        Ok(Cfg { to, steps, at, room: (rx, ry), side, rest, fly: f("sec"), hold: f("hold"), spread: s.num("spread"), arc: s.num("arc"), gap: s.num("gap"), slow: s.num("slow"), slow_sec: s.num("slow-sec"), spin: s.num("spin") as u32, flip: s.num("flip") as u32, flip_spread: s.num("flip-spread"), mix: s.num("mix"), size: s.num("size"), blur: s.num("blur") as usize, back: s.color("back") })
    }
}

/// 1 コマの時刻
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// 絵 k が、できている
    Still(usize),
    /// 飛行 k の時刻 t（秒。1 枚目より前は負）と、次のコマまでに進む秒
    Fly(usize, f64, f64),
}

/// 場面: 破片と、絵ごとの場所
pub struct Scene {
    v: Vec<Piece>,
    c: share::Cfg,
    cfg: Cfg,
    /// 絵の左上（まわりの間を含む画面の左上から）
    at: Vec<(f64, f64)>,
    /// マスの高さ・画面の大きさ（縮める前）
    cell_h: f64,
    w: f64,
    h: f64,
}

/// 画面: 縮める倍率と、場面の左上の場所
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub k: f64,
    pub w: usize,
    pub h: usize,
    ox: f64,
    oy: f64,
}

impl Scene {
    /// sizes は絵の大きさ（評価の画素）。aspect は画面の比（表示位置を指定したとき、その比まで広げた中に置く）
    pub fn new(v: Vec<Piece>, sizes: &[(usize, usize)], c: share::Cfg, cfg: Cfg, aspect: Option<(usize, usize)>) -> Scene {
        let most = |f: fn(&(usize, usize)) -> usize| sizes.iter().map(f).max().unwrap_or(1) as f64;
        let gap = cfg.gap * most(|s| s.0.max(s.1));
        let (cw, ch) = (most(|s| s.0) + gap, most(|s| s.1) + gap);
        if let Some(p) = &cfg.at {
            let (mut w, mut h) = (cw * cfg.room.0, ch * cfg.room.1);
            if let Some((a, b)) = aspect {
                let r = a as f64 / b as f64;
                (w, h) = (w.max(h * r), h.max(w / r));
            }
            // 0 なら左か上の端・1 なら右か下の端に付く（間の半分だけ空ける）
            let at = p.iter().zip(sizes).map(|(p, s)| (gap / 2.0 + p.0 * (w - gap - s.0 as f64), gap / 2.0 + p.1 * (h - gap - s.1 as f64))).collect();
            return Scene { v, c, cfg, at, cell_h: ch, w, h };
        }
        let mut cells = vec![(0i32, 0i32)];
        for d in &cfg.steps {
            let l = cells[cells.len() - 1];
            cells.push((l.0 + d.0, l.1 + d.1));
        }
        let ends = |f: fn(&(i32, i32)) -> i32| (cells.iter().map(f).min().unwrap(), cells.iter().map(f).max().unwrap());
        let ((x0, x1), (y0, y1)) = (ends(|c| c.0), ends(|c| c.1));
        let at = cells.iter().zip(sizes).map(|(c, s)| (((c.0 - x0) as f64 + 0.5) * cw - s.0 as f64 / 2.0, ((c.1 - y0) as f64 + 0.5) * ch - s.1 as f64 / 2.0)).collect();
        Scene { v, c, cfg, at, cell_h: ch, w: (x1 - x0 + 1) as f64 * cw, h: (y1 - y0 + 1) as f64 * ch }
    }

    /// 画面の大きさ。長いほうが上限を超えたら、場面ごと縮める
    pub fn view(&self, aspect: Option<(usize, usize)>) -> View {
        let scr = |k: f64| Screen::new(((self.w * k).round() as usize).max(1), ((self.h * k).round() as usize).max(1), aspect);
        // 倍率は丸める前の長さで決める（丸めた後の長さで決めると、16:9 が 1920×1078 のような半端な大きさになる）
        let r = aspect.map(|(a, b)| a as f64 / b as f64);
        let (w, h) = r.map_or((self.w, self.h), |r| (self.w.max(self.h * r), self.h.max(self.w / r)));
        let mut k = (MAX_LONG / w.max(h)).min(1.0);
        let mut s = scr(k);
        // 切り上げで上限を超えることがある
        while s.fw.max(s.fh) as f64 > MAX_LONG {
            k *= 0.9998;
            s = scr(k);
        }
        View { k, w: s.fw, h: s.fh, ox: (s.fw as f64 - self.w * k) / 2.0, oy: (s.fh as f64 - self.h * k) / 2.0 }
    }

    /// 1 回の飛行の長さ（秒）と、重力（画素 ÷ 秒²）
    fn flight(&self) -> (f64, f64) {
        let t = self.cfg.fly as f64 / FPS;
        (t, 8.0 * self.cfg.arc * self.cell_h / (t * t))
    }

    /// 破片 i の、絵 k での場所と向き
    fn spot(&self, i: usize, k: usize) -> (f64, f64, f64) {
        let s = self.v[i].spots[k];
        (s.x + self.at[k].0, s.y + self.at[k].1, s.a)
    }

    /// 1 枚目を通り過ぎる飛行か（その前から飛んでいる）
    fn passing(&self, g: usize) -> bool {
        g == 0 && !self.cfg.rest
    }

    fn rand(&self, key: u64, i: usize, g: usize) -> f64 {
        hash01(self.c.seed ^ key, i as u64, g as u64)
    }

    /// 破片 i が、飛行 g で飛び立つ時刻と着く時刻。1 枚目を通り過ぎる飛行は、全部が時刻 0 に 1 枚目の場所にある
    fn window(&self, i: usize, g: usize) -> (f64, f64) {
        let (len, s) = (self.flight().0, self.cfg.spread);
        let r = |key: u64| self.rand(key, i, g) * s * len;
        if self.passing(g) { (0.0, len - r(KEY_LAND)) } else { (r(KEY_UP) / 2.0, len - r(KEY_LAND) / 2.0) }
    }

    /// 破片 i の、飛行 g の時刻 t の進み（0 飛び立つ・1 着く。通り過ぎる飛行の 1 枚目より前は負）
    fn progress(&self, i: usize, g: usize, t: f64) -> f64 {
        let (s, e) = self.window(i, g);
        ((t - s) / (e - s)).clamp(if self.passing(g) { f64::NEG_INFINITY } else { 0.0 }, 1.0)
    }

    /// 破片 i の、飛行 g の時刻 t の場所。飛んでいる間は、最初の速さと重力だけで決まる
    fn place(&self, i: usize, g: usize, t: f64) -> (f64, f64) {
        let gr = self.flight().1;
        let (a, b) = (self.spot(i, g), self.spot(i, g + 1));
        let u = self.progress(i, g, t);
        if u == 1.0 {
            return (b.0, b.1);
        }
        let (s, e) = self.window(i, g);
        let len = e - s;
        let t = u * len;
        (a.0 + (b.0 - a.0) * t / len, a.1 + ((b.1 - a.1) / len - gr * len / 2.0) * t + gr * t * t / 2.0)
    }

    /// 破片 i の、飛行 g の時刻 t の図形（場面の座標）
    fn shape(&self, i: usize, g: usize, t: f64) -> Shape {
        let p = &self.v[i];
        let r = |key: u64| self.rand(key, i, g);
        let (x, y) = self.place(i, g, t);
        let u = self.progress(i, g, t);
        // 180 度回しても同じ形なので、向きの差は ±90 度に寄せる
        let (a, b) = (self.spot(i, g).2, self.spot(i, g + 1).2);
        let d = (b - a) - ((b - a) / PI).round() * PI;
        let spin = (r(KEY_SPIN) * (2 * self.cfg.spin + 1) as f64).floor() - self.cfg.spin as f64;
        let one = self.cfg.side == Side::One;
        let flip = if one { (r(KEY_FLIP) * (self.cfg.flip + 1) as f64).floor() } else { 1.0 + 2.0 * (r(KEY_FLIP) * self.cfg.flip.div_ceil(2) as f64).floor() };
        // 裏返る時刻を破片ごとに早めるか遅らせる。そろえると、真ん中で全部が真横を向いて画面が暗くなる
        let lean = (2.0 * r(KEY_LEAN) - 1.0) * self.cfg.flip_spread;
        let turn = u + lean * u * (1.0 - u.max(0.0));
        let co = (PI * flip * turn).cos();
        let q = co.abs().max(THIN);
        let (qx, qy) = if r(KEY_AXIS) < 0.5 { (q, 1.0) } else { (1.0, q) };
        let e = Ellipse { x, y, rx: p.rx * qx, ry: p.ry * qy, a: a + (d + spin * PI) * u };
        Shape { e: share::geom(self.c.rect, e), color: p.colors[self.cfg.side.face(if co >= 0.0 { g } else { g + 1 })], delta: 0.0 }
    }

    /// 全部の破片が、飛行 0 の時刻 t に画面の外にあるか
    fn clear(&self, v: &View, t: f64) -> bool {
        (0..self.v.len()).all(|i| {
            let (x, y) = self.place(i, 0, t);
            let (x, y) = (x * v.k + v.ox, y * v.k + v.oy);
            let r = self.v[i].rx.hypot(self.v[i].ry) * v.k + 1.0;
            x < -r || y < -r || x > v.w as f64 + r || y > v.h as f64 + r
        })
    }

    /// コマの並び。2 つ目は、破片が画面に残ったまま始まるか
    pub fn times(&self, v: &View) -> (Vec<At>, bool) {
        let c = &self.cfg;
        let len = self.flight().0;
        let mut o = Vec::new();
        let mut cut = false;
        let holds = |o: &mut Vec<At>, k: usize| o.extend(std::iter::repeat_n(At::Still(k), c.hold));
        // 等しい刻みの飛行。着地のコマは止まっている絵
        let even = |o: &mut Vec<At>, g: usize| o.extend((1..c.fly).map(|i| At::Fly(g, i as f64 / FPS, 1.0 / FPS)));
        if c.rest {
            holds(&mut o, 0);
            even(&mut o, 0);
        } else {
            // 1 枚目（時刻 0）をちょうど通り、その前後をゆっくりにする
            let next = |t: f64| (c.slow + (t.abs() / c.slow_sec).powf(1.6)).min(1.0) / FPS;
            let mut before = Vec::new();
            let mut t = 0.0;
            loop {
                let d = next(t);
                t -= d;
                before.push(At::Fly(0, t, d));
                if self.clear(v, t) {
                    break;
                }
                if t < -BACK_MAX * len {
                    cut = true;
                    break;
                }
            }
            o.extend(before.into_iter().rev());
            let mut t = 0.0;
            while t < len - 1e-9 {
                let d = next(t).min(len - t);
                o.push(At::Fly(0, t, d));
                t += d;
            }
        }
        holds(&mut o, 1);
        for g in 1..c.steps.len() {
            even(&mut o, g);
            holds(&mut o, g + 1);
        }
        (o, cut)
    }

    /// 1 コマを描く
    fn draw(&self, t: &Target, v: &View, cur: &mut [f64], at: impl Fn(usize) -> Shape) {
        for p in cur.as_chunks_mut::<3>().0 {
            p.copy_from_slice(&self.cfg.back);
        }
        for i in 0..self.v.len() {
            let s = at(i);
            let (Geom::Rect(e) | Geom::Ellipse(e)) = s.e else { unreachable!("破片は長方形か楕円") };
            let e = Ellipse { x: e.x * v.k + v.ox, y: e.y * v.k + v.oy, rx: e.rx * v.k, ry: e.ry * v.k, a: e.a };
            t.cover(&share::geom(self.c.rect, e), |i, w| {
                for q in 0..3 {
                    cur[i + q] += self.c.alpha * w * (s.color[q] - cur[i + q]);
                }
            });
        }
    }

    /// 絵 k ができているコマ
    fn still(&self, t: &Target, v: &View, k: usize) -> Vec<f64> {
        let mut cur = vec![0.0; v.w * v.h * 3];
        self.draw(t, v, &mut cur, |i| {
            let s = self.v[i].shape(k, &self.c);
            Shape { e: s.e.moved(self.at[k].0, self.at[k].1, 0.0), ..s }
        });
        cur
    }

    /// 飛んでいるコマ。速い所は分けて描いて平均する
    fn flying(&self, t: &Target, v: &View, cur: &mut [f64], sum: &mut [f64], (g, at, d): (usize, f64, f64)) {
        let n = ((self.cfg.blur as f64 * d * FPS).round() as usize).max(1);
        if n == 1 {
            return self.draw(t, v, cur, |i| self.shape(i, g, at));
        }
        sum.fill(0.0);
        for k in 0..n {
            self.draw(t, v, cur, |i| self.shape(i, g, at + d * SHUTTER * k as f64 / n as f64));
            sum.iter_mut().zip(&*cur).for_each(|(s, c)| *s += c);
        }
        cur.iter_mut().zip(sum).for_each(|(c, s)| *c = *s / n as f64);
    }
}

/// 動画を書く
pub fn write<S: Sink>(sc: &Scene, v: &View, times: &[At], fc: &FrameCfg, open: impl Open<S>) -> Result<S::Out, String> {
    let t = share::canvas(v.w, v.h, sc.c.alpha);
    let bytes = |cur: &[f64]| movie::frame(cur, v.w, v.h).0;
    // 止まっているコマは 1 回描いて写す
    let ks: Vec<usize> = (0..sc.at.len()).collect();
    let still = |k: usize| bytes(&sc.still(&t, v, k));
    let mut stills: Vec<Vec<u8>> = Vec::new();
    for part in ks.chunks(movie::frame_workers(fc, (v.w * v.h * 27) as u64, ks.len()).0) {
        stills.extend(std::thread::scope(|s| {
            let still = &still;
            let hs: Vec<_> = part.iter().map(|&k| s.spawn(move || still(k))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()
        }));
    }
    let mut mov = open(v.w, v.h, times.len()).map_err(|e| e.to_string())?;
    let per = (v.w * v.h * 51) as u64;
    let buf = || vec![0.0; v.w * v.h * 3];
    let mut works: Vec<(Vec<f64>, Vec<f64>, Vec<u8>)> = (0..movie::frame_workers(fc, per, times.len()).0).map(|_| (buf(), buf(), Vec::new())).collect();
    movie::push_frames(
        &mut mov,
        times.len(),
        &mut works,
        |(cur, sum, out), f| {
            match times[f] {
                At::Still(k) => out.clone_from(&stills[k]),
                At::Fly(g, at, d) => {
                    sc.flying(&t, v, cur, sum, (g, at, d));
                    *out = bytes(cur);
                }
            }
            Ok(())
        },
        |w| &w.2,
    )?;
    mov.finish().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::share::{Pic, tests::pic};

    fn cfg(s: &str) -> Result<Cfg, String> {
        let mut d = defaults();
        let mut it = s.split_whitespace().map(String::from);
        while let Some(a) = it.next() {
            assert!(d.take(&a, &mut it)?);
        }
        Cfg::from(&d)
    }

    fn scene(s: &str, n: usize, pics: &[Pic]) -> Scene {
        let names = vec!["x.png"; pics.len() - 1].join(",");
        let cfg = cfg(&format!("--toss-to {names} {s}")).unwrap();
        let c = share::Cfg { n, size: cfg.size, alpha: DEFAULT_ALPHA, rect: true, side: cfg.side, mix: cfg.mix, back: cfg.back, seed: 3, threads: 4 };
        let sizes: Vec<_> = pics.iter().map(|p| (p.w, p.h)).collect();
        Scene::new(share::make(pics, &c), &sizes, c, cfg, None)
    }

    fn three() -> [Pic; 3] {
        [pic(60, 50, 0), pic(40, 56, 1), pic(50, 50, 2)]
    }

    const DIRS: [&str; 5] = ["down", "up", "right", "left", "hop"];

    #[test]
    fn checks_values() {
        let err = |s: &str, k: &str| {
            let e = cfg(s).unwrap_err();
            assert!(e.contains(k), "{s}: {e}");
        };
        let c = cfg("--toss-to a,b,c").unwrap();
        assert_eq!(c.steps, [(0, 1), (0, 0), (0, 0)]);
        assert_eq!(cfg("--toss-to a,b,c --toss-dir right,left").unwrap().steps, [(1, 0), (-1, 0), (-1, 0)]);
        assert_eq!((c.fly, c.hold), (36, 36));
        err("", "--toss-to 絵");
        err("--toss-to a,", "空の名前");
        err("--toss-to a,b,c,d,e,f,g,h,i,j,k,l", "11 枚まで");
        err("--toss-to a,b --toss-dir right,", "--toss-dir は auto か");
        err("--toss-to a,b --toss-dir auto,left", "--toss-dir は auto か");
        err("--toss-to a --toss-dir right,left", "より多く");
        let c = cfg("--toss-to a,b,c --toss-at 0,0/100,50").unwrap();
        assert_eq!(c.at.unwrap(), [(0.0, 0.0), (1.0, 0.5), (1.0, 0.5), (1.0, 0.5)]);
        err("--toss-to a --toss-at 0,0/1", "/ で並べます");
        err("--toss-to a --toss-at 0,0/1,101", "/ で並べます");
        err("--toss-to a --toss-at 0,0/", "/ で並べます");
        err("--toss-to a --toss-at 0,0/1,1/2,2", "より多く");
        err("--toss-to a --toss-at 0,0 --toss-dir left", "一緒に使えません");
        err("--toss-to a --toss-screen 2,1", "--toss-at と一緒");
        err("--toss-to a --toss-at 0,0 --toss-screen 2", "2 つの数");
        err("--toss-to a --toss-spin 0.5", "整数");
        err("--toss-to a --toss-flip 1.5", "整数");
        err("--toss-to a --toss-blur 2.5", "整数");
        err("--toss-to a --toss-flip 0", "--toss-side one");
        assert!(cfg("--toss-to a --toss-flip 0 --toss-side one").is_ok());
        err("--toss-to a --toss-start rest --toss-slow 1", "--toss-start fly");
    }

    /// 重力と最初の速さだけを小さい刻みで足し上げても、次の絵の場所に着く
    #[test]
    fn free_flight_lands() {
        for d in DIRS {
            let sc = scene(&format!("--toss-dir {d}"), 40, &three());
            let g = sc.flight().1;
            for k in 0..2 {
                for i in 0..40 {
                    let (n, a) = (2000, sc.spot(i, k));
                    let (from, to) = sc.window(i, k);
                    let len = to - from;
                    let e = sc.place(i, k, from + 1e-6);
                    let dt = len / n as f64;
                    let (vx, mut vy) = ((e.0 - a.0) / 1e-6, (e.1 - a.1) / 1e-6);
                    let (mut x, mut y) = (a.0, a.1);
                    for _ in 0..n {
                        x += vx * dt;
                        y += vy * dt + g * dt * dt / 2.0;
                        vy += g * dt;
                    }
                    let b = sc.spot(i, k + 1);
                    assert!((x - b.0).hypot(y - b.1) < 0.02, "{d}: {x},{y} / {b:?}");
                }
            }
        }
    }

    /// 着地したコマは、その絵の並びをそのまま重ねた絵。飛行の終わりともつながる
    #[test]
    fn lands_on_the_picture() {
        for side in ["each", "two", "one"] {
            for d in DIRS {
                let sc = scene(&format!("--toss-dir {d} --toss-side {side} --toss-gap 0"), 200, &[pic(48, 48, 0), pic(48, 48, 1), pic(48, 48, 2)]);
                let v = sc.view(None);
                let t = share::canvas(v.w, v.h, sc.c.alpha);
                for k in 0..3 {
                    let cur = sc.still(&t, &v, k);
                    let flat = share::paint(&sc.v, k, 48, 48, &sc.c);
                    let (ox, oy) = ((sc.at[k].0 + v.ox).round() as usize, (sc.at[k].1 + v.oy).round() as usize);
                    let mut far: f64 = 0.0;
                    for y in 0..48 {
                        for x in 0..48 * 3 {
                            far = far.max((cur[((y + oy) * v.w + ox) * 3 + x] - flat[y * 48 * 3 + x]).abs());
                        }
                    }
                    assert!(far < 1e-6, "{side} {d} {k}: {far}");
                    if k > 0 {
                        // 飛行の終わりの図形は、着地した絵の図形と同じ（向きは半回転の違いを許す）
                        let len = sc.flight().0;
                        let mut end = vec![0.0; v.w * v.h * 3];
                        sc.draw(&t, &v, &mut end, |i| sc.shape(i, k - 1, len));
                        let far = end.iter().zip(&cur).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
                        assert!(far < 0.01, "{side} {d} {k}: {far}");
                    }
                }
            }
        }
    }

    #[test]
    fn colors_and_sizes_on_the_way() {
        for side in ["each", "two", "one"] {
            let sc = scene(&format!("--toss-side {side}"), 60, &three());
            let len = sc.flight().0;
            for g in 0..2 {
                for i in 0..60 {
                    let p = &sc.v[i];
                    let two = [p.colors[sc.cfg.side.face(g)], p.colors[sc.cfg.side.face(g + 1)]];
                    for u in 0..=20 {
                        let s = sc.shape(i, g, len * u as f64 / 20.0);
                        assert!(two.contains(&s.color));
                        let Geom::Rect(e) = s.e else { panic!() };
                        // 裏返りで細く見えるのは片方の辺だけ
                        assert!(e.rx <= p.rx && e.ry <= p.ry && (e.rx == p.rx || e.ry == p.ry));
                    }
                    assert_eq!(sc.shape(i, g, 0.0).color, two[0]);
                    assert_eq!(sc.shape(i, g, len).color, two[1]);
                }
            }
        }
    }

    /// 飛ぶ道は跳ばない・着いた後は動かない・全部が同時に真横を向かない
    #[test]
    fn moves_without_jumps() {
        for (d, start) in [("down", "fly"), ("right", "fly"), ("left", "rest")] {
            let sc = scene(&format!("--toss-dir {d} --toss-start {start}"), 120, &three());
            let len = sc.flight().0;
            for g in 0..2 {
                let from = if sc.passing(g) { -len } else { 0.0 };
                let mut thin = vec![0; 401];
                for i in 0..120 {
                    let mut last = sc.place(i, g, from);
                    for (k, th) in thin.iter_mut().enumerate() {
                        let t = from + (len - from) * k as f64 / 400.0;
                        let p = sc.place(i, g, t);
                        assert!((p.0 - last.0).hypot(p.1 - last.1) < 8.0, "{d} {g} {i} {t}");
                        last = p;
                        let Geom::Rect(e) = sc.shape(i, g, t).e else { panic!() };
                        *th += (e.rx * e.ry < 0.3 * sc.v[i].rx * sc.v[i].ry) as usize;
                    }
                    let b = sc.spot(i, g + 1);
                    assert_eq!(sc.place(i, g, sc.window(i, g).1 + 1e-9), (b.0, b.1));
                }
                assert!(*thin.iter().max().unwrap() < 80, "{d} {g}: {:?}", thin.iter().max());
            }
        }
    }

    #[test]
    fn starts_outside() {
        for d in DIRS {
            let sc = scene(&format!("--toss-dir {d}"), 80, &three());
            let v = sc.view(None);
            let (ts, cut) = sc.times(&v);
            assert!(!cut, "{d}");
            let At::Fly(0, t0, dt) = ts[0] else { panic!() };
            let c = share::canvas(v.w, v.h, 0.94);
            let (mut cur, mut sum) = (vec![0.0; v.w * v.h * 3], vec![0.0; v.w * v.h * 3]);
            sc.draw(&c, &v, &mut cur, |i| sc.shape(i, 0, t0));
            assert!(cur.as_chunks::<3>().0.iter().all(|p| *p == sc.cfg.back), "{d}");
            // 1 枚目ちょうどのコマが 1 つあり、そこはぶれない
            let at0: Vec<_> = ts.iter().filter_map(|a| if let At::Fly(0, t, d) = a { (*t == 0.0).then_some(*d) } else { None }).collect();
            assert_eq!(at0.len(), 1);
            sc.flying(&c, &v, &mut cur, &mut sum, (0, 0.0, at0[0]));
            assert_eq!(cur, sc.still(&c, &v, 0));
            // 時刻は切れ目なく進む
            let mut t = t0;
            assert!(dt > 0.0);
            for a in &ts {
                if let At::Fly(0, u, d) = a {
                    assert!((u - t).abs() < 1e-9);
                    t = u + d;
                }
            }
            assert!((t - sc.flight().0).abs() < 1e-9);
            assert_eq!(ts.iter().filter(|a| **a == At::Still(1)).count(), 36);
            assert_eq!(ts.last(), Some(&At::Still(2)));
        }
        // 重力が無いと、画面から出ない破片がある
        let sc = scene("--toss-dir hop --toss-arc 0", 80, &three());
        assert!(sc.times(&sc.view(None)).1);
        // 止まった絵から始める
        let sc = scene("--toss-start rest --toss-hold 0", 10, &three());
        let ts = sc.times(&sc.view(None)).0;
        assert_eq!((ts[0], ts.len()), (At::Still(0), 3 + 35 * 2));
    }

    /// 表示位置: 端を指定しても絵は画面の中に収まり、比を付ければ広がった画面の端に付く
    #[test]
    fn places_by_percent() {
        let pics = three();
        let sizes: Vec<_> = pics.iter().map(|p| (p.w as f64, p.h as f64)).collect();
        let base = scene("--toss-at 0,0/100,100/50,50 --toss-screen 2,1.5", 20, &pics);
        for a in [None, Some((16, 9)), Some((9, 16))] {
            let small: Vec<_> = pics.iter().map(|p| (p.w, p.h)).collect();
            let sc = Scene::new(base.v.clone(), &small, base.c, base.cfg.clone(), a);
            let gap = 0.05 * 60.0;
            assert_eq!(sc.at[0], (gap / 2.0, gap / 2.0));
            assert!((sc.at[1].0 + sizes[1].0 - (sc.w - gap / 2.0)).abs() < 1e-9 && (sc.at[1].1 + sizes[1].1 - (sc.h - gap / 2.0)).abs() < 1e-9);
            assert!((sc.at[2].0 + 25.0 - sc.w / 2.0).abs() < 1e-9 && (sc.at[2].1 + 25.0 - sc.h / 2.0).abs() < 1e-9);
            if let Some((x, y)) = a {
                assert!((sc.w / sc.h - x as f64 / y as f64).abs() < 1e-9);
            }
            assert!(sc.w >= 2.0 * (60.0 + gap) - 1e-9 && sc.h >= 1.5 * (56.0 + gap) - 1e-9);
            let v = sc.view(a);
            assert!(v.ox >= -1.0 && v.ox < 8.0 && v.oy >= -1.0 && v.oy < 8.0, "{v:?}");
        }
    }

    #[test]
    fn screen_fits() {
        let sc = scene("--toss-dir right", 5, &[pic(60, 50, 0), pic(60, 50, 1), pic(60, 50, 2)]);
        let v = sc.view(None);
        assert_eq!((v.k, v.w % 8, v.h % 2), (1.0, 0, 0));
        assert!(v.w as f64 >= sc.w && v.h as f64 >= sc.h);
        let v = sc.view(Some((9, 16)));
        assert!((v.w as f64 / v.h as f64 - 9.0 / 16.0).abs() < 0.05 && v.w as f64 >= sc.w);
        // 大きい場面は縮めて収める
        let big = Scene { w: 9000.0, h: 700.0, ..sc };
        assert_eq!([(16, 9), (9, 16), (1, 1)].map(|a| big.view(Some(a))).map(|v| (v.w, v.h)), [(1920, 1080), (1080, 1920), (1920, 1920)]);
        for a in [None, Some((16, 9)), Some((1, 1)), Some((9, 16))] {
            let v = big.view(a);
            assert!(v.k < 0.25 && v.w <= 1920 && v.h <= 1920 && v.ox >= -1.0 && v.oy >= -1.0, "{v:?}");
        }
    }

    #[test]
    fn writes_the_same_for_any_threads() {
        let pics: Vec<Pic> = (0..12).map(|k| pic(16 + k, 24, k % 3)).collect();
        let get = |threads: usize, n: usize| {
            let sc = scene("--toss-dir right,down,left,up,hop --toss-sec 0.3 --toss-hold 0 --toss-spin 0 --toss-arc 0.3", n, &pics);
            let v = sc.view(None);
            let ts = sc.times(&v).0;
            write(&sc, &v, &ts, &FrameCfg { threads, memory: 1 << 30 }, |w, h, n| movie::MovWriter::new(Vec::new(), w, h, n)).unwrap()
        };
        assert_eq!(get(1, 30), get(5, 30));
        assert!(!get(3, 1).is_empty());
    }
}
