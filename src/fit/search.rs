//! 探すと形の縛り（乱択・山登り・大きさと細長さと升目の縛り・字の形・束ねて探す・描き切るまでの流れ）。`src/fit.rs` から移した（GDR-DEV-013）

use super::*;

impl Target {
    /// 数字の形: 大きさを下限と上限の間にし、字の箱の幅を表から引く（GDR-FIT-016）
    /// 文の字（text）は文の字だけの下限・上限で（GDR-FIT-026）
    pub(super) fn digit_geom(&self, x: f64, y: f64, s: f64, a: f64, d: u8, text: bool) -> Geom {
        let dg = self.digit.as_ref().expect("数字の字形の表がありません");
        let s = if text { s.min(self.params.cap).min(self.params.text_max).max(self.params.text_min) } else { s.min(self.params.cap).max(self.params.digit_min) };
        Geom::Glyph { e: Ellipse { x, y, rx: s * dg.glyphs.g[d as usize].hw, ry: s, a }, d }
    }

    /// 数字の向きの乱択（傾けてよい幅の中。GDR-FIT-016）
    pub(super) fn digit_angle(&self, r: &mut Rng, text: bool) -> f64 {
        let tilt = self.tilt(text);
        if tilt >= PI { r.f() * 2.0 * PI } else { (2.0 * r.f() - 1.0) * tilt }
    }

    /// 字を傾けてよい幅（文の字は文の字だけの幅。GDR-FIT-026）
    fn tilt(&self, text: bool) -> f64 {
        if text { self.params.text_tilt } else { self.params.tilt }
    }

    /// 乱択の候補。中心は差の分布から選ぶ（差の合計が 0 なら一様）（GDR-FIT-003）
    /// 種類は、1 つだけなら乱数を引かずに決める（GDR-FIT-006）
    pub(super) fn random(&self, r: &mut Rng, max_r: f64, em: &ErrMap, fixed: Fixed) -> Geom {
        // 図形で補う間は、補う種類から（GDR-FIT-021）
        let kinds = match fixed {
            Fixed::Fill(k) => k,
            _ => self.params.kinds,
        };
        let kind = match kinds.only() {
            Some(k) => k,
            None => {
                let ks = kinds.as_slice();
                ks[r.n(ks.len() as u64) as usize]
            }
        };
        let (x, y) = match em.sample(r) {
            Some((px, py)) => (px as f64 + r.f(), py as f64 + r.f()),
            None => (r.f() * self.w as f64, r.f() * self.h as f64),
        };
        // 半径の上限があれば、乱択の大きさもその内に（GDR-FIT-013。上限がなければ変わらない）
        let max_r = if self.params.cap.is_finite() { max_r.min((self.params.cap - 1.0).max(0.0)) } else { max_r };
        match kind {
            Kind::Ellipse => Geom::Ellipse(self.elongate(Ellipse { x, y, rx: (1.0 + r.f() * max_r).max(self.params.min_r), ry: (1.0 + r.f() * max_r).max(self.params.min_r), a: r.f() * PI })),
            Kind::Rect => {
                let e = self.elongate(Ellipse { x, y, rx: (1.0 + r.f() * max_r).max(self.params.min_r), ry: (1.0 + r.f() * max_r).max(self.params.min_r), a: r.f() * PI });
                Geom::Rect(if self.params.grid > 0.0 { self.snap(e) } else { e })
            }
            Kind::Triangle => Geom::Tri(random_tri(r, x, y, max_r, self.params.min_h)),
            // 数字: 大きさは下限から（下限で切り上げて後半が全部下限ちょうどにならないように。GDR-FIT-016）
            Kind::Glyph => {
                let u = r.f();
                let text = matches!(fixed, Fixed::Text(_));
                let a = self.digit_angle(r, text);
                let dg = self.digit.as_ref().expect("数字の字形の表がありません");
                let d = match fixed.glyph() {
                    Some(d) => d,
                    None => dg.pick(r.n(dg.set.len() as u64) as usize),
                };
                // 丸ごとの顔文字（横長の字形。GDR-FIT-022）は、大きさの幅を横の比で割る（横幅が 1 字の大きさの幅に入る）
                let div = if crate::glyph::is_whole(dg.glyphs.chars[d as usize]) { dg.glyphs.g[d as usize].hw.max(1.0) } else { 1.0 };
                let s = if text { self.params.text_min } else { self.params.digit_min } + u * max_r / div;
                self.digit_geom(x, y, s, a, d, text)
            }
        }
    }

