//! kasane：画像を、半透明の回転した楕円（既定）・三角形・長方形を重ねて模写し、SVG に書き出す。
//! 層に分けて動かすために、描く範囲と、埋めてから描く穴（多角形か白黒の絵）を指定できる。
//! 層の設定ファイルで複数の層を一度に描き、動かして見るプレビューの HTML も書ける。
//! 精度を段階で選べ（GDR-CLI-001）、制作の過程を MP4 の動画に書ける（GDR-IO-003）。クイズの演出の動画も書ける（GDR-IO-005）。エフェクトの動画（GDR-ANIM-017）も書ける。


// cargo clippy で crate 全体で許す lint（GDR-DEV-009。ほかは警告 0 を保つ。走らせるのは scripts/lint.sh）
// 添え字のループ: 画素・係数の配列を同じ添え字で何本も読む数式のループで、zip に直すと読みにくくなる
#![allow(clippy::needless_range_loop)]
// 込み入った型: 関数の中の一時の組で、型の別名を作ると読む所が散る
#![allow(clippy::type_complexity)]
// 引数の多さ: 描く・評価する関数は数の引数が多い。構造体にまとめるのは意味のある組が見えたとき
#![allow(clippy::too_many_arguments)]
// 否定の比較: !(x > 0.0) は NaN も弾くためにわざと否定で書く（x <= 0.0 にすると NaN のとき逆になる）
#![allow(clippy::neg_cmp_op_on_partial_ord)]

mod anim;
mod audio;
mod bmp;
mod breathe;
mod camera;
mod cli;
mod effect;
mod ffi;
mod film;
mod finale;
mod fit;
mod geom;
mod bits;
mod dgrid;
mod digit;
mod glyph;
mod grain;
mod ground;
mod hype;
mod iocheck;
mod layers;
mod mask;
mod morph;
mod movie;
mod opts;
mod orbit;
mod order;
mod palette;
mod parts;
mod platform;
mod prep;
mod quiz;
mod raster;
mod replay;
mod rng;
mod scenario;
mod share;
mod silhouette;
mod song;
mod synth;
mod textblock;
mod textsrc;
mod toss;

pub use cli::{cli_main, run_args};

/// コードの層と依存の向き（GDR-DEV-007）。0 基盤・1 中核・2 演出・3 入口。下の層は上の層を使わず、モジュールの間に循環を作らない。
/// 新しいモジュールは層を決めて `TIERS` に足す（足さないと `cargo test` が落ちる）
#[cfg(test)]
mod arch {
    use std::collections::{BTreeMap, BTreeSet};

    /// 層の表。基盤 = ほかのモジュールを知らない道具。中核 = 絵を図形で描く計算（動画の入れ物・音・演出を知らない）。
    /// 演出 = 描いた図形を動画・音・HTML にする（引数 `Opt` を知らない）。入口 = 引数を読み、組み立てて走らせる
    const TIERS: &[(&str, u8)] = &[
        // 0 基盤
        ("geom", 0),
        ("bmp", 0),
        ("platform", 0),
        ("opts", 0),
        ("iocheck", 0),
        ("silhouette", 0),
        ("rng", 0),
        ("raster", 0),
        // 1 中核
        ("fit", 1),
        ("palette", 1),
        ("mask", 1),
        ("prep", 1),
        ("glyph", 1),
        ("order", 1),
        ("textsrc", 1),
        ("textblock", 1),
        ("bits", 1),
        ("digit", 1),
        ("dgrid", 1),
        ("share", 1),
        // 2 演出
        ("movie", 2),
        ("replay", 2),
        ("film", 2),
        ("audio", 2),
        ("synth", 2),
        ("effect", 2),
        ("parts", 2),
        ("quiz", 2),
        ("camera", 2),
        ("anim", 2),
        ("morph", 2),
        ("grain", 2),
        ("ground", 2),
        ("hype", 2),
        ("finale", 2),
        ("scenario", 2),
        ("layers", 2),
        ("breathe", 2),
        ("orbit", 2),
        ("toss", 2),
        ("song", 2),
        // 3 入口
        ("cli", 3),
        ("ffi", 3),
        ("lib", 3),
        ("main", 3),
    ];
    const NAMES: [&str; 4] = ["基盤", "中核", "演出", "入口"];

    /// ソースの中の `crate::名前` と `use crate::{名前, …}` の、表にある名前（`//` で始まる行は読まない。`super::` は見ない）
    fn refs(src: &str, known: &BTreeMap<&str, u8>) -> BTreeSet<String> {
        let text: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let ident = |s: &str| s.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>();
        let mut out = BTreeSet::new();
        let mut rest = text.as_str();
        while let Some(i) = rest.find("crate::") {
            rest = &rest[i + 7..];
            if let Some(body) = rest.strip_prefix('{') {
                // 折り返した use も、入れ子の {…} も: 深さ 0 の , で切った項目の頭の名前
                let (mut depth, mut item) = (0, String::new());
                for c in body.chars() {
                    match c {
                        '{' => depth += 1,
                        '}' if depth == 0 => break,
                        '}' => depth -= 1,
                        ',' if depth == 0 => {
                            out.insert(ident(item.trim()));
                            item.clear();
                            continue;
                        }
                        _ => {}
                    }
                    item.push(c);
                }
                out.insert(ident(item.trim()));
            } else {
                out.insert(ident(rest));
            }
        }
        out.retain(|n| known.contains_key(n.as_str()));
        out
    }

