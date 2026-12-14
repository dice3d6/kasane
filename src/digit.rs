//! 数字の図形の束ね（GDR-DEV-006）: 字形の表（`src/glyph.rs`）と並びと置いてよい数字を 1 つに束ね、
//! 数字の図形のオプションの表（`--digit-*`。GDR-FIT-016）を持つ。引数 `Opt` と知らせの文は知らない（組み立ては `src/cli/digits.rs`）。

use crate::glyph::Glyphs;
use crate::order::Order;
use crate::opts::{Set, Spec, Ty};

/// 数字の図形のオプション（表から読む。GDR-FIT-016）
pub const PREFIX: &str = "--digit-";
pub const SPECS: &[Spec] = &[
    Spec { name: "order", ty: Ty::Text("free"), help: "置く順の字の縛り（free 字も探す・random 字の組から乱数で（--seed で決まる）・pi 円周率 3,1,4,1,5,… の順・0〜9 の列ならそれを繰り返す。free 以外は 1 ラウンドに 1 枚だけ探す。--digit-chars では free・random。GDR-FIT-020）" },
    Spec { name: "font", ty: Ty::Text("HiraginoSans-W8"), help: "字形を取るフォント（PostScript 名）" },
    Spec { name: "min", ty: Ty::Num(0.5, 100.0, 4.0), help: "字の高さの半分の下限（評価の画素。0.1 単位に切り上げる）" },
    Spec { name: "curve", ty: Ty::Num(1.0, 32.0, 6.0), help: "字の曲線を折れ線に分ける数（整数に丸める）" },
    Spec { name: "tilt", ty: Ty::Num(0.0, 180.0, 180.0), help: "字を傾けてよい幅（±度。180 で自由・0 でまっすぐ）" },
    Spec { name: "set", ty: Ty::Text("0123456789"), help: "置いてよい数字（0〜9 を 1 字以上。GDR-FIT-018）" },
    Spec { name: "grid", ty: Ty::Num(0.0, 512.0, 0.0), help: "数字の格子の列の数（0 = 使わない・2〜512。探さずに 1 マスに 1 字を置く。GDR-FIT-018）" },
    Spec { name: "grid-gap", ty: Ty::Num(0.0, 2.0, 0.15), help: "数字の格子の字の間（字の箱に対する割合）" },
    Spec { name: "grid-pick", ty: Ty::Choice(&["auto", "diffuse", "ordered", "ink", "delta"], "auto"), help: "数字の格子の字の選び方（auto 1 枚の絵は diffuse・動画は ordered・diffuse 誤差拡散のディザ・ordered 表のディザ・ink 等分の段・delta 合う字）" },
    Spec { name: "grid-norm", ty: Ty::Choice(&["rank", "abs"], "rank"), help: "選び方に渡す値（地との差）の揃え方（rank そのコマの順位・abs 差そのまま）" },
    Spec { name: "grid-min", ty: Ty::Num(1.0, 512.0, 8.0), help: "--video で粗い段の数字の格子の列の下限" },
    Spec { name: "grid-hold", ty: Ty::Num(0.0, 1.0, 0.1), help: "--video で前のコマの字を保つ度合い（0 = コマごとに選び直す・1 = 最初の字のまま）" },
    Spec { name: "message", ty: Ty::Text(""), help: "0/1 の並びに埋める文（UTF-8 のビット。GDR-IO-025）" },
    Spec { name: "message-file", ty: Ty::Text(""), help: "埋める文のファイル（UTF-8。時刻付きの歌詞 LRC なら動画のその時刻の行）" },
    Spec { name: "chars", ty: Ty::Text(""), help: "数字の代わりに置く字（1〜64 字。--digit-grid と一緒なら文字の格子で、半角・全角の空白は何も置かない候補。格子でなければ字を探して置く文字の図形で、空白は置かない。GDR-FIT-019・GDR-FIT-020）" },
    Spec { name: "order-text", ty: Ty::Text(""), help: "この文の字の順に置く（文の順。字の組は文から取る。空白・改行と置けない字は飛ばす。256 種目の字の手前で切る。足りなければ --digit-order-fill。GDR-FIT-020・GDR-FIT-021）" },
    Spec { name: "order-file", ty: Ty::Text(""), help: "文の順の文のファイル（どの形式でも。読み方は --digit-order-file-as。要る字の数まで読んで切る）" },
    Spec { name: "order-file-as", ty: Ty::Choice(&["text", "lossy", "bytes", "hex", "digits"], "text"), help: "--digit-order-file の読み方（digits 0〜9 と空白だけのファイルを数字の列（--digit-order と同じ。メーターも使える）として・text UTF-8 の文として丸ごと（時刻付きの歌詞 LRC なら時刻の印を外して時刻の順に）・lossy UTF-8 で読めないバイトは飛ばす・bytes 1 バイトを 1 字（Windows-1252）・hex 1 バイトを 16 進の 2 字。lossy・bytes・hex は置ける字が図形の数に届くまで読む。GDR-FIT-021）" },
    Spec { name: "order-unit", ty: Ty::Choice(&["char", "line", "word", "image", "mixed"], "char"), help: "文の順の src を何で区切って 1 つの部品にするか（char 1 字ずつ・line 1 行を丸ごと 1 つの字形に・word 空白で区切った塊を丸ごと・image 1 行が 1 つの画像のパス・mixed 行の頭の記号で行ごとに選ぶ（記号なし 1 字ずつ・= 丸ごと・@ 画像・\\ 次の字を記号として読まない）。GDR-FIT-023・GDR-FIT-024）" },
    Spec { name: "order-unit-max", ty: Ty::Num(1.0, 64.0, 16.0), help: "1 つの塊の置く字の数の上限（空白は数えない。超える塊は頭から切る。line・word・mixed のとき。整数に丸める）" },
    Spec { name: "order-prefix-whole", ty: Ty::Text("="), help: "--digit-order-unit mixed で、行を丸ごと 1 つの字形にする行の頭の記号（1 字）" },
    Spec { name: "order-prefix-image", ty: Ty::Text("@"), help: "--digit-order-unit mixed で、行を画像のパスにする行の頭の記号（1 字）" },
    Spec { name: "order-prefix-escape", ty: Ty::Text("\\"), help: "--digit-order-unit mixed で、次の字を記号として読まない行の頭の記号（1 字）" },
    Spec { name: "image-threshold", ty: Ty::Num(0.0, 1.0, 0.5), help: "画像の部品の形の閾値（透明のある画像は不透明度がこれ以上の所・ない画像は明るさがこれより暗い所が形。GDR-FIT-024）" },
    Spec { name: "image-invert", ty: Ty::Choice(&["off", "on"], "off"), help: "画像の部品の形を閾値の反対側にする（on。透明のある画像にも効く）" },
    Spec { name: "image-size", ty: Ty::Num(16.0, 1024.0, 128.0), help: "画像の部品の形を作る大きさ（長い辺の画素。もとが小さい画像は広げない。整数に丸める）" },
    Spec { name: "image-simplify", ty: Ty::Num(0.0, 8.0, 1.0), help: "画像の部品の輪郭の間引き（画素。0 は一直線の点だけ除く）" },
    Spec { name: "order-file-max", ty: Ty::Num(1.0, 4096.0, 16.0), help: "--digit-order-file を読む上限（MiB。lossy・bytes・hex はここで止め、text は超えたら誤り）" },
    Spec { name: "order-fill", ty: Ty::Text("ellipse"), help: "文の順の文が図形の数より短いとき、残りを補う図形（--shape と同じ書き方: ellipse・triangle・rect・mix。カンマで並べると図形ごとに乱数で選ぶ。repeat なら文を頭から繰り返す。kaomoji なら顔文字で補う。GDR-FIT-021・GDR-FIT-022）" },
    Spec { name: "order-fill-kaomoji", ty: Ty::Text(""), help: "顔文字で補うときの顔文字の一覧（空白で区切る。空なら組み込みの一覧）" },
    Spec { name: "order-fill-kaomoji-whole", ty: Ty::Num(0.0, 100000.0, 40.0), help: "顔文字で補う頭の何枚を、顔文字を丸ごと 1 枚の図形にするか（その後は 1 字ずつ。整数に丸める）" },
    Spec { name: "order-text-at", ty: Ty::Choice(&["head", "tail", "spread", "block"], "head"), help: "文の順の文の字を置く時（head 頭から・tail 補う図形の後の最後のラウンドで・spread 補う図形の間に等しく散らす・block 補う図形の後に枠の中へ読む順に並べる（文のブロック）。tail・spread・block は --digit-order-fill が図形のとき。GDR-FIT-026・GDR-FIT-027）" },
    Spec { name: "order-text-force", ty: Ty::Choice(&["auto", "on", "off"], "auto"), help: "文の字を、差が増えても置くか（auto は tail・spread で on・head で off。off の tail・spread は置けない字を落とす。block は必ず置く）" },
    Spec { name: "order-text-min", ty: Ty::NumOr(0.5, 100.0, "--digit-min と同じ"), help: "文の字の高さの半分の下限（評価の画素。0.1 単位に切り上げる。tail・spread の字の大きさはほぼこれで決まる。block は大きさを決める範囲の下限）" },
    Spec { name: "order-text-max", ty: Ty::NumOr(0.5, 1000.0, "上限なし"), help: "文の字の高さの半分の上限（評価の画素。0.1 単位に切り下げる。block は大きさを決める範囲の上限）" },
    Spec { name: "order-text-tilt", ty: Ty::NumOr(0.0, 180.0, "--digit-tilt と同じ"), help: "文の字を傾けてよい幅（±度。head・tail・spread）" },
    Spec { name: "order-text-box", ty: Ty::Nums(0.0, 1.0, "0.05,0.7,0.95,0.95"), help: "文のブロックの枠（絵の幅・高さに対する割合で 左,上,右,下。block）" },
    Spec { name: "order-text-size", ty: Ty::NumOr(0.5, 1000.0, "枠に入るいちばん大きい"), help: "文のブロックの字の高さの半分（評価の画素。block。-min・-max とは一緒に使えない）" },
    Spec { name: "order-text-align", ty: Ty::Choice(&["left", "center", "right"], "center"), help: "文のブロックの行の中の揃え（block）" },
    Spec { name: "order-text-valign", ty: Ty::Choice(&["top", "middle", "bottom"], "middle"), help: "文のブロックの行のかたまりの縦の揃え（block）" },
    Spec { name: "order-text-gap", ty: Ty::Num(0.0, 2.0, 0.05), help: "文のブロックの字の間（字の高さに対する割合。block）" },
    Spec { name: "order-text-leading", ty: Ty::Num(0.0, 3.0, 0.25), help: "文のブロックの行の間（字の高さに対する割合。block）" },
    Spec { name: "order-text-break", ty: Ty::Choice(&["keep", "flow"], "keep"), help: "文のブロックで、src の改行で行を改めるか（keep 改める・flow 空白 1 つと同じ。block）" },
    Spec { name: "order-text-color", ty: Ty::Text("contrast"), help: "文のブロックの字の色（contrast 下の絵との明暗の差を付ける・fit 絵に合わせる・rrggbb その色。block）" },
    Spec { name: "order-text-contrast", ty: Ty::Num(0.0, 1.0, 0.6), help: "contrast で、見える色を明暗の反対へ寄せる割合（不透明度 -a より大きい分は黒・白で頭打ち。block）" },
    Spec { name: "order-text-pivot", ty: Ty::Num(0.0, 255.0, 128.0), help: "contrast で、明るい・暗いを分ける明るさ（0.299R + 0.587G + 0.114B。block）" },
    Spec { name: "order-space", ty: Ty::Choice(&["auto", "skip", "keep"], "auto"), help: "文の順の src の空白・改行（auto は文のブロックと格子で keep・ほかは skip。keep は空白の続き 1 つを空白 1 つ（ブロック）・空きのマス 1 つ（格子）に。skip は詰める。GDR-FIT-027）" },
    Spec { name: "order-sep", ty: Ty::Text("\u{3000}"), help: "文を繰り返すとき（格子・--digit-order-fill repeat）、繰り返しの間に挟む文字列（空白は空白の扱い --digit-order-space に従い、ほかの字は置く。空なら挟まない。既定は全角の空白 1 つ。GDR-FIT-028）" },
    Spec { name: "text", ty: Ty::Text(""), help: "数字の格子の字を行ごとのテキストに書き出すファイル（--video は最後のコマ。GDR-IO-026・GDR-IO-027）" },
    Spec { name: "order-point", ty: Ty::Choice(&["auto", "on", "off"], "auto"), help: "メーター・流れる列で頭の字の後に小数点を書くか（auto は --digit-order pi のときだけ on。印の近道の番号も小数の桁で数える。GDR-ANIM-040）" },
    Spec { name: "message-offset", ty: Ty::Num(-600.0, 600.0, 0.0), help: "時刻付きの文を動画に合わせるずれ（秒。正の値で早く出る）" },
];

