#!/bin/sh
# 画質の基準の写真（GDR-FIT-002 §4.1）を作る: macOS の壁紙を長い辺 800px の BMP にする
# 使い方: scripts/mk_photo.sh 出力.bmp
set -eu
sips -s format bmp /System/Library/Wallpapers/.default/DefaultAerial.jpg --resampleHeightWidthMax 800 --out "$1" >/dev/null
sips -g pixelWidth -g pixelHeight "$1" | tail -2