    /// (モジュール, 中身) の組を層の表に照らした誤りの一覧と、拾った参照の数
    fn check(files: &[(String, String)], tiers: &[(&str, u8)]) -> (Vec<String>, usize) {
        let known: BTreeMap<&str, u8> = tiers.iter().copied().collect();
        let mut errs = Vec::new();
        let mut graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (m, src) in files {
            if !known.contains_key(m.as_str()) {
                errs.push(format!("src/{m} がコードの層の表にありません。層（0 基盤・1 中核・2 演出・3 入口）を決めて src/lib.rs の TIERS に足してください（GDR-DEV-007）"));
                continue;
            }
            let e = graph.entry(m.clone()).or_default();
            e.extend(refs(src, &known).into_iter().filter(|r| r != m));
        }
        for (m, _) in tiers {
            if !files.iter().any(|(f, _)| f == m) {
                errs.push(format!("コードの層の表の {m} に当たるファイルがありません。src/lib.rs の TIERS から消してください（GDR-DEV-007）"));
            }
        }
        let n = graph.values().map(|s| s.len()).sum();
        for (m, rs) in &graph {
            for r in rs {
                let (a, b) = (known[m.as_str()], known[r.as_str()]);
                if a < b {
                    errs.push(format!(
                        "{m}（{} の層）が {r}（{} の層）を使っています。下の層は上の層を使いません。使う物を下の層に移すか、{m} の層を見直してください（GDR-DEV-007）",
                        NAMES[a as usize], NAMES[b as usize]
                    ));
                }
            }
        }
        // 循環: 深さ優先で戻り辺を探す
        fn dfs(m: &str, g: &BTreeMap<String, BTreeSet<String>>, state: &mut BTreeMap<String, u8>, path: &mut Vec<String>, errs: &mut Vec<String>) {
            state.insert(m.to_string(), 1);
            path.push(m.to_string());
            for r in g.get(m).into_iter().flatten() {
                match state.get(r.as_str()).copied().unwrap_or(0) {
                    0 => dfs(r, g, state, path, errs),
                    1 => {
                        let from = path.iter().position(|p| p == r).unwrap_or(0);
                        let mut c = path[from..].to_vec();
                        c.push(r.clone());
                        errs.push(format!("モジュールの間に循環があります: {}。共通の物を下の層か別のモジュールに移してください（GDR-DEV-007）", c.join(" → ")));
                    }
                    _ => {}
                }
            }
            path.pop();
            state.insert(m.to_string(), 2);
        }
        let mut state = BTreeMap::new();
        for m in graph.keys() {
            if !state.contains_key(m.as_str()) {
                dfs(m, &graph, &mut state, &mut Vec::new(), &mut errs);
            }
        }
        (errs, n)
    }

    /// src/ の .rs を全部読む（`src/名前.rs` と `src/名前/…` は最上位のモジュール 名前）
    fn sources() -> Vec<(String, String)> {
        fn walk(d: &std::path::Path, top: Option<&str>, out: &mut Vec<(String, String)>) {
            let mut es: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect();
            es.sort();
            for p in es {
                let name = p.file_stem().unwrap().to_string_lossy().into_owned();
                if p.is_dir() {
                    walk(&p, Some(top.unwrap_or(&name)), out);
                } else if p.extension().is_some_and(|e| e == "rs") {
                    out.push((top.unwrap_or(&name).to_string(), std::fs::read_to_string(&p).unwrap()));
                }
            }
        }
        let mut out = Vec::new();
        walk(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), None, &mut out);
        out
    }

    #[test]
    fn tiers_hold() {
        let files = sources();
        let (errs, n) = check(&files, TIERS);
        assert!(errs.is_empty(), "{}", errs.join("\n"));
        assert!(n > 50, "参照を拾えていません（{n} 個）");
    }

    #[test]
    fn check_catches() {
        let f = |m: &str, s: &str| (m.to_string(), s.to_string());
        let t: &[(&str, u8)] = &[("a", 0), ("b", 1), ("c", 1)];
        // 基盤が中核を使う
        let (e, _) = check(&[f("a", "use crate::b::X;"), f("b", ""), f("c", "")], t);
        assert!(e.len() == 1 && e[0].contains("a（基盤 の層）が b（中核 の層）"), "{e:?}");
        // 同じ層の循環（折り返した use・入れ子・コメントの行は読まない）
        let (e, n) = check(&[f("a", "// crate::c"), f("b", "use crate::{\n  c::{X, Y},\n  a,\n};"), f("c", "fn x() { crate::b::y() }")], t);
        assert!(e.len() == 1 && e[0].contains("循環") && e[0].contains("b → c → b"), "{e:?}");
        assert_eq!(n, 3);
        // 表に無いモジュール・ファイルの無い表の行・モジュールでない名前は読み飛ばす
        let (e, _) = check(&[f("a", "crate::run_args()"), f("b", ""), f("d", "")], t);
        assert!(e.iter().any(|x| x.contains("src/d が")) && e.iter().any(|x| x.contains("表の c に当たる")) && e.len() == 2, "{e:?}");
    }
}
