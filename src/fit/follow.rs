//! 動画を追う（コマをまたぐ図形の列・合わせ直し・足りない所を探す。GDR-FIT-017）。`src/fit.rs` から移した（GDR-DEV-013）

use super::*;

/// 動画のコマをまたいで引き継ぐ図形（GDR-FIT-017）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    /// 探索の番号（大きさの上限を決めた番号。1 から）
    pub n: usize,
    /// 図形（色は今のコマに合わせ直したもの）
    pub s: Shape,
    /// 置いたときの、覆う面積あたりの Δ（負）
    pub rate: f64,
}

/// コマをまたぐ図形の列と、探したことのある番号の上の端（GDR-FIT-017）
#[derive(Clone, Debug, Default)]
pub struct Follow {
    /// 重ねた順の図形
    pub list: Vec<Kept>,
    /// ここまでの番号は一度は探した（粒度を下げたら下げる）
    pub(super) frontier: usize,
}

/// 1 コマの数（試作の測る項目。GDR-FIT-017）
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FollowStats {
    /// 粒度で捨てた数
    pub cut: usize,
    /// 合わせ直しで捨てた数（Δ ≥ 0・しきい）
    pub dropped: usize,
    /// 探した番号の数
    pub searched: usize,
    /// 置いた数
    pub placed: usize,
    /// 合わせ直しの秒
    pub t_fit: f64,
    /// 探索の秒
    pub t_search: f64,
}

/// コマ f の種（コマ 0 は `--seed` そのまま。GDR-FIT-017）
pub fn frame_seed(seed: u64, f: usize) -> u64 {
    if f == 0 { seed } else { mix(mix(seed ^ 0x5EED_F00D) ^ f as u64) }
}

impl Target {
    /// 図形が覆う面積（描いてよい画素の、覆う割合の和）
    pub fn area(&self, g: &Geom) -> f64 {
        let mut a = 0.0;
        self.cover(g, |_, w| a += w);
        a
    }

    /// 形はそのまま、今の絵に合う色を書き出す桁に丸めて求め、Δ を数え直す（GDR-FIT-017・GDR-FIT-005 の B-1）
    pub fn recolor(&self, cur: &[f64], e: Geom) -> Shape {
        let free = self.eval(cur, e);
        self.eval_with(cur, e, Some(free.color.map(|c| c.round().clamp(0.0, 255.0))))
    }

    /// 1 コマぶん図形を引き継ぐ（GDR-FIT-017）。cur は地の色で埋めて渡す。
    /// upto = n(g)。帯は番号が band_lo より大きく upto 以下。renew はしきい（置いたときの面積あたりの Δ の何倍より悪くなったら捨てる）
    pub fn follow(&self, fw: &mut Follow, cur: &mut [f64], plan: &Plan, seed: u64, upto: usize, band_lo: usize, renew: f64) -> FollowStats {
        let mut st = FollowStats::default();
        // 1. 粒度に合わせて捨てる
        let before = fw.list.len();
        fw.list.retain(|k| k.n <= upto);
        st.cut = before - fw.list.len();
        fw.frontier = fw.frontier.min(upto);
        // 2・3. 合わせ直す・帯の中でしきいより悪くなったものを捨てる
        let t0 = std::time::Instant::now();
        let mut kept = Vec::with_capacity(fw.list.len());
        for k in &fw.list {
            let c = self.recolor(cur, k.s.e);
            if !(c.delta < 0.0) {
                st.dropped += 1;
                continue;
            }
            if k.n > band_lo {
                let a = self.area(&c.e);
                if a > 0.0 && c.delta / a > renew * k.rate {
                    st.dropped += 1;
                    continue;
                }
            }
            self.apply(cur, &c);
            kept.push(Kept { s: c, ..*k });
        }
        fw.list = kept;
        st.t_fit = t0.elapsed().as_secs_f64();
        // 4. 足す: 帯の中の空いた番号と、まだ探していない番号を若い順に
        let t1 = std::time::Instant::now();
        let mut used = vec![false; upto + 1];
        for k in &fw.list {
            used[k.n] = true;
        }
        let todo: Vec<usize> = (1..=upto).filter(|&n| !used[n] && (n > band_lo || n > fw.frontier)).collect();
        st.searched = todo.len();
        let mut em = ErrMap::new(self, cur);
        for ns in todo.chunks(plan.batch.max(1)) {
            let cands = self.search_round(cur, &em, plan, seed, ns, Fixed::Free);
            let mut order: Vec<usize> = (0..ns.len()).filter(|&i| cands[i].is_some_and(|c| c.delta < 0.0)).collect();
            order.sort_by(|&a, &b| cands[a].unwrap().delta.total_cmp(&cands[b].unwrap().delta).then(a.cmp(&b)));
            let mut boxes: Vec<[f64; 4]> = Vec::new();
            let mut rows: Vec<bool> = vec![false; self.h];
            let mut placed: Vec<Option<Shape>> = vec![None; ns.len()];
            for i in order {
                let c = self.rounded(cur, &cands[i].unwrap());
                if !(c.delta < 0.0) {
                    continue;
                }
                let bx = bbox(&c.e);
                if boxes.iter().any(|o| overlap(o, &bx)) {
                    continue;
                }
                boxes.push(bx);
                self.apply(cur, &c);
                mark_rows(&c.e, &mut rows);
                placed[i] = Some(c);
            }
            em.update(self, cur, &rows);
            // 列には番号の順に足す（同じラウンドの図形は重ならないので、重ねる順は絵に効かない）
            for (i, p) in placed.into_iter().enumerate() {
                if let Some(c) = p {
                    let a = self.area(&c.e);
                    fw.list.push(Kept { n: ns[i], s: c, rate: if a > 0.0 { c.delta / a } else { 0.0 } });
                    st.placed += 1;
                }
            }
        }
        fw.frontier = fw.frontier.max(upto);
        st.t_search = t1.elapsed().as_secs_f64();
        st
    }
}
