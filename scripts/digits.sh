#!/bin/bash
# 無理数などの桁を src のファイルにする道具（GDR-ANIM-040）。kasane は無理数を計算しないので、bc で求めて数字だけを書き出す。
# 使い方: scripts/digits.sh 名前 桁の数 > 出力.txt
#   名前: pi（円周率）・e（ネイピア数）・phi（黄金比）・sqrt2（√2）・ln2（2 の自然対数）
#   出力は 0〜9 だけ（小数点・bc の折り返しの \ なし。最後に改行 1 つ）。整数の部分の桁も含む（e なら 2718…）。頭の 0 は落とす（ln2 は 6931…）
#   kasane へは --digit-order-file 出力.txt --digit-order-file-as digits で渡す
# bc は最後の数桁が切り捨てでずれることがあるので、多めに求めてから頭の桁の数で切る
set -eu
name=${1:?名前（pi・e・phi・sqrt2・ln2）}
n=${2:?桁の数}
case $n in ''|*[!0-9]*) echo "桁の数は正の整数です: $n" >&2; exit 2 ;; esac
[ "$n" -ge 1 ] || { echo "桁の数は 1 以上です: $n" >&2; exit 2; }
case $name in
  pi) expr='4*a(1)' ;;
  e) expr='e(1)' ;;
  phi) expr='(1+sqrt(5))/2' ;;
  sqrt2) expr='sqrt(2)' ;;
  ln2) expr='l(2)' ;;
  *) echo "名前は pi・e・phi・sqrt2・ln2 です: $name" >&2; exit 2 ;;
esac
BC_LINE_LENGTH=0 bc -l <<< "scale=$((n + 10)); $expr" | tr -d '.\n\\' | sed 's/^0*//' | cut -c1-"$n"