    /// 細長さの下限を守る: rx を長い軸にそろえ（向きを 90 度回す）、短いほうの elong 倍まで伸ばす（GDR-FIT-008）。
    /// あわせて半径の上限と円の縛りを守る（GDR-FIT-013。上限が勝つ）
    pub(super) fn elongate(&self, e: Ellipse) -> Ellipse {
        let mut e = self.elongate0(e);
        if self.params.circle {
            e.ry = e.rx;
        }
        // 上限で長い半径を切るときは、細長さを保つ（短い半径も同じ割合で縮める。丸くしない）
        if e.rx > self.params.cap && self.params.elong > 1.0 {
            e.ry = (e.ry * self.params.cap / e.rx).max(self.params.min_r);
        }
        e.rx = e.rx.min(self.params.cap);
        e.ry = e.ry.min(self.params.cap);
        e
    }

    pub(super) fn elongate0(&self, mut e: Ellipse) -> Ellipse {
        if self.params.elong <= 1.0 {
            return e;
        }
        if e.rx < e.ry {
            (e.rx, e.ry) = (e.ry, e.rx);
            e.a += PI / 2.0;
        }
        e.rx = e.rx.max(e.ry * self.params.elong);
        e
    }

    /// 長方形を升目にそろえる（向き 0・左上と大きさを升目の倍数に・最小は 1 升。GDR-FIT-015）
    pub(super) fn snap(&self, mut e: Ellipse) -> Ellipse {
        let g = self.params.grid;
        e.a = 0.0;
        e.rx = (2.0 * e.rx / g).round().max(1.0) * g / 2.0;
        e.ry = (2.0 * e.ry / g).round().max(1.0) * g / 2.0;
        e.x = ((e.x - e.rx) / g).round() * g + e.rx;
        e.y = ((e.y - e.ry) / g).round() * g + e.ry;
        e
    }

    /// 山登りの 1 手。下限を満たさない手は None（GDR-FIT-003・GDR-FIT-006）
    pub(super) fn mutate(&self, g: Geom, r: &mut Rng, text: bool) -> Option<Geom> {
        let step = |mut e: Ellipse, r: &mut Rng| {
            // 歩幅は図形の大きさに合わせる（GDR-FIT-003）
            match r.n(3) {
                0 => {
                    let st = 0.5 + 0.25 * e.rx.max(e.ry);
                    e.x += r.norm() * st;
                    e.y += r.norm() * st;
                }
                1 => {
                    e.rx = (e.rx * (1.0 + 0.2 * r.norm()) + 0.3 * r.norm()).max(self.params.min_r);
                    e.ry = (e.ry * (1.0 + 0.2 * r.norm()) + 0.3 * r.norm()).max(self.params.min_r);
                }
                _ => e.a += r.norm() * 0.3,
            }
            self.elongate(e)
        };
        match g {
            Geom::Ellipse(e) => Some(Geom::Ellipse(step(e, r))),
            Geom::Rect(e) if self.params.grid > 0.0 => {
                // 格子: 升目の単位の手（位置 ±1〜2 升・大きさ ±1〜2 升。向きの手は引かない。GDR-FIT-015）
                let (g, k) = (self.params.grid, 1.0 + r.n(2) as f64);
                let sg = if r.n(2) == 0 { -1.0 } else { 1.0 };
                let mut e = e;
                match r.n(4) {
                    0 => e.x += sg * k * g,
                    1 => e.y += sg * k * g,
                    2 => {
                        e.rx += sg * k * g / 2.0;
                        e.x += sg * k * g / 2.0 * if r.n(2) == 0 { -1.0 } else { 1.0 };
                    }
                    _ => {
                        e.ry += sg * k * g / 2.0;
                        e.y += sg * k * g / 2.0 * if r.n(2) == 0 { -1.0 } else { 1.0 };
                    }
                }
                (e.rx >= g / 2.0 && e.ry >= g / 2.0).then(|| Geom::Rect(self.snap(e)))
            }
            Geom::Rect(e) => Some(Geom::Rect(step(e, r))),
            Geom::Glyph { e, d } => {
                // 位置・大きさ・向き（楕円と同じ）と、並びの縛りがないときだけ数字を替える（GDR-FIT-016）
                let free = self.digit.as_ref().is_some_and(|g| g.order.is_free());
                let (mut x, mut y, mut s, mut a, mut d) = (e.x, e.y, e.ry, e.a, d);
                match r.n(if free { 4 } else { 3 }) {
                    0 => {
                        let st = 0.5 + 0.25 * s;
                        x += r.norm() * st;
                        y += r.norm() * st;
                    }
                    1 => s = s * (1.0 + 0.2 * r.norm()) + 0.3 * r.norm(),
                    2 => {
                        a += r.norm() * 0.3;
                        let tilt = self.tilt(text);
                        if tilt < PI {
                            a = a.clamp(-tilt, tilt);
                        }
                    }
                    _ => {
                        let dg = self.digit.as_ref().expect("数字の字形の表がありません");
                        d = dg.pick(r.n(dg.set.len() as u64) as usize);
                    }
                }
                Some(self.digit_geom(x, y, s, a, d, text))
            }
            Geom::Tri(mut p) => {
                let c = centroid(&p);
                let size = p.iter().map(|q| ((q.0 - c.0).powi(2) + (q.1 - c.1).powi(2)).sqrt()).fold(0.0, f64::max);
                let st = 0.5 + 0.25 * size;
                if r.n(4) == 0 {
                    let (dx, dy) = (r.norm() * st, r.norm() * st);
                    for q in &mut p {
                        q.0 += dx;
                        q.1 += dy;
                    }
                } else {
                    let i = r.n(3) as usize;
                    p[i].0 += r.norm() * st;
                    p[i].1 += r.norm() * st;
                }
                (min_height(&p) >= self.params.min_h).then_some(Geom::Tri(p))
            }
        }
    }

