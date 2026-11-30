#!/bin/sh
# 書き出した SVG を入力と同じ大きさで描き（sips）、入力の BMP との RMSE と PSNR を出す（GDR-FIT-002）。macOS 専用の開発の道具
# 使い方: scripts/quality.sh 入力.bmp 出力.svg [描いた PNG の書き出し先]
set -eu
in=$1; svg=$2; png=${3:-}
dir=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
w=$(sips -g pixelWidth "$in" | awk '/pixelWidth/{print $2}')
h=$(sips -g pixelHeight "$in" | awk '/pixelHeight/{print $2}')
# width・height がなければ足す
if grep -q '<svg[^>]* width=' "$svg"; then cp "$svg" "$tmp/a.svg"; else
  sed "s|<svg xmlns=\"http://www.w3.org/2000/svg\"|<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"$w\" height=\"$h\"|" "$svg" > "$tmp/a.svg"; fi
sips -s format bmp "$tmp/a.svg" --out "$tmp/a.bmp" >/dev/null
[ -n "$png" ] && sips -s format png "$tmp/a.bmp" --out "$png" >/dev/null
python3 -I "$dir/psnr.py" "$in" "$tmp/a.bmp"
