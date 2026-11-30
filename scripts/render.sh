#!/bin/sh
# SVG を PNG に描く（見て確かめる用。最後はブラウザで確かめる）。SVG は大きいので、これで PNG にしてから見る
# 使い方: render.sh 入力.svg 出力.png
set -eu
/usr/bin/sips -s format png "$1" --out "$2" >/dev/null
echo "$2"
