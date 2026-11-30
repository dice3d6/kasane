#!/bin/sh
# プレビューの HTML を、層をずらした状態で画面に撮る（Chrome の headless）。dx,dy は -1〜1
# 使い方: shot.sh preview.html dx,dy 出力.png [幅] [高さ]
set -eu
C="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
[ -x "$C" ] || { echo "Chrome がありません。プレビューはブラウザで開いて確かめてください" >&2; exit 1; }
html=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
"$C" --headless=new --disable-gpu --hide-scrollbars --window-size="${4:-800},${5:-450}" --screenshot="$3" "file://$html#$2" 2>/dev/null
echo "$3"
