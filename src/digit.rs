//! 数字の図形の束ね（GDR-DEV-006）: 字形の表（`src/glyph.rs`）と並びと置いてよい数字を 1 つに束ね、
//! 数字の図形のオプションの表（`--digit-*`。GDR-FIT-016）を持つ。引数 `Opt` と知らせの文は知らない（組み立ては `src/cli.rs`）。

use crate::glyph::Glyphs;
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
    Spec { name: "order-file-as", ty: Ty::Choice(&["text", "lossy", "bytes", "hex"], "text"), help: "--digit-order-file の読み方（text UTF-8 の文として丸ごと（時刻付きの歌詞 LRC なら時刻の印を外して時刻の順に）・lossy UTF-8 で読めないバイトは飛ばす・bytes 1 バイトを 1 字（Windows-1252）・hex 1 バイトを 16 進の 2 字。lossy・bytes・hex は置ける字が図形の数に届くまで読む。GDR-FIT-021）" },
    Spec { name: "order-file-max", ty: Ty::Num(1.0, 4096.0, 16.0), help: "--digit-order-file を読む上限（MiB。lossy・bytes・hex はここで止め、text は超えたら誤り）" },
    Spec { name: "order-fill", ty: Ty::Text("ellipse"), help: "文の順の文が図形の数より短いとき、残りを補う図形（--shape と同じ書き方: ellipse・triangle・rect・mix。カンマで並べると図形ごとに乱数で選ぶ。repeat なら文を頭から繰り返す。kaomoji なら顔文字で補う。GDR-FIT-021・GDR-FIT-022）" },
    Spec { name: "order-fill-kaomoji", ty: Ty::Text(""), help: "顔文字で補うときの顔文字の一覧（空白で区切る。空なら組み込みの一覧）" },
    Spec { name: "order-fill-kaomoji-whole", ty: Ty::Num(0.0, 100000.0, 40.0), help: "顔文字で補う頭の何枚を、顔文字を丸ごと 1 枚の図形にするか（その後は 1 字ずつ。整数に丸める）" },
    Spec { name: "text", ty: Ty::Text(""), help: "数字の格子の字を行ごとのテキストに書き出すファイル（--video は最後のコマ。GDR-IO-026・GDR-IO-027）" },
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

/// 数字の図形の設定（`Target` が持つ。GDR-FIT-016）
#[derive(Clone, Debug, PartialEq)]
pub struct Digits {
    pub glyphs: Glyphs,
    /// 置く順の数字（空なら数字も探す = free）
    pub seq: Vec<u8>,
    /// 円周率の順か（メーターで 3 の後に小数点を書く）
    pub pi: bool,
    /// 置いてよい数字（小さい順。既定は 0〜9。GDR-FIT-018）
    pub set: Vec<u8>,
    /// 埋めた文のバイトの数（埋めていなければ 0。並び seq は文のビット。GDR-IO-025）
    pub msg_bytes: usize,
    /// 時刻付きの歌詞（--video ではコマの時刻の行を埋める。GDR-IO-025）
    pub lyrics: Option<crate::bits::Lyrics>,
    /// 文の順の文の字の数（文の順でなければ 0。GDR-FIT-020）
    pub text_len: usize,
    /// 並びを置き終えたら埋める図形の種類（None なら並びを繰り返す。GDR-FIT-021）
    pub fill: Option<crate::geom::Kinds>,
}

impl Digits {
    /// `--digit-order` を読む: free・pi・数字の列。n は図形の数（pi の桁の数）
    pub fn new(glyphs: Glyphs, order: &str, n: usize) -> Result<Digits, String> {
        let seq = match order {
            "free" => Vec::new(),
            "pi" => crate::glyph::pi_digits(n.max(1)),
            "random" => Vec::new(),
            s if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => s.bytes().map(|b| b - b'0').collect(),
            s => return Err(format!("--digit-order は free・pi・数字の列（0〜9）です: {s}")),
        };
        Ok(Digits { glyphs, seq, pi: order == "pi", set: (0..10).collect(), msg_bytes: 0, lyrics: None, text_len: 0, fill: None })
    }

    /// 置いてよい数字を絞る（GDR-FIT-018）。並びの縛りの字はすべてこの中に、円周率は 10 字全部のときだけ
    pub fn with_set(mut self, set: Vec<u8>) -> Result<Digits, String> {
        crate::glyph::check_order(if self.pi { "pi" } else { "" }, &set)?;
        if let Some(d) = self.seq.iter().find(|d| !set.contains(d)) {
            return Err(format!("--digit-order の字 {d} が --digit-set にありません"));
        }
        self.set = set;
        Ok(self)
    }

    /// 置く順を乱数で決める（置いてよい字から n 個。seed で決まる）
    pub fn randomize(&mut self, n: usize, seed: u64) {
        let mut r = crate::fit::Rng::new(seed ^ 0x9E37_79B9_7F4A_7C15);
        self.seq = (0..n.max(1)).map(|_| self.set[r.n(self.set.len() as u64) as usize]).collect();
    }

    /// 乱択の数字（置いてよい数字から。10 字全部なら今までと同じ乱数の使い方）
    pub fn pick(&self, k: usize) -> u8 {
        self.set[k]
    }

    /// 置いた数 placed の次の縛り: 並びがなければ Free・並びの中なら Glyph・埋める種類があり並びを置き終えたら Kind（GDR-FIT-021）
    pub fn fixed(&self, placed: usize) -> crate::fit::Fixed {
        use crate::fit::Fixed;
        match (self.seq.is_empty(), self.fill) {
            (true, _) => Fixed::Free,
            (false, Some(k)) if placed >= self.seq.len() => Fixed::Fill(k),
            _ => Fixed::Glyph(self.seq[placed % self.seq.len()]),
        }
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
        d.seq = vec![0, 0];
        assert_eq!(d.fixed(1), crate::fit::Fixed::Glyph(0));
        assert_eq!(d.fixed(2), crate::fit::Fixed::Glyph(0));
        let k = crate::geom::Kinds::parse("ellipse,rect").unwrap();
        d.fill = Some(k);
        assert_eq!(d.fixed(2), crate::fit::Fixed::Fill(k));
        // 乱数の並びは種で決まる
        let mut d = Digits::new(g.clone(), "random", 5).unwrap().with_set(vec![0]).unwrap();
        d.randomize(5, 1);
        assert_eq!(d.seq, vec![0; 5]);
        let mut a = Digits::new(Glyphs { chars: ('0'..='9').collect(), ..g.clone() }, "random", 50).unwrap();
        a.set = vec![0, 1];
        let mut b = a.clone();
        a.randomize(50, 7);
        b.randomize(50, 7);
        assert_eq!(a.seq, b.seq);
        b.randomize(50, 8);
        assert_ne!(a.seq, b.seq);
        assert!(a.seq.contains(&0) && a.seq.contains(&1));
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
