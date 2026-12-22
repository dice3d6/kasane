//! 部品箱の動画（GDR-ANIM-005・006）。描き終えた図形を面積で 5 つの箱に分け、箱から 1 つずつ絵へ運んで完成させ、
//! はじけて元の写真へ。見た目はユーザーと詰めた試作（別のセッションの tmp/parts_proto/parts_proto.rs）の値に合わせる。
//! 図形は画面の座標の凸多角形（楕円は 24 角形）にして、縁をぼかして塗る（着いた図形も飛んでいる図形も同じ描き方）。

use crate::fit::{Geom, Shape};
use crate::hype::{Hype, MeterHide, MeterPos};
use crate::movie::{Open, Sink};
use crate::quiz::{self, Item, Overlay};
use std::f64::consts::PI;

pub mod pattern;
pub mod shot;
pub mod stream;
mod paint;
mod plan;
mod layout;
mod marks;
mod boxui;
pub use paint::*;
pub use plan::*;
pub use layout::*;
pub use marks::*;
pub use boxui::*;

/// 画面（縦長に固定）と 1 秒のコマの数
pub const W: usize = 720;
pub const H: usize = 1280;
const FPS: f64 = 30.0;
/// 図形の面積（絵の面積に対する %）でグループに分ける境目と、グループの数
const TH: [f64; 4] = [3.0, 0.6, 0.1, 0.03];
pub const G: usize = 6;
/// 6 つ目の大きさ「超極小」の境目（%）と、それを使う図形の数（これを超えるとき。GDR-ANIM-012）
const FINE_TH: f64 = 0.01;
const FINE_FROM: usize = 3000;
/// 文言の席の数（箱 1〜5・しめの間・完成形。GDR-ANIM-006）。超極小の箱は極小の席（GDR-ANIM-012）
pub const SEATS: usize = 7;
const SEAT_GAP: usize = 5;
fn seat(g: usize) -> usize {
    g.min(4)
}
/// 図形の数の上限（箱の中が読めない。GDR-ANIM-005・012）
pub const MAX_SHAPES: usize = 6000;
/// 場面ごとに止める長さの既定（秒）
pub const PAUSE: f64 = 0.5;
/// 文言の基本の組（ユーザーの表。完成形は --answer。GDR-ANIM-006）
pub const QUIZ_TEXTS: [&str; 6] = ["ここで分かったら「ガチ恋！」", "最推し級", "やや推しかな？", "ふつう！", "マ？", "正解は・・・"];

/// 箱の色の候補（名前・色）
const BOXES: [(&str, [f64; 3]); 6] = [
    ("チャコール", [40.0, 44.0, 52.0]),
    ("クリーム", [238.0, 230.0, 212.0]),
    ("ネイビー", [26.0, 38.0, 80.0]),
    ("ミント", [190.0, 214.0, 202.0]),
    ("テラコッタ", [150.0, 80.0, 60.0]),
    ("ラベンダー", [204.0, 196.0, 228.0]),
];
/// 画面の地の色
pub(crate) const PAGE: [f64; 3] = [24.0, 26.0, 31.0];
/// 箱ごとの、運ぶ長さ（秒）・飛ぶ時間（秒）
const SPAN: [f64; G] = [7.0, 8.0, 8.0, 8.0, 10.0, 10.0];
const FLY: [f64; G] = [1.6, 1.3, 1.0, 0.8, 0.7, 0.6];
/// 箱が滑る時間・入ってから運び始めるまでの間・最後が着いてから抜けるまで・最後の箱が抜けた後の間・はじける時間・写真で止める時間
const SLIDE: f64 = 1.0;
const WAIT: f64 = 1.2;
const LEAVE: f64 = 0.6;
const GAP: f64 = 1.2;
const SCATTER: f64 = 2.4;
const HOLD: f64 = 4.0;
/// 完成形で写真が画面いっぱいに広がる時間・切り抜いてよい割合（GDR-ANIM-011）
const ZOOM: f64 = 0.8;
/// 逆向きの型（GDR-ANIM-014）: 始めに写真を見せる長さ・終わる所（今の型の時刻。下地が残っている）・終わりに止める長さ
const R_PHOTO: f64 = 1.5;
const R_END: f64 = 1.0;
const R_HOLD: f64 = 1.8;
/// 題（GDR-ANIM-015）: 縦長で絵の上に空ける帯の高さ・文字の大きさの上限・出す余白の高さの下限
const TITLE_BAND: f64 = 72.0;
const TITLE_FS: f64 = 56.0;
const TITLE_MIN: f64 = 40.0;
const CROP_MAX: f64 = 0.25;
/// 雪崩（GDR-ANIM-008）の長さ・位置に比例する部分・揺らし・次の雪崩までの間は `pattern::AvTime`（既定は前の定数。GDR-ANIM-056）
pub use pattern::{AvTime, OrderCfg};
/// ラベルの帯の高さ・大きな文字の帯の高さ
const LH: usize = 56;
const BH: usize = 120;