/// `--digit-set` を読む: 0〜9 の字を 1 字以上（重なりは 1 つにまとめ、小さい順に）
pub fn parse_set(s: &str) -> Result<Vec<u8>, String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("--digit-set は 0〜9 の字を 1 字以上です: {s}"));
    }
    let mut v: Vec<u8> = s.bytes().map(|b| b - b'0').collect();
    v.sort();
    v.dedup();
    Ok(v)
}

pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 文のブロックの字の色の決め方（`--digit-order-text-color`。GDR-FIT-027）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextColor {
    /// その位置で絵に合わせた色
    Fit,
    /// 下の絵との明暗の差（寄せる割合 k・明るい暗いを分ける明るさ）
    Contrast { k: f64, pivot: f64 },
    /// 決めた色
    Rgb([f64; 3]),
}

/// 文のブロック（GDR-FIT-027）: 文の字 k の位置と大きさ（評価の画素。0.1 単位）と色の決め方
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub place: Vec<(f64, f64, f64)>,
    pub color: TextColor,
}

/// 数字の図形の設定（`Target` が持つ。GDR-FIT-016）。字形の表・置いてよい数字・並びの束ね（GDR-DEV-006）
#[derive(Clone, Debug, PartialEq)]
pub struct Digits {
    pub glyphs: Glyphs,
    /// 置いてよい数字（小さい順。既定は 0〜9。GDR-FIT-018）
    pub set: Vec<u8>,
    /// 並び（何番目に何を置くか。GDR-DEV-006）
    pub order: Order,
    /// メーター・流れる列で頭の字の後に小数点を書くか（`--digit-order-point`。None は並びの決まりのまま。GDR-ANIM-040）
    pub point: Option<bool>,
    /// 丸ごとの字形の字の並び（私用領域の印の字 U+F0000 + i が i 番目。台本のラベル。GDR-ANIM-040）
    pub wholes: Vec<String>,
    /// 文の字を置けなくても置くか（`--digit-order-text-force`。GDR-FIT-026）
    pub force: bool,
    /// 文のブロック（`--digit-order-text-at block`。GDR-FIT-027）
    pub block: Option<Block>,
}

