#!/bin/sh
# 元の絵に描き足しの SVG を重ねた PNG を作る（隠れていた所を描き足し、層の設定の input= に渡す。GDR-LAYER-006）
# 使い方: overlay.sh 元の絵 描き足し.svg 出力.png（SVG は元の絵と同じ width・height で、描き足す所だけを書く。ほかは透明のまま残る。ffmpeg が要る）
set -eu
command -v ffmpeg >/dev/null || { echo "ffmpeg がありません" >&2; exit 1; }
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
/usr/bin/sips -s format png "$2" --out "$tmp/o.png" >/dev/null
size() { /usr/bin/sips -g pixelWidth -g pixelHeight "$1" | awk '/pixel/ { printf "%s ", $2 }'; }
[ "$(size "$1")" = "$(size "$tmp/o.png")" ] || { echo "大きさが違います（元の絵 $(size "$1")・描き足し $(size "$tmp/o.png")）。SVG の width・height を元の絵にそろえてください" >&2; exit 1; }
ffmpeg -v error -y -i "$1" -i "$tmp/o.png" -filter_complex "[0]format=gbrap[a];[1]format=gbrap[b];[a][b]overlay=format=gbrp,format=rgb24" -frames:v 1 "$3"
echo "$3"
