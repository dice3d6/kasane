#!/bin/sh
# 作業用の絵を作る: 向きを直し、長い辺 800px までの BMP（kasane に渡す）と PNG（見る）にする。
# 見るのも、kasane に渡すのも、多角形の座標も、この絵にそろえる。
# 使い方: work.sh 入力の絵 出力の名前（拡張子なし。例: work → work.bmp と work.png）
set -eu
in=$1; out=$2
/usr/bin/sips -s format bmp "$in" --out "$out.bmp" >/dev/null
w=$(/usr/bin/sips -g pixelWidth "$out.bmp" | awk '/pixelWidth/{print $2}')
h=$(/usr/bin/sips -g pixelHeight "$out.bmp" | awk '/pixelHeight/{print $2}')
if [ "$w" -gt 800 ] || [ "$h" -gt 800 ]; then
  /usr/bin/sips --resampleHeightWidthMax 800 "$out.bmp" >/dev/null
fi
/usr/bin/sips -s format png "$out.bmp" --out "$out.png" >/dev/null
/usr/bin/sips -g pixelWidth -g pixelHeight "$out.bmp" | awk '/pixel/{printf "%s ", $2} END{print "（幅 高さ）"}'