impl Digits {
    /// `--digit-order` を読む: free・pi・数字の列。n は図形の数（pi の桁の数）
    pub fn new(glyphs: Glyphs, order: &str, n: usize) -> Result<Digits, String> {
        Ok(Digits { glyphs, set: (0..10).collect(), order: Order::new(order, n)?, point: None, wholes: Vec::new(), force: false, block: None })
    }

    /// 置いてよい数字を絞る（GDR-FIT-018）。並びの縛りの字はすべてこの中に、円周率は 10 字全部のときだけ
    pub fn with_set(mut self, set: Vec<u8>) -> Result<Digits, String> {
        crate::order::check_order(if self.order.rule == crate::order::Rule::Pi { "pi" } else { "" }, &set)?;
        if let Some(d) = self.order.seq.iter().find(|d| !set.contains(d)) {
            return Err(format!("--digit-order の字 {d} が --digit-set にありません"));
        }
        self.set = set;
        Ok(self)
    }

    /// 置く順を乱数で決める（置いてよい字から n 個。seed で決まる）
    pub fn randomize(&mut self, n: usize, seed: u64) {
        self.order.randomize(&self.set, n, seed);
    }

    /// メーター・流れる列の数字の書き方（並びの決まりの答えに `--digit-order-point` をかける。GDR-ANIM-040）
    pub fn meter(&self) -> crate::order::Meter {
        let mut m = self.order.meter();
        if let Some(p) = self.point {
            m.point = p;
            m.lead = p;
        }
        m
    }

