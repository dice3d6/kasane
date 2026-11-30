#!/bin/sh
# 図形の枚数と画質の関係（教材の道具）。kasane で 1 枚描き、頭から 1・3・10・30…枚で切った絵の PSNR を測って、
# 表（標準出力と curve.tsv）・グラフ（curve.png）・途中の絵を並べたもの（steps.png）を書く。macOS 専用（sips）
# 使い方: curve.sh 入力.bmp 出力ディレクトリ [kasane のオプション…]（-q・--style・--shape などをそのまま渡す。--layers は不可）
#         既にある SVG を測るなら: python3 curve.py 入力.bmp 描いた.svg 出力ディレクトリ
set -eu
in=$1; out=$2; shift 2
dir=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"
kasane "$in" "$out/out.svg" "$@" >/dev/null
python3 -I "$dir/curve.py" "$in" "$out/out.svg" "$out"
