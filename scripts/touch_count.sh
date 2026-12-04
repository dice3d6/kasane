#!/bin/bash
# ディレクトリを分けた効き目を数える道具（GDR-DEV-007 §5）: ある時点から、機能のコミット（feat・fix。整理の refactor・chore・test・docs は除く）が、
# ディレクトリの中のどのファイルを何回触ったかと、1 コミットが触ったファイルの数を出す。並んで走るセッションの順番待ちが減ったかを見る
# 使い方: scripts/touch_count.sh ディレクトリ 起点のコミット   例: scripts/touch_count.sh src/cli 3a3ae8f
set -eu
dir=${1:?ディレクトリ}; from=${2:?起点のコミット}
cd "$(dirname "$0")/.."
commits=$(git log --format='%h %s' "$from"..HEAD -- "$dir" | grep -E '^[0-9a-f]+ (feat|fix)' | cut -d' ' -f1 || true)
n=$(echo "$commits" | grep -c . || true)
echo "$from から、$dir を触った機能のコミット: $n 個"
[ "$n" = 0 ] && exit 0
echo "== ファイルごとの回数"
for c in $commits; do git show --name-only --format= "$c" -- "$dir"; done | sort | uniq -c | sort -rn
echo "== 1 コミットが触ったファイルの数（数: コミットの数）"
for c in $commits; do git show --name-only --format= "$c" -- "$dir" | grep -c .; done | sort -n | uniq -c | awk '{print $2 ": " $1}'