    /// src と既定の台本の組（GDR-ANIM-040。台本を付けず、近道の印が auto のとき読む）
    pub fn default_script(&self) -> Option<&'static str> {
        match self.order.rule {
            crate::order::Rule::Pi => Some("pi-feynman"),
            _ => None,
        }
    }

    /// 字の番号の、台本のラベル（丸ごとの字形はその字の並び。置かない字は除く。GDR-ANIM-040）
    pub fn label(&self, d: u8) -> Option<String> {
        let c = *self.glyphs.chars.get(d as usize)?;
        if crate::glyph::is_whole(c) {
            let w = self.wholes.get(c as usize - 0xF0000)?;
            Some(w.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect())
        } else {
            Some(c.to_string())
        }
    }

    /// 乱択の数字（置いてよい数字から。10 字全部なら今までと同じ乱数の使い方）
    pub fn pick(&self, k: usize) -> u8 {
        self.set[k]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 並びの縛り（GDR-FIT-020・021）: 文の字を置き終えたら埋める種類・乱数の並びは種で決まる
    #[test]
    fn digits_fixed_and_random() {
        let sq = "M 0 0\nL 500 0\nL 500 500\nZ\n";
        let out = format!("F 800 200\nG が\nA 1000\n{sq}");
        let g = Glyphs::parse_text(&out, "F", 1, "がが", &['が'], &[]).unwrap().glyphs;
        // 文の字を置き終えたら、埋める種類（並びの縛りの後）
        let mut d = Digits::new(g.clone(), "free", 5).unwrap();
        d.order.seq = vec![0, 0];
        assert_eq!(d.order.fixed(1), crate::order::Fixed::Glyph(0));
        assert_eq!(d.order.fixed(2), crate::order::Fixed::Glyph(0));
        let k = crate::geom::Kinds::parse("ellipse,rect").unwrap();
        d.order.rule = crate::order::Rule::Text { len: 2, tail: crate::order::Tail::Shapes(k) };
        assert_eq!(d.order.fixed(2), crate::order::Fixed::Fill(k));
        // 乱数の並びは種で決まる
        let mut d = Digits::new(g.clone(), "random", 5).unwrap().with_set(vec![0]).unwrap();
        d.randomize(5, 1);
        assert_eq!(d.order.seq, vec![0; 5]);
        let mut a = Digits::new(Glyphs { chars: ('0'..='9').collect(), ..g.clone() }, "random", 50).unwrap();
        a.set = vec![0, 1];
        let mut b = a.clone();
        a.randomize(50, 7);
        b.randomize(50, 7);
        assert_eq!(a.order.seq, b.order.seq);
        b.randomize(50, 8);
        assert_ne!(a.order.seq, b.order.seq);
        assert!(a.order.seq.contains(&0) && a.order.seq.contains(&1));
    }

    #[test]
    fn builtin_kaomoji_place_on_apple() {
        // 組み込みの顔文字の字は、既定のフォントで全部置ける（GDR-FIT-022）
        if !cfg!(target_vendor = "apple") {
            return;
        }
        let font = defaults().str("font").to_string();
        let t = crate::glyph::Glyphs::load_text(&font, 6, &crate::textsrc::KAOMOJI.concat()).unwrap();
        assert!(t.skipped.is_empty(), "{:?}", t.skipped);
    }
}