    /// 1 回の探索（乱択から山登り）。state は乱数の状態
    pub fn search(&self, cur: &[f64], em: &ErrMap, state: u64, max_r: f64, tries: usize, fixed: Fixed) -> Shape {
        let mut r = Rng::new(state);
        let mut best = Shape { e: Geom::Ellipse(Ellipse { x: 0., y: 0., rx: 1., ry: 1., a: 0. }), color: [0.; 3], delta: f64::INFINITY };
        // 文の字は、描いてよい画素を 1 つも覆わない候補を候補にしない（差が増えても置くとき、絵の外が最良にならないように。GDR-FIT-026 のレビュー A-1）
        let text = matches!(fixed, Fixed::Text(_));
        let ev = |e: Geom| {
            if text {
                let (t, sw2) = self.eval_cov(cur, e, None);
                if sw2 == 0.0 { Shape { delta: f64::INFINITY, ..t } } else { t }
            } else {
                self.eval(cur, e)
            }
        };
        for _ in 0..tries {
            let t = ev(self.random(&mut r, max_r, em, fixed));
            if t.delta < best.delta {
                best = t;
            }
        }
        // 候補が 1 つも無い（文の字がどこにも掛からない）なら山登りしない（初めの楕円から歩かない）
        if !best.delta.is_finite() {
            return best;
        }
        let mut miss = 0;
        while miss < self.params.patience {
            let Some(e) = self.mutate(best.e, &mut r, text) else {
                miss += 1;
                continue;
            };
            let t = ev(e);
            if t.delta < best.delta {
                best = t;
                miss = 0;
            } else {
                miss += 1;
            }
        }
        best
    }

    /// 探索の番号の列 ns の候補を、それぞれ K 回の探索から (Δ, s) で選ぶ（GDR-PERF-002）。
    /// M×K 個の探索をスレッドに分ける。結果はスレッドの数によらない
    pub(super) fn search_round(&self, cur: &[f64], em: &ErrMap, plan: &Plan, seed: u64, ns: &[usize], fixed: Fixed) -> Vec<Option<Shape>> {
        let m = ns.len();
        // 三角形を含むときは後半も今のまま（GDR-FIT-012 の追記: 画質が上がらず、時間が延びる）
        let late_ok = !self.params.kinds.as_slice().contains(&Kind::Triangle) && !matches!(fixed, Fixed::Fill(k) if k.as_slice().contains(&Kind::Triangle));
        let k = plan.searches.max(1);
        let jobs = m * k;
        let next = AtomicUsize::new(0);
        let work = || {
            let mut out: Vec<(usize, usize, Shape)> = Vec::new();
            loop {
                let j = next.fetch_add(1, Ordering::Relaxed);
                if j >= jobs {
                    break;
                }
                let (i, s) = (j / k, j % k);
                let n = ns[i];
                out.push((i, s, self.search(cur, em, seed_for(seed, n as u64, s as u64), plan.max_r(n), if late_ok { plan.tries(n, s, self.params.tries) } else { self.params.tries }, fixed)));
            }
            out
        };
        let threads = plan.threads.clamp(1, jobs);
        let results: Vec<(usize, usize, Shape)> = if threads == 1 {
            work()
        } else {
            std::thread::scope(|sc| {
                let hs: Vec<_> = (0..threads).map(|_| sc.spawn(work)).collect();
                hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
            })
        };
        let mut best: Vec<Option<(Shape, usize)>> = vec![None; m];
        for (i, s, t) in results {
            if better(&t, s, &best[i]) {
                best[i] = Some((t, s));
            }
        }
        best.into_iter().map(|b| b.map(|(t, _)| t)).collect()
    }

