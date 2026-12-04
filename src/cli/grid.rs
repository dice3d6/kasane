//! 数字の格子のマスと字の選び方（`draw` と `run_grain` の両方が使う）。`src/cli.rs` から移した（GDR-DEV-007）

use super::*;

/// 見える字のマス（GDR-IO-026）: 空白でなく、SVG に書く色が地の色と違う
pub(super) fn visible_cells(painted: &[Option<Shape>], ground: [f64; 3]) -> Vec<bool> {
    painted.iter().map(|b| b.is_some_and(|b| rgb(b.color) != rgb(ground))).collect()
}

/// 格子の字をテキストに書く（GDR-IO-026）。格子がない（--video の最後のコマの粒度が 0。GDR-IO-027）なら空のテキスト
pub(super) fn write_grid_text(path: &str, grid: Option<(&dgrid::Layout, &[u8], &[bool])>, dg: &digit::Digits) -> Result<(), String> {
    let (txt, rows) = match grid {
        Some((lay, ds, vis)) => (dgrid::text(lay, ds, &dg.glyphs.chars, vis, dg.glyphs.wide), lay.rows),
        None => (String::new(), 0),
    };
    std::fs::write(path, txt).map_err(|e| format!("{path}: {e}"))?;
    say!("テキスト → {path}（{rows} 行）");
    Ok(())
}

/// 数字の格子の字の選び方: auto は、文字の格子なら合う字（delta。GDR-FIT-019）、ほかは 1 枚の絵は誤差拡散・動画は表のディザ
pub(super) fn grid_pick(ds: &opts::Set, dg: &digit::Digits, video: bool) -> dgrid::Pick {
    if ds.str("grid-pick") == "auto" && dg.glyphs.cell { dgrid::Pick::Delta } else { dgrid::Pick::parse(ds.str("grid-pick"), video) }
}

/// 数字の格子の割り付け（GDR-FIT-018）。いちばん細かい格子の字が --digit-min より小さければ誤り（足りる -s を書く）
pub(super) fn grid_layout(cm: &Common, dg: &digit::Digits, w: usize, h: usize, cols: usize) -> Result<dgrid::Layout, String> {
    let ds = &cm.o.digit_set;
    let hw = dg.set.iter().map(|&d| dg.glyphs.g[d as usize].hw).fold(0.0, f64::max);
    let lay = dgrid::Layout::new(w, h, cols, ds.num("grid-gap"), hw);
    let min = (ds.num("min") * 10.0).ceil() / 10.0;
    if lay.s < min {
        let need = (cm.size * min / lay.s).ceil();
        return Err(format!("数字の格子の字が小さすぎます（字の大きさ {} < --digit-min {min}）。列を減らすか -s を {need} 以上にしてください", lay.s));
    }
    Ok(lay)
}
