//! 手書きのオプションの数の範囲と既定（GDR-DEV-018）。数はここ（下の層も使うものは下の層の定数）に 1 度だけ書き、検査・誤りの文・使い方の文（`usage.rs`）・`Opt` の初期値はこれを使う。
//! 表のオプション（`opts::Spec`）の範囲と既定は、それぞれの表にある

/// 数の範囲（両端を含む）。`{}` で「下〜上」と出す
pub(super) struct Range<T> {
    name: &'static str,
    pub lo: T,
    pub hi: T,
    /// 誤りの文の、範囲の後ろ
    tail: &'static str,
}

impl<T: std::fmt::Display> std::fmt::Display for Range<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}〜{}", self.lo, self.hi)
    }
}

impl<T: std::fmt::Display + PartialOrd> Range<T> {
    /// 範囲の中ならその値、外（NaN も）なら誤りの文
    pub fn check(&self, v: T) -> Result<T, String> {
        if self.lo <= v && v <= self.hi { Ok(v) } else { Err(format!("{} は {self}{}", self.name, self.tail)) }
    }
}

const fn range<T: Copy>(name: &'static str, (lo, hi): (T, T), tail: &'static str) -> Range<T> {
    Range { name, lo, hi, tail }
}

// 大きい側は打ち間違い（桁違い）を止める高さ（今の正しい使い方の最大の 10 倍前後。GDR-CLI-009）
/// -n。-q の倍率を掛ける前（層の設定の n も同じ）
pub(super) const SHAPES: Range<usize> = range("--shapes", (1, 1_000_000), " です");
pub(super) const SHAPES_DEFAULT: usize = 45000;
/// -s。作風の値にも掛かる（作風の値はこれより小さい）
pub(super) const SIZE: Range<f64> = range("--size", (1.0, 8192.0), " の数です");
/// -s を書かないときは、入力の長い辺とこれの小さいほう
pub(super) const SIZE_DEFAULT: f64 = 800.0;
pub(super) const SEARCHES: Range<usize> = range("--searches", (1, 1024), " です");
pub(super) const BATCH: Range<usize> = range("--batch", (1, 1024), " です");
pub(super) const THREADS: Range<usize> = range("--threads", (1, 1024), " です");
pub(super) const FRAME_THREADS: Range<usize> = range("--frame-threads", (1, 1024), " です");
/// -e の途中の SVG の枚数の上限
pub(super) const STEPS_MAX: usize = 1000;

/// -a は 0 より大きくこれ以下
pub(super) const ALPHA_MAX: f64 = 1.0;
pub(super) const ALPHA_DEFAULT: f64 = 0.5;
pub(super) const SEED_DEFAULT: u64 = 0;
pub(super) const POW_DEFAULT: f64 = 12.0;
pub(super) const GROW_DEFAULT: f64 = 3.0;
pub(super) const COLORS: Range<usize> = range("--colors", crate::palette::COUNT, " です");

pub(super) const PARTS_PAUSE: Range<f64> = range("--parts-pause", (0.0, 5.0), "（秒）です");
pub(super) const QUIZ_COLOR_LEN: Range<f64> = range("--quiz-color-len", (0.5, 3.0), " です");
pub(super) const QUIZ_COLOR_LEN_DEFAULT: f64 = 1.0;

pub(super) const EFFECT_AMOUNT: Range<f64> = range("--effect-amount", crate::effect::AMOUNT, " です");
pub(super) const EFFECT_LEN: Range<f64> = range("--effect-len", crate::effect::LEN, "（秒）です");
pub(super) const EFFECT_DIM: Range<f64> = range("--effect-dim", crate::effect::DIM, " です");
pub(super) const EFFECT_COUNT: Range<usize> = range("--effect-count", (1, 10000), " の整数（画面の中に同時に出ている枚数の平均）です");
/// 砂で絵が流れる既定の速さ（絵の幅の割合毎秒。GDR-ANIM-023）
pub(super) const SLIDE_SPEED: f64 = 0.09;