    /// 図形 n の探索を K 回行い、(Δ, s) でいちばん良いものを返す（今の絵の差の分布を使う）
    #[cfg(test)]
    pub fn search_best(&self, cur: &[f64], plan: &Plan, n: usize) -> Option<Shape> {
        let em = ErrMap::new(self, cur);
        self.search_round(cur, &em, plan, plan.seed, &[n], Fixed::Free).pop().flatten()
    }

    /// 図形を計画どおり置いていく。M 個ずつのラウンドで同時に探し、外接の箱が重ならないものを置く（GDR-PERF-002）。
    /// step(n, 置いた図形, 今の絵) を探索の番号ごとに（ラウンドの終わりに、番号の順に）呼ぶ
    pub fn run<F>(&self, cur: &mut [f64], plan: &Plan, mut step: F) -> Result<Stats, String>
    where
        F: FnMut(usize, Option<&Shape>, &[f64]) -> Result<(), String>,
    {
        let mut em = ErrMap::new(self, cur);
        let mut st = Stats::default();
        let npx = self.mask.iter().filter(|m| **m).count() as f64;
        let dg = self.digit.as_deref();
        // 文の字をラウンドの番号で割り当てる（置く時が tail・spread・block。GDR-FIT-026）: 次に置く文の字の番号 k と、文の字の数
        let sched = dg.filter(|g| g.order.scheduled());
        let tlen = sched.map_or(0, |g| g.order.seq.len());
        let force = dg.is_some_and(|g| g.force || g.block.is_some());
        let mut k = 0usize;
        // 止めどころの後、残りの文の字だけを置いている（GDR-FIT-026 のレビュー A-2）
        let mut finishing = false;
        // 並びの縛り（GDR-FIT-016）: 1 ラウンドに 1 枚だけ探し、置いた数で次の数字を決める。
        // 文の順を置き終えたら、埋める種類で今までどおりの数を探す（GDR-FIT-021）
        let mut n0 = 1;
        while n0 <= plan.shapes {
            let (fixed, m) = match sched {
                Some(g) => {
                    if finishing {
                        n0 = n0.max(g.order.due(k, plan.shapes));
                    }
                    if k < tlen && n0 >= g.order.due(k, plan.shapes) {
                        (Fixed::Text(g.order.seq[k]), 1)
                    } else {
                        // 補う図形のラウンドは、次の文の字の番を越えない（GDR-FIT-026）
                        let lim = if k < tlen { g.order.due(k, plan.shapes) - n0 } else { usize::MAX };
                        (Fixed::Fill(g.order.fill().expect("割り当てる並びは補う図形がある")), plan.batch.max(1).min(lim))
                    }
                }
                None => {
                    let f = dg.map_or(Fixed::Free, |g| g.order.fixed(st.placed));
                    (f, if f.glyph().is_some() { 1 } else { plan.batch.max(1) })
                }
            };
            let text = matches!(fixed, Fixed::Text(_));
            let len = m.min(plan.shapes - n0 + 1);
            let ns: Vec<usize> = (n0..n0 + len).collect();
            // 文のブロックの字は探さずに決めた位置へ（GDR-FIT-027）
            let block = if text { dg.and_then(|g| g.block.as_ref()) } else { None };
            let cands: Vec<Option<Shape>> = match (block, fixed) {
                (Some(b), Fixed::Text(d)) => {
                    let (x, y, s) = b.place[k];
                    vec![self.block_glyph(cur, x, y, s, d, b.color)]
                }
                _ => self.search_round(cur, &em, plan, plan.seed_at(n0), &ns, fixed),
            };
            let take = |c: &Shape| c.delta.is_finite() && (text && force || c.delta < 0.0);
            let mut order: Vec<usize> = (0..len).filter(|&i| cands[i].as_ref().is_some_and(take)).collect();
            order.sort_by(|&a, &b| cands[a].unwrap().delta.total_cmp(&cands[b].unwrap().delta).then(a.cmp(&b)));
            let mut placed: Vec<Option<Shape>> = vec![None; len];
            let mut boxes: Vec<[f64; 4]> = Vec::new();
            let mut rows: Vec<bool> = vec![false; self.h];
            for i in order {
                // 書き出す桁に丸めた形と色で数え直す（SVG と評価を一致させる）。ブロックの字はもう丸めてある
                let c = if block.is_some() { cands[i].unwrap() } else { self.rounded_as(cur, &cands[i].unwrap(), text) };
                if !take(&c) {
                    continue;
                }
                let bx = bbox(&c.e);
                if boxes.iter().any(|o| overlap(o, &bx)) {
                    st.discarded += 1;
                    continue;
                }
                boxes.push(bx);
                self.apply(cur, &c);
                mark_rows(&c.e, &mut rows);
                placed[i] = Some(c);
                st.placed += 1;
            }
            em.update(self, cur, &rows);
            for (i, p) in placed.iter().enumerate() {
                step(n0 + i, p.as_ref(), cur)?;
            }
            st.rounds.push(n0 + len - 1);
            n0 += len;
            if sched.is_some() && text {
                // 文の字のラウンドは、置いても置けなくても次の字へ（置けなかった字は落とす。レビュー A-3）
                if placed[0].is_none() {
                    st.text_lost += 1;
                }
                if finishing && placed[0].is_some() {
                    st.text_after_stop += 1;
                }
                k += 1;
                if finishing && k >= tlen {
                    break;
                }
                // 文の字のラウンドの後には止めどころを見ない
                continue;
            }
            // 止めどころ: 評価の RMSE（二乗誤差の合計）で先にふるい、どこでも差が STOP_DIFF 以下なら残りを探さない。
            // 文の字が残っていれば、補う図形を止めて残りの文の字だけを置いてから止める（レビュー A-2）
            if !finishing && n0 <= plan.shapes && em.rows.last().is_some_and(|&e| e <= STOP_RMSE * STOP_RMSE * npx * 3.0) && self.max_diff(cur) <= STOP_DIFF {
                st.stopped = Some(n0 - 1);
                if k < tlen {
                    finishing = true;
                    continue;
                }
                break;
            }
        }
        Ok(st)
    }

