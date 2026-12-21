#!/bin/sh
# 作業用の絵に多角形の線を重ねた PNG を作る（ファイルごとに 紫・水色・黄・緑・橙）
# 骨のファイル（kasane の --rig）も渡せる: 関節を四角、線の骨を線、親子のつながりを点線で重ねる
# 使い方: outline.sh work.bmp 出力.png 多角形か骨のファイル…
set -eu
d=$(cd "$(dirname "$0")" && pwd)
work=$1; out=$2; shift 2
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
python3 -I "$d/outline.py" "$work" "$tmp/o.bmp" "$@" >/dev/null
/usr/bin/sips -s format png "$tmp/o.bmp" --out "$out" >/dev/null
echo "$out"