/// 動画の材料（評価の大きさ w×h の絵と、置いた順の図形）
pub struct Input<'a> {
    pub shapes: &'a [Shape],
    /// 作風の不透明度
    pub alpha: f64,
    /// 下地の色・元の写真（評価の大きさ）・描いてよい画素
    pub base: [f64; 3],
    pub photo: &'a [f64],
    pub mask: &'a [bool],
    pub w: usize,
    pub h: usize,
    /// 文言（7 つの席。空なら出さない）と、場面ごとに止める長さ（秒）
    pub texts: Option<[String; SEATS]>,
    pub pause: f64,
    /// 雪崩の演出（GDR-ANIM-008）と、その時間の値（`--parts-avalanche-*`。GDR-ANIM-056）。None なら雪崩なし
    pub avalanche: Option<AvTime>,
    /// 部品が飛ぶ順（`--parts-order-*`。GDR-ANIM-056）。箱 UI は雪崩の段の順、ストリーム UI は列の順。None なら今の順
    pub order: Option<OrderCfg>,
    /// 横長（1280×720。GDR-ANIM-010）
    pub landscape: bool,
    /// 完成形を答えの文字なしで画面いっぱいの写真にする（クイズの演出。GDR-ANIM-011・016）
    pub full_finale: bool,
    /// 元の解像度の写真（RGB を並べたもの・幅・高さ）。あれば全画面の完成形に使う（GDR-ANIM-013）
    pub hi: Option<(&'a [f64], usize, usize)>,
    /// 逆向きの型（GDR-ANIM-014）
    pub reverse: bool,
    /// 題（上の行と下の行。GDR-ANIM-015）
    pub title: Option<(String, Option<String>)>,
    /// 終わりにはじける（false なら図形はその場で薄れる。時刻は同じ。GDR-ANIM-022）
    pub burst: bool,
    /// 刺激の演出（GDR-ANIM-028）。None なら今の動画のまま
    pub hype: Option<crate::hype::Hype>,
    /// 完成形で止める長さに足す秒（コマの数の倍数。ジングルを鳴り終わるまで見せる。GDR-IO-019）
    pub extra: f64,
    /// 完成形に重ねる文字（GDR-ANIM-030）
    pub finale_text: Option<crate::finale::FinaleText>,
    /// 数字の図形の字形と並び（数字の形で描く。メーターに数字を並べる。GDR-FIT-016）
    pub digit: Option<std::sync::Arc<crate::digit::Digits>>,
    /// 演出の台本の行（`--parts-script`。None は書かなかった = 既定の台本と近道に任せる。GDR-ANIM-040）
    pub script: Option<Vec<crate::scenario::Line>>,
    /// 開始時の下地（画像・動画。GDR-FIT-025）。None は今と同じ地
    pub ground: Option<Ground>,
}

/// 場面の区切り（名前・始まり・終わり。止めた分を含む実際の時刻）
pub struct Scene {
    pub name: String,
    pub start: f64,
    pub end: f64,
}

/// 配置。meter はメーターの場所と帯の高さ（top・bottom は帯を取って箱を縮める。overlay は絵の下の端に重ねる。GDR-ANIM-028）
/// 開始時の下地（GDR-FIT-025）: 画面の大きさの RGB（絵の無い所は、描く場所の中は下地の色・外は今の地の色）と、背景の消え方
#[derive(Clone, Debug)]
pub struct Ground {
    pub px: Vec<f64>,
    /// 下地を残す形（描く場所の中は下地のまま。消えるのは余白だけで、fade は --ground-margin-fade。0 なら余白も残す）
    pub keep: bool,
    /// 背景が消え始める時刻と長さ（秒。動画の時刻）・3 次のなめらかか
    pub start: f64,
    pub fade: f64,
    pub ease: bool,
    /// UI の重ねを現す長さ（秒。ストリーム UI・撃ち込む UI）
    pub ui_in: f64,
}

impl Ground {
    /// 背景が消える長さ（背景を消す形は写真へ移り始める時刻 end までに縮める。残す形は余白の長さのまま）
    pub fn len(&self, end: f64) -> f64 {
        if self.keep { self.fade } else { self.fade_until(end) }
    }

    /// 動画の時刻 v での背景の濃さ（1 = 下地のまま）。残す形で余白の長さが 0 なら、いつも 1
    pub fn k(&self, v: f64, len: f64) -> f64 {
        if self.keep && self.fade <= 0.0 { 1.0 } else { crate::ground::weight(v, self.start, len, self.ease) }
    }

    /// 残す形: 描く場所の中（四角 clip。画素の真ん中で見る）を下地の絵にする
    pub fn paste_inside(&self, buf: &mut [f64], sw: usize, clip: (f64, f64, f64, f64)) {
        for (i, q) in buf.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let (x, y) = ((i % sw) as f64 + 0.5, (i / sw) as f64 + 0.5);
            if x >= clip.0 && x < clip.2 && y >= clip.1 && y < clip.3 {
                q.copy_from_slice(&self.px[i * 3..i * 3 + 3]);
            }
        }
    }

    /// 写真へ移り始める時刻 end までに消えるように縮めた長さ（縮めたら知らせる）
    pub fn fade_until(&self, end: f64) -> f64 {
        let (l, note) = crate::ground::fit_fade(self.start, self.fade, end);
        if let Some(n) = note {
            eprintln!("{n}");
        }
        l
    }

    /// 2 枚の絵 a（下地の上）と b（今の地の上）を、背景の濃さ k で混ぜて out に書く
    pub fn mix(out: &mut [f64], a: &[f64], b: &[f64], k: f64) {
        for ((o, x), y) in out.iter_mut().zip(a).zip(b) {
            *o = x * k + y * (1.0 - k);
        }
    }

    /// UI の重ねの濃さ（始めの ui_in 秒で 0 から 1。3 次のなめらか）
    pub fn ui(&self, v: f64) -> f64 {
        1.0 - crate::ground::weight(v, 0.0, self.ui_in, true)
    }
}

/// 部品箱の動画の UI（GDR-FIT-025 の画面の求め方に使う）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ui {
    Box,
    Stream,
    Shot,
}


#[cfg(test)]
mod tests;