    /// 図形を SVG に書き出す桁（座標・半径は小数 1 桁、向きは 0.1 度、色は整数）に丸め、Δ を数え直す
    pub fn rounded(&self, cur: &[f64], s: &Shape) -> Shape {
        self.rounded_as(cur, s, false)
    }

    /// 文の字（text）は文の字だけの下限・上限で丸める（GDR-FIT-026）
    pub fn rounded_as(&self, cur: &[f64], s: &Shape, text: bool) -> Shape {
        let r1 = |v: f64| (v * 10.0).round() / 10.0;
        let e = match s.e {
            Geom::Ellipse(e) | Geom::Rect(e) => {
                let mut q = Ellipse { x: r1(e.x), y: r1(e.y), rx: r1(e.rx).max(self.params.min_r), ry: r1(e.ry).max(self.params.min_r), a: r1(e.a.to_degrees()).to_radians() };
                if self.params.elong > 1.0 && q.rx < q.ry * self.params.elong {
                    // 丸めで細長さが割れたら、長いほうを 0.1 単位で切り上げる（向きはそろえてある）
                    q.rx = (q.ry * self.params.elong * 10.0).ceil() / 10.0;
                }
                if self.params.circle {
                    q.ry = q.rx;
                }
                // 上限は 0.1 単位で切り下げる（GDR-FIT-013）
                let cap = (self.params.cap * 10.0).floor() / 10.0;
                q.rx = q.rx.min(cap);
                q.ry = q.ry.min(cap);
                if matches!(s.e, Geom::Ellipse(_)) {
                    Geom::Ellipse(q)
                } else if self.params.grid > 0.0 {
                    // 格子: 最後に升目にそろえる（丸めや太さの下限で崩さない）
                    let Geom::Rect(e0) = s.e else { unreachable!() };
                    Geom::Rect(self.snap(e0))
                } else {
                    Geom::Rect(q)
                }
            }
            Geom::Tri(p) => Geom::Tri(p.map(|(x, y)| (r1(x), r1(y)))),
            // 数字: 中心・大きさは 0.1、向きは 0〜360 度の 0.1 度（GDR-FIT-016）
            Geom::Glyph { e, d } => {
                let cap = (self.params.cap * 10.0).floor() / 10.0;
                let deg = r1(e.a.to_degrees().rem_euclid(360.0)) % 360.0;
                let cap = if text { cap.min((self.params.text_max * 10.0).floor() / 10.0) } else { cap };
                self.digit_geom(r1(e.x), r1(e.y), r1(e.ry).min(cap), deg.to_radians(), d, text)
            }
        };
        let free = self.eval(cur, e);
        self.eval_with(cur, e, Some(free.color.map(|c| c.round().clamp(0.0, 255.0))))
    }
}
