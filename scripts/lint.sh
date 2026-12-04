#!/bin/bash
# cargo clippy を誤り 0・警告 0 で通るか確かめる（GDR-DEV-009）。テストのコードも見る。
# 数式に合わない lint は src/lib.rs の頭で crate 全体で許している（理由もそこ）。出力を変える直しはしない（その場で許して理由を書く）
# コミットの前の hook には入れない（rustc の版が上がって lint が増えたとき、関係のないコミットが止まらないように）。段の終わり・整理の前後に手で走らせる
# 使い方: scripts/lint.sh  … 並行の cargo test と target/ を取り合いたくなければ CARGO_TARGET_DIR を付けて走らせる
set -eu
cd "$(dirname "$0")/.."
cargo clippy --all-targets --quiet -- -D warnings
echo "clippy: 誤り 0・警告 0"
