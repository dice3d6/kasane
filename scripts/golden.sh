#!/bin/bash
# 前後比べの道具（GDR-DEV-006・007・011・013・015・GDR-PERF-003）: 振る舞いを変えない整理の前後で、同じ入力に同じ出力を返すかを比べる。正解のファイルは持たない。
# 字形は OS のフォントから取るので、基準は機器に依る。基準はコミットせず、整理の前のコミットで save、段ごとに check する。macOS 専用の開発の道具
# 使い方: scripts/golden.sh save|check [基準の置き場所（既定 tmp/golden）]。同時に走らせる組の数は GOLDEN_JOBS（既定 6）・使う実行ファイルは GOLDEN_BIN（既定 target/release/kasane。走っている間にビルドし直すなら写しを渡す）。組を足したら既定の場所に save し直す（違うときは基準と今の行数と、基準に無い組の数を出す）
# 比べるもの: SVG・知らせの文（経過の秒と出力の場所を消す）・--digit-text のテキスト・部品箱の区切りの表・動画（KASANE_RAW_MOV=1 の .raw.mov）・誤りの文
set -u
mode=${1:?save か check}
root=$(cd "$(dirname "$0")/.." && pwd)
base=${2:-$root/tmp/golden}
k=${GOLDEN_BIN:-$root/target/release/kasane}
img=$root/examples/in_00.jpg
# 動画を入力にする組の入力（見本のページには載せていない。前後比べのために残す）
mov=$root/examples/in_00/effect_aurora.mp4
# 作業の場所は OS の一時領域。圧縮しない動画で十数 GB を使うので、空きが足りないときは GOLDEN_TMP で変える（USB のディスクだととても遅い）
work=$(mktemp -d "${GOLDEN_TMP:-${TMPDIR:-/tmp}}/golden_work.XXXXXX"); trap 'rm -rf "$work"' EXIT
out=$work/out; mkdir -p "$out"
sums=$work/sums.txt; : > "$sums"
lrc=$work/l.lrc
printf '[ti:x]\n[00:00.50]かさね<00:01.00>は\n[00:01.50][00:02.50]重ね\nnote\n' > "$lrc"
bin=$work/bin.dat
head -c 4096 "$img" > "$bin"
# src の区切り（GDR-FIT-023・024）: 1 行 1 つの顔文字・画像のパス・行の頭の記号を混ぜた src
kao=$work/kao.txt
printf '(・∀・)\n(´∀｀)\nI love you\n' > "$kao"
icons=$work/icons.txt
printf '%s\n' "$root/examples/icons/flower.png" "$root/examples/icons/heart.png" "$root/examples/icons/ring.png" > "$icons"
mix=$work/mix.txt
printf 'きみに\n=(・∀・)\n@%s\n\\=は\n' "$root/examples/icons/heart.png" > "$mix"

# 1 組: 名前・引数（出力は組ごとの場所 $out/名前/）。知らせの文は秒とパスを消して比べる
one_() {
  local name=$1 dst=$2 out=$out/$1; shift 2
  mkdir -p "$out"
  ( cd "$out" && KASANE_RAW_MOV=1 "$k" "$@" ) > "$out/log.txt" 2>&1
  local st=$?
  echo "status $st" >> "$out/log.txt"
  [ $st -ne 0 ] && echo "注意: $name が status $st で終わりました" >&2
  sed -E -e 's/[0-9]+\.[0-9]+ 秒/N 秒/g' -e 's/（[0-9.]+ 秒）/（N 秒）/g' -e 's/（描き直し[^）]*）/（描き直し N）/g' -e 's/・[0-9]+ 秒・残り [0-9]+ 秒）/・N 秒・残り N 秒）/g' -e "s|$out/||g" -e "s|$work/||g" -e "s|$root/||g" "$out/log.txt" > "$out/log.norm"
  rm "$out/log.txt"
  for f in $(cd "$out" && ls | sort); do
    case $f in *.mp4) continue ;; esac   # MP4 は入れ物に書いた時刻が毎回変わる。.raw.mov で比べる
    # SVG（HTML の中のものも）の metadata の版の番号は消す（版を上げただけで違いにしない）
    case $f in *.svg | *.html) LC_ALL=C sed -E -i '' 's/<metadata>kasane=[0-9.]+ /<metadata>kasane=N /g' "$out/$f" ;; esac
    echo "$name/$f $(shasum -a 256 "$out/$f" | cut -d' ' -f1)" >> "$dst"
  done
  rm -rf "$out"
}
# 組は $jobs 個ずつ並べて走らせる（kasane の結果はスレッドの数によらない）。行は組ごとのファイルに書き、最後に書いた順につなぐ
jobs=${GOLDEN_JOBS:-6}
part=$work/part; mkdir -p "$part"; no=0
case_() {
  no=$((no + 1))
  while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do sleep 0.05; done
  one_ "$1" "$part/$(printf %04d $no)" "${@:2}" &
}

c=(--shape digit -s 400)
# 数字の図形（自由・円周率・数字の列・使う数字）
case_ digit_free "$img" a.svg "${c[@]}" -n 80
case_ digit_pi "$img" a.svg "${c[@]}" -n 60 --digit-order pi
case_ digit_list "$img" a.svg "${c[@]}" -n 60 --digit-order 31415 --digit-set 1345
case_ digit_set "$img" a.svg "${c[@]}" -n 60 --digit-set 01 --batch 4
# 数字の格子（binary・円周率・文のビット・時刻付きの歌詞）
case_ grid_binary "$img" a.svg --style binary --digit-grid 24 --digit-text t.txt
case_ grid_pi "$img" a.svg --shape digit --digit-grid 20 --digit-order pi -a 1 -s 600
case_ grid_msg "$img" a.svg --style binary --digit-grid 24 --digit-message かさねは重ね
case_ grid_lrc "$img" a.svg --style binary --digit-grid 24 --digit-message-file "$lrc"
# 文字の格子（aa）
case_ grid_aa "$img" a.svg --style aa --digit-grid 24 --digit-text t.txt
# 文字の図形（自由・乱数）
case_ chars_free "$img" a.svg "${c[@]}" -n 60 --digit-chars あいう! --batch 4
case_ chars_random "$img" a.svg "${c[@]}" -n 60 --digit-chars あいう! --digit-order random --seed 3
# 文の順（読み方・尾・文が図形の数以上・--batch）
case_ text_fill "$img" a.svg "${c[@]}" -n 60 --digit-order-text がんばれ！
case_ text_fill_batch "$img" a.svg "${c[@]}" -n 60 --digit-order-text がんばれ！ --digit-order-fill ellipse,rect,triangle --batch 4
case_ text_repeat "$img" a.svg "${c[@]}" -n 40 --digit-order-text がんばれ！ --digit-order-fill repeat --batch 4
case_ text_long "$img" a.svg "${c[@]}" -n 8 --digit-order-text がんばれ！ありがとう --batch 4
case_ text_kaomoji "$img" a.svg "${c[@]}" -n 60 --digit-order-text がんばれ --digit-order-fill kaomoji --digit-order-fill-kaomoji-whole 5
case_ text_kaomoji_custom "$img" a.svg "${c[@]}" -n 40 --digit-order-text が --digit-order-fill kaomoji --digit-order-fill-kaomoji "(・∀・) (´∀｀)"
case_ text_tail "$img" a.svg "${c[@]}" -n 40 --digit-order-text がんばれ！ --digit-order-text-at tail --digit-order-text-min 6 --digit-order-text-max 9 --digit-order-text-tilt 10 --batch 4
case_ text_spread "$img" a.svg "${c[@]}" -n 40 --digit-order-text がんばれ！ --digit-order-text-at spread --digit-order-text-force off --batch 4
case_ text_block "$img" a.svg "${c[@]}" -n 40 --digit-order-text "がんばれ！
いつも" --digit-order-text-at block --batch 4
case_ text_block_rgb "$img" a.svg "${c[@]}" -n 40 --digit-order-text "Go  for it" --digit-order-text-at block --digit-order-text-color ffffff --digit-order-text-box 0.1,0.1,0.9,0.4 --digit-order-text-align left --digit-order-space skip --batch 4
case_ text_sep "$img" a.svg "${c[@]}" -n 40 --digit-order-text がんばれ --digit-order-fill repeat --digit-order-sep ♪ --batch 4
case_ grid_text "$img" a.svg --shape digit --digit-grid 24 -a 1 --digit-order-text "がんばれ！
Go 2026." --digit-order-sep "　♪　" --digit-text t.txt
case_ grid_text_binary "$img" a.svg --style binary --digit-grid 24 --digit-order-text "HELLO WORLD" --digit-order-space skip
case_ file_text "$img" a.svg "${c[@]}" -n 40 --digit-order-file "$lrc"
case_ file_lossy "$img" a.svg "${c[@]}" -n 40 --digit-order-file "$bin" --digit-order-file-as lossy
case_ file_bytes "$img" a.svg "${c[@]}" -n 40 --digit-order-file "$bin" --digit-order-file-as bytes
case_ file_hex "$img" a.svg "${c[@]}" -n 40 --digit-order-file "$bin" --digit-order-file-as hex
# 動画の数字の格子（文のビット・時刻付きの歌詞）
case_ video_grid "$mov" a.svg --video v.mp4 --style binary --video-len 1 --video-size 240 --digit-text t.txt
case_ video_lrc "$mov" a.svg --video v.mp4 --style binary --video-len 2 --video-size 240 --digit-message-file "$lrc" --digit-message-offset 0.5
# 部品箱（箱 UI のメーターの数字の列: 円周率と自由・ストリーム UI）
case_ parts_pi "$img" a.svg "${c[@]}" -n 30 --digit-order pi --parts p.mp4 --parts-hype --parts-hype-meter-digits on
case_ parts_free "$img" a.svg "${c[@]}" -n 30 --parts p.mp4 --parts-hype --parts-hype-meter-digits on
case_ parts_stream "$img" a.svg "${c[@]}" -n 30 --digit-order-text がんばれ --digit-order-fill kaomoji --digit-order-fill-kaomoji-whole 3 --parts p.mp4 --parts-ui stream
# src の区切り（行・塊・画像・行の頭の記号。ストリーム UI の列の幅）
case_ unit_line "$img" a.svg "${c[@]}" -n 40 --digit-order-file "$kao" --digit-order-unit line --digit-order-fill repeat
case_ unit_word "$img" a.svg "${c[@]}" -n 40 --digit-order-text "I love you so much" --digit-order-unit word --digit-order-unit-max 3
case_ unit_image "$img" a.svg "${c[@]}" -n 40 --digit-order-file "$icons" --digit-order-unit image --digit-order-fill repeat --digit-image-simplify 0.5
case_ unit_mixed "$img" a.svg "${c[@]}" -n 40 --digit-order-file "$mix" --digit-order-unit mixed --digit-order-fill repeat
case_ unit_stream "$img" a.svg "${c[@]}" -n 30 --digit-order-file "$kao" --digit-order-unit line --digit-order-fill repeat --parts p.mp4 --parts-ui stream
# 部品箱の印とスロー（GDR-ANIM-040 の段 0）: 印の範囲を明示して、スローと印の色の計算を通す
s=(--digit-order pi -n 60 --parts p.mp4 --parts-ui stream --parts-stream-build 2 --parts-stream-hold 0 --parts-stream-fade 0 --parts-stream-end 0 --parts-stream-lead 0.2)
case_ mark_stream "$img" a.svg "${c[@]}" "${s[@]}" --parts-stream-mark 20-25
case_ mark_stream_vals "$img" a.svg "${c[@]}" "${s[@]}" --parts-stream-mark 20-25 --parts-stream-mark-step 0.1 --parts-stream-mark-ease 3 --parts-stream-mark-color 00ff00
case_ mark_stream_two "$img" a.svg "${c[@]}" "${s[@]}" --parts-stream-mark 20-25,40-42
case_ mark_stream_off "$img" a.svg "${c[@]}" "${s[@]}" --parts-stream-mark off
case_ mark_stream_auto "$img" a.svg --shape digit --digit-order pi -n 770 -s 200 --parts p.mp4 --parts-ui stream --parts-stream-build 2 --parts-stream-hold 0 --parts-stream-fade 0 --parts-stream-end 0 --parts-stream-lead 0.2
b=(--digit-order pi -n 60 --parts p.mp4 --parts-hype --parts-hype-meter-digits on)
case_ mark_box "$img" a.svg "${c[@]}" "${b[@]}" --parts-hype-meter-digits-mark 20-25
case_ mark_box_vals "$img" a.svg "${c[@]}" "${b[@]}" --parts-hype-meter-digits-mark 20-25 --parts-hype-meter-digits-mark-step 0.1 --parts-hype-meter-digits-mark-hold 0.5 --parts-hype-meter-digits-mark-scroll 0.05 --parts-hype-meter-digits-mark-color 00ff00
case_ mark_box_two "$img" a.svg "${c[@]}" "${b[@]}" --parts-hype-meter-digits-mark 20-25,40-42
case_ mark_box_meter "$img" a.svg "${c[@]}" "${b[@]}" --parts-hype-meter-digits-mark 20-25,40-42 --parts-hype-meter-digits-mark-slow meter
# 開始時の下地（GDR-FIT-025）: 色の下地・画像の下地の背景のフェード（3 つの UI・短く書いた組と、既定の 10 秒が縮む組）
case_ ground_color "$img" a.svg "${c[@]}" -n 40 --ground 102030
gs=(-n 40 -s 200 --parts p.mp4 --ground "$img")
case_ ground_stream "$img" a.svg "${gs[@]}" --parts-ui stream --parts-stream-build 2 --parts-stream-hold 0 --parts-stream-fade 0 --parts-stream-end 0 --ground-fade 1 --ground-fade-start 0.5
case_ ground_stream_default "$img" a.svg "${gs[@]}" --parts-ui stream --parts-stream-build 2 --parts-stream-hold 0 --parts-stream-fade 0 --parts-stream-end 0
case_ ground_shot "$img" a.svg "${gs[@]}" --parts-ui shot --ground-fade 1 --ground-ui-in 0.5
case_ ground_box "$img" a.svg "${gs[@]}" --ground-fade 2 --ground-fade-curve linear
# 下地を残す形（探索の始めの絵・SVG の地・余白だけ消す）
case_ ground_keep_svg "$img" a.svg "${c[@]}" -n 40 --ground "$img" --ground-fit contain
case_ ground_keep_stream "$img" a.svg "${gs[@]}" --parts-ui stream --parts-stream-build 2 --parts-stream-hold 0 --parts-stream-fade 0 --parts-stream-end 0 --ground-fade 0 --ground-margin-fade 0.3
case_ ground_keep_box "$img" a.svg "${gs[@]}" --ground-fade 0
# 字の図形でない所（GDR-DEV-007 の段 0）: エフェクト・クイズ・パレットを使う作風・動画を図形で描く・層の設定
lay=$work/layers.txt
printf 'bg n=150 depth=0.2\nfg n=80 depth=1 shape=rect\n' > "$lay"
case_ other_effect "$img" a.svg -q low -n 100 -s 200 --effect e.mp4 --effect-type snow --effect-len 10
case_ other_quiz "$img" a.svg -n 100 -s 200 --quiz q.mp4
case_ other_poster "$img" a.svg --style poster -n 200 -s 200
case_ other_video "$mov" a.svg --video v.mp4 -n 200 -s 160 --video-len 1 --video-size 240
case_ other_layers "$img" a.svg --layers "$lay" --preview p.html -s 200
# 層だけの目標の絵（GDR-LAYER-006）: 左右を返した絵を bg だけに渡す
/usr/bin/sips -f horizontal -s format png "$img" --out "$work/flip.png" > /dev/null
lay3=$work/layers3.txt
printf 'bg n=150 input=flip.png\nfg n=80 shape=rect region=fg.txt\n' > "$lay3"
echo '300 300 600 300 600 600 300 600' > "$work/fg.txt"
case_ layer_input "$img" a.svg --layers "$lay3" -s 200
# 部品箱の箱 UI の枝（GDR-DEV-011 の段 0）: 逆向き・雪崩なしとはじけない・完成形の文字・文言とクイズと題と刺激・縦長と雪崩
bx=(--style mosaic -n 300 -s 200 --parts p.mp4)
case_ box_reverse "$img" a.svg "${bx[@]}" --parts-reverse
case_ box_no_av "$img" a.svg "${bx[@]}" --no-parts-avalanche --no-parts-burst --parts-finale-text おわり
case_ box_texts "$img" a.svg "${bx[@]}" --parts-texts quiz --parts-hype --title かさね
case_ box_tall "$img" a.svg "${bx[@]}" --aspect 9:16 --parts-avalanche
# 全画面の完成形のぼかした地（box_blur）と元の解像度の写真（GDR-DEV-015 の段 0）
case_ box_quiz "$img" a.svg "${bx[@]}" --parts-quiz
# 部品が飛ぶ順（GDR-ANIM-056）: 雪崩の型・点・範囲・点の順・順位と段ごと・時間の値・逆向き・ストリーム UI・-j
case_ order_spiral "$img" a.svg "${bx[@]}" --parts-avalanche --parts-order-pattern spiral --parts-order-at 40%,50% --parts-order-turns 2
case_ order_area "$img" a.svg "${bx[@]}" --parts-avalanche --parts-order-area 50%,0%,100%,50%:ring+25%,75%,20% --parts-order-pattern cloud --parts-order-overlap 0.3
case_ order_seq "$img" a.svg "${bx[@]}" --parts-avalanche --parts-order-pattern ring,square --parts-order-at 10%,10%+90%,90% --parts-order-at-mode seq --parts-order-invert off,on
case_ order_rank "$img" a.svg "${bx[@]}" --parts-avalanche --parts-order-pattern random,tiles,scan --parts-order-spacing rank --parts-order-seed 3 --parts-avalanche-len 5 --parts-avalanche-next 0.2 --parts-avalanche-jitter 0
case_ order_rev "$img" a.svg "${bx[@]}" --parts-reverse --parts-order-pattern petal --parts-order-at 60%,40%
case_ order_rank_j1 "$img" a.svg "${bx[@]}" --parts-avalanche --parts-order-pattern random,tiles,scan --parts-order-spacing rank --parts-order-seed 3 --parts-avalanche-len 5 --parts-avalanche-next 0.2 --parts-avalanche-jitter 0 -j 1
st=(--style mosaic -n 300 -s 200 --parts p.mp4 --parts-ui stream --parts-stream-build 2 --parts-stream-hold 0 --parts-stream-fade 0 --parts-stream-end 0 --parts-stream-lead 0.2)
case_ order_stream "$img" a.svg "${st[@]}" --parts-order-pattern ring --parts-order-at 30%,40%+70%,60% --parts-order-group size
case_ order_stream_area "$img" a.svg "${st[@]}" --parts-order-area 0,0,200,200:sweep --parts-order-pattern wave
case_ order_stream_j3 "$img" a.svg "${st[@]}" --parts-order-pattern ring --parts-order-at 30%,40%+70%,60% --parts-order-group size -j 3
# コマを並列に描く（GDR-PERF-003 の段 0）: -j を変えても同じ出力か。数字の列のメーター・印・止め・流し／下地と紙吹雪／ほかの UI・カメラ・アニメ
case_ par_mark_j1 "$img" a.svg "${c[@]}" "${b[@]}" --parts-hype-meter-digits-mark 20-25 --parts-hype-meter-digits-mark-step 0.1 --parts-hype-meter-digits-mark-hold 0.5 --parts-hype-meter-digits-mark-scroll 0.05 --parts-hype-meter-digits-mark-color 00ff00 -j 1
case_ par_mark_j3 "$img" a.svg "${c[@]}" "${b[@]}" --parts-hype-meter-digits-mark 20-25 --parts-hype-meter-digits-mark-step 0.1 --parts-hype-meter-digits-mark-hold 0.5 --parts-hype-meter-digits-mark-scroll 0.05 --parts-hype-meter-digits-mark-color 00ff00 -j 3
case_ par_ground_j3 "$img" a.svg "${gs[@]}" --ground-fade 2 --ground-fade-curve linear --parts-hype -j 3
case_ par_stream_j3 "$img" a.svg "${gs[@]}" --parts-ui stream --parts-stream-build 2 --parts-stream-hold 0 --parts-stream-fade 0 --parts-stream-end 0 --ground-fade 1 --ground-fade-start 0.5 -j 3
case_ par_shot_j3 "$img" a.svg "${gs[@]}" --parts-ui shot --ground-fade 1 --ground-ui-in 0.5 -j 3
eye=$work/eye.txt
echo '300 300 600 300 600 600 300 600' > "$eye"
lay2=$work/layers2.txt
# region は層の設定のファイルからの相対で書く（層の SVG に設定の行が入るので、作業の場所の絶対パスを書かない）
printf 'bg n=150 depth=0.2\nhead n=80 region=eye.txt move=nod\n' > "$lay2"
case_ par_camera_j3 "$img" a.svg --layers "$lay" --camera c.mp4 -s 200 -j 3
case_ par_anim_j3 "$img" a.svg --layers "$lay2" --anim an.mp4 -s 200 -j 3
# 野火と黒い穴（GDR-DEV-013 の段 0）: 既定・紙と虹のパレット・2 段と重ねと最後の燃え方／golden と spiral の軌跡・2 枚の絵とまっすぐの道と筋
fx=(-q draft -n 100 -s 200 --effect e.mp4)
case_ fire_build "$img" a.svg "${fx[@]}" --effect-type wildfire --effect-len 10
case_ fire_away "$img" a.svg "${fx[@]}" --effect-type wildfire-away --effect-len 10 --effect-fire-style paper --effect-fire-palette rainbow
case_ fire_stages "$img" a.svg "${fx[@]}" --effect-type wildfire --effect-under "$img" --effect-fire-spread 4 --effect-fire-overlap 1 --effect-fire-last burn
case_ hole_away "$img" a.svg "${fx[@]}" --effect-type blackhole-away --effect-len 12 --effect-hole-trail golden
case_ hole_build "$img" a.svg "${fx[@]}" --effect-type blackhole-build --effect-len 12 --effect-hole-trail spiral
case_ hole_move "$img" a.svg "${fx[@]}" --effect-type blackhole-move --effect-hole-to "$img" --effect-hole-path straight --effect-hole-streak 0.8
# そよぐ（GDR-ANIM-047 の段 0）: 色の組 2 つ・組の範囲・近くの図形（選ぶ処理を分け合う前後で同じか）
case_ sway_groups "$img" a.svg -q low -n 400 -s 200 --effect e.mp4 --effect-type sway --effect-len 10 --effect-sway "d8665e,c85a55:tol=55:speed=0.75:region=$eye" --effect-sway 2f8597,3f95a0:tol=62:near=0.03
# エフェクトの種類と書き出しの出口（GDR-DEV-018 の段 1）: 砂・竜巻で崩れる・色の動き・選ぶ図形の確かめ・花びらの流れと枚数（長さは既定）・光る種類、野火と砂と光る種類の透明。使わない指定の知らせも出す
fxa=(-q draft -n 100 -s 200 --effect e.mov --effect-alpha --effect-len 10)
case_ fx_sand "$img" a.svg "${fx[@]}" --effect-type sand --effect-len 10 --effect-dim 0.5
case_ fx_sand_alpha "$img" a.svg "${fxa[@]}" --effect-type sand-away --effect-color ffffff --effect-at 300,200
case_ fx_fire_alpha "$img" a.svg "${fxa[@]}" --effect-type wildfire --effect-dim 0.5 --effect-fire-tint 0.5
case_ fx_tornado_away "$img" a.svg "${fx[@]}" --effect-type tornado-away --effect-len 10 --effect-wind 90 --effect-dim 0.5
case_ fx_hole_unused "$img" a.svg "${fx[@]}" --effect-type blackhole-away --effect-len 12 --effect-wind 90 --effect-amount 2
case_ fx_motion "$img" a.svg "${fx[@]}" --effect-type motion --effect-len 10 --effect-motion d8665e:tol=120:move=swing --effect-wind 90
case_ fx_pick "$img" a.svg "${fx[@]}" --effect-type motion --effect-motion d8665e:tol=120:move=spin --effect-pick p.svg
case_ fx_petals "$img" a.svg -q low -n 400 -s 200 --effect e.mp4 --effect-type petals --effect-color d8665e,c85a55,2f8597 --effect-slide 270 --effect-count 30
case_ fx_light_alpha "$img" a.svg "${fxa[@]}" --effect-type fireflies --effect-region "$eye" --effect-wind 90
# 曲: 0.5 秒ごとに低い音・中くらいの音・高い音を鳴らす 3 秒の WAV（16 bit・モノラル・8000 Hz）
python3 -I - "$work/song.wav" <<'PY'
import math, struct, sys
v = [int(12000 * math.sin(math.tau * (60, 700, 3300)[i // 4000 % 3] * (i % 4000) / 8000) * math.exp(-(i % 4000) / 8000 * 12)) for i in range(24000)]
d = struct.pack("<24000h", *v)
open(sys.argv[1], "wb").write(b"RIFF" + struct.pack("<I", 36 + len(d)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, 8000, 16000, 2, 16) + b"data" + struct.pack("<I", len(d)) + d)
PY
# 投げる動画（GDR-ANIM-059・GDR-FIT-029）: 既定（下へ）・右と左と色の持ち方・楕円と止まった絵から・表示位置と画面の比・-j
# 画面と破片の大きさは書く（既定の 4K だと、圧縮しない動画が GB の単位になる）
sz=(--toss-long 240 --toss-size 1 --toss-clear 0)
to=(-q draft -n 900 -s 120 --toss t.mp4 --toss-sec 0.5 --toss-hold 0.1 "${sz[@]}")
case_ toss "$img" a.svg "${to[@]}" --toss-to "$work/flip.png"
case_ toss_j1 "$img" a.svg "${to[@]}" --toss-to "$work/flip.png" -j 1
case_ toss_way "$img" a.svg "${to[@]}" --toss-to "$work/flip.png,$img,$work/flip.png" --toss-dir right,left --toss-side two
case_ toss_rest "$img" a.svg "${to[@]}" --toss-to "$work/flip.png,$img" --toss-start rest --toss-side one --toss-flip 2 --shape ellipse --toss-dir up
case_ toss_video "$mov" a.svg "${to[@]}" --toss-to "$img,$mov" --toss-video-start 0,0,1 --toss-video-from land,land,fly
case_ toss_video_j1 "$mov" a.svg "${to[@]}" --toss-to "$img,$mov" --toss-video-start 0,0,1 --toss-video-from land,land,fly -j 1
case_ toss_video_loop "$img" a.svg -q draft -n 900 -s 120 "${sz[@]}" --toss t.mp4 --toss-sec 0.5 --toss-to "$mov" --toss-start rest --toss-video-end loop --toss-video-max 1.5
case_ toss_long "$img" a.svg -q draft -n 900 -s 120 --toss t.mp4 --toss-sec 0.5 --toss-hold 0.1 --toss-size 1 --toss-clear 0 --toss-to "$work/flip.png" --toss-long 640
case_ toss_audio_off "$mov" a.svg "${to[@]}" --toss-to "$img" --toss-video-audio none
# 着地したら元の絵・動画に澄む（GDR-ANIM-062）
cl=(-q draft -n 900 -s 120 --toss t.mp4 --toss-sec 0.3 --toss-hold 1 --toss-long 240)
case_ toss_clear "$mov" a.svg "${cl[@]}" --toss-to "$img,$mov" --toss-start rest --toss-video-end stop,stop,loop
case_ toss_clear_j1 "$mov" a.svg "${cl[@]}" --toss-to "$img,$mov" --toss-start rest --toss-video-end stop,stop,loop -j 1
case_ toss_at "$img" a.svg "${to[@]}" --toss-to "$work/flip.png,$img" --toss-at 0,0/100,100/50,50 --toss-screen 2,1 --aspect 16:9 --toss-back 203040
# 息をする静止画（GDR-ANIM-054）: 既定の作り・全部を替える・色を絵から選ぶ・範囲・画面の比・-j
br=(-q draft -n 400 -s 160 --breathe b.mp4 --breathe-count 3 --breathe-len 1)
case_ breathe "$img" a.svg "${br[@]}"
case_ breathe_j1 "$img" a.svg "${br[@]}" -j 1
case_ breathe_keep0 "$img" a.svg "${br[@]}" --breathe-keep 0 --breathe-rate 12 --style poster
case_ breathe_region "$img" a.svg "${br[@]}" --region "$work/fg.txt" --aspect 1:1 --colors 5
# 彫刻（GDR-ANIM-052）: 楕円・三角形と長方形で真裏で終わる形・画面の比と左回り・-j
ob=(-q draft -n 400 -s 160 --orbit o.mp4 --orbit-to "$work/flip.png" --orbit-hold 0.2 --orbit-turn 1)
case_ orbit "$img" a.svg "${ob[@]}"
case_ orbit_j1 "$img" a.svg "${ob[@]}" -j 1
case_ orbit_once "$img" a.svg "${ob[@]}" --shape triangle --orbit-to-shape rect --orbit-to-n 60 --orbit-way once --colors 5
case_ orbit_tall "$img" a.svg "${ob[@]}" --aspect 9:16 --orbit-dir left --orbit-back 203040 --orbit-big 1
# 部品の形（GDR-ANIM-055）
case_ orbit_shard "$img" a.svg "${ob[@]}" --orbit-piece shard
case_ orbit_shard_j1 "$img" a.svg "${ob[@]}" --orbit-piece shard -j 1
case_ orbit_needle "$img" a.svg "${ob[@]}" --shape triangle --orbit-to-shape rect --orbit-piece needle --orbit-flip 0,115,40 --orbit-piece-change 30,50,28
case_ orbit_diamond "$img" a.svg "${ob[@]}" --aspect 9:16 --orbit-piece diamond --orbit-piece-sharp 2 --orbit-piece-size 1.5 --orbit-piece-max 0.05
# 曲が描く絵（GDR-ANIM-053）: 図形・コマ（音は .raw.mov に入らない）・静かな帯と範囲と下地・一様に置く形・-j
sg=(-q draft -n 400 -s 160 --song s.mp4 --song-music "$work/song.wav")
case_ song "$img" a.svg "${sg[@]}"
case_ song_j1 "$img" a.svg "${sg[@]}" -j 1
case_ song_part "$img" a.svg "${sg[@]}" --song-start 1 --song-len 1.5 --song-split 50,60 --song-tail 0 --region "$work/fg.txt" --ground "$img" --shape triangle --aspect 1:1
case_ song_flat "$img" a.svg "${sg[@]}" --song-onset 1 --song-calm 0
# 制作の過程の当て直し（GDR-IO-028）: 透明付きの .mov・地を fade・紙の色。sway・motion の透明付き（GDR-ANIM-057）
mv=(-n 200 -s 160 --movie-paint 1 --movie-hold 0.2)
case_ movie_mov "$img" a.svg "${mv[@]}" --region "$work/fg.txt" --movie m.mov --movie-base fade
case_ movie_fade "$img" a.svg "${mv[@]}" --movie m.mp4 --movie-base fade --movie-paper 203040 --movie-pow 2
case_ sway_alpha "$img" a.svg -q draft -n 150 -s 160 --region "$work/fg.txt" --effect e.mov --effect-alpha --effect-type sway --effect-sway d8665e:tol=120 --effect-len 10
# 層を順に描く動画と層の演出（GDR-ANIM-058）: 降る・sway／motion・光る（全部の後）と透明付き・-j
lay4=$work/layers4.txt
printf 'bg n=120 paint=1 effect=snow\nfg n=60 region=fg.txt paint=1 effect=sway effect-sway=d8665e:tol=120 effect-fade=0.3\n' > "$lay4"
lay5=$work/layers5.txt
printf 'bg n=120 paint=1 effect=motion effect-motion=d8665e:tol=120:move=pulse:sec=0.5\nfg n=60 region=fg.txt effect=fireflies effect-start=end\n' > "$lay5"
fl=(-s 160 --movie-hold 0.5 --movie-gap 0.2)
case_ film "$img" a.svg --layers "$lay4" "${fl[@]}" --movie m.mp4
case_ film_j3 "$img" a.svg --layers "$lay4" "${fl[@]}" --movie m.mp4 -j 3
case_ film_mov "$img" a.svg --layers "$lay5" "${fl[@]}" --movie m.mov --movie-paint 1 --movie-base flat
wait
cat "$part"/* > "$sums"
# 読み戻し
"$k" "$img" "$work/m.svg" --style binary --digit-grid 24 --digit-message かさね > /dev/null 2>&1
echo "read_back $("$k" --digit-read "$work/m.svg" 2>&1 | shasum -a 256 | cut -d' ' -f1)" >> "$sums"
# 誤りの文（全文で）
printf 'bg effect-amount=2\n' > "$work/bad1.txt"
printf 'bg effect=ripple\n' > "$work/bad2.txt"
printf 'bg effect=snow effect-color=ffffff\n' > "$work/bad3.txt"
while IFS= read -r line; do
  [ -z "$line" ] && continue
  msg=$(eval "\"$k\" \"$img\" \"$work/e.svg\" $line" 2>&1 | head -1 | sed "s|$work/||g")
  echo "err [$line] $msg" >> "$sums"
done <<'EOF'
--shape digit --digit-chars ／＼ --digit-order pi
--shape digit --digit-chars ／＼ --digit-set 01
--shape digit --digit-grid 24 --digit-order random
--shape digit --digit-order-text a --digit-order-file l.txt
--shape digit --digit-order-text がんばれ --digit-order free
--shape digit --digit-order-text がんばれ --digit-grid 24 --digit-grid-pick ink
--shape digit --digit-order-text がんばれ --digit-order-text-at tail --digit-order-fill repeat
--style aa --digit-order-text がんばれ
--shape digit --digit-order-text がんばれ --digit-order-file-as hex
--shape digit --digit-order-text がんばれ --digit-order-fill digit
--shape digit --digit-order-text がんばれ --digit-order-fill-kaomoji '(・∀・)'
--shape digit --digit-order pi --digit-order-fill ellipse
--shape digit --digit-text がんばれ
--shape digit --digit-set 01 --digit-order 012
--style binary --digit-tilt 0
--shape digit --digit-message a --digit-order pi
--shape digit --digit-chars ab -n 1500 --parts p.mp4 --parts-hype --parts-hype-meter-digits on
--breathe-count 4
--breathe b.mp4 --movie m.mp4
--breathe b.mp4 --shape digit
--breathe b.mp4 --breathe-count 2.5
--toss t.mp4
--toss t.mp4 --toss-to x.png --style brush
--toss t.mp4 --toss-to x.png -k 3
--toss t.mp4 --toss-to x.png --shape triangle
--toss t.mp4 --toss-to x.png --toss-flip 1.5
--toss t.mp4 --toss-to x.png --toss-dir right,left
--toss t.mp4 --toss-to x.png --toss-at 0,0 --toss-dir left
--toss t.mp4 --toss-to x.png, --toss-dir left
--toss-arc 1
--toss t.mp4 --toss-to x.png --toss-video-end loop
--toss t.mp4 --toss-to x.mp4 --toss-side two
--toss t.mp4 --toss-to x.mp4 --toss-hold 2 --toss-video-max 9
--toss t.mp4 --toss-to x.mp4 --toss-video-volume 0.5
--toss t.mp4 --toss-to x.mp4 --toss-video-audio on --toss-video-audio-fade-in 1,2,3
--toss t.mp4 --toss-to x.png --toss-video-audio on
--toss t.mp4 --toss-to x.png --toss-long 5000
--orbit o.mp4
--orbit o.mp4 --orbit-to x.png --region r.txt
--orbit o.mp4 --orbit-to x.png --orbit-camera 1
--orbit o.mp4 --orbit-to x.png --orbit-flip 25,150,40
--orbit-piece needle
--orbit o.mp4 --orbit-to x.png --orbit-piece-sharp 5
--orbit o.mp4 --orbit-to x.png --orbit-piece needle --orbit-piece-rough 0.5
--orbit o.mp4 --orbit-to x.png --orbit-piece needle --orbit-piece-change 3,70,28
-n 300 --parts p.mp4 --parts-order-pattern ring
-n 300 --parts p.mp4 --parts-ui stream --parts-avalanche-len 9
-n 300 --parts p.mp4 --parts-avalanche --parts-order-turns 4
-n 300 --parts p.mp4 --parts-avalanche --parts-order-at 1,2+3,4 --parts-order-at-mode seq --parts-order-area 0,0,5,5
-n 300 --parts p.mp4 --parts-avalanche --parts-order-area 5000,5000,6000,6000
--shape digit --digit-order pi -n 300 --parts p.mp4 --parts-ui stream --parts-order-pattern ring
-n 300 --parts p.mp4 --parts-ui stream --parts-order-pattern ring,spiral
--song s.mp4
--song s.mp4 --song-music /dev/null
--song s.mp4 --song-music "$work/song.wav" --song-start 5
--song s.mp4 --song-music "$work/song.wav" --song-start 1 --song-len 5
--movie m.mov --movie-paper ffffff
--movie m.mp4 --movie-gap 1
--movie-paint 3
--movie m.mov --ground "$img"
--effect e.mov --effect-alpha --effect-type ripple
--layers "$work/bad1.txt"
--layers "$work/bad2.txt"
--layers "$work/bad3.txt"
EOF

mkdir -p "$base"
case $mode in
  save)
    cp "$sums" "$base/sums.txt"
    echo "基準を取りました: $base/sums.txt（$(wc -l < "$sums" | tr -d ' ') 行）"
    ;;
  check)
    if [ ! -f "$base/sums.txt" ]; then
      echo "基準がありません: $base/sums.txt（整理の前のコミットで scripts/golden.sh save を）"; exit 2
    fi
    if diff "$base/sums.txt" "$sums" > "$work/diff.txt"; then
      echo "同じです（$(wc -l < "$sums" | tr -d ' ') 行）"
    else
      # 組の名前（1 つ目の欄の / の前・err の行は全体）で、基準に無い組・今は無い組・値が違う組に分ける
      key() { awk '{ k = $1; sub(/\/.*/, "", k); print k }' "$1" | sort -u; }
      key "$base/sums.txt" > "$work/kb"; key "$sums" > "$work/kn"
      new=$(comm -13 "$work/kb" "$work/kn" | wc -l | tr -d ' '); gone=$(comm -23 "$work/kb" "$work/kn" | wc -l | tr -d ' ')
      echo "違いがあります（基準 $base: $(wc -l < "$base/sums.txt" | tr -d ' ') 行・今: $(wc -l < "$sums" | tr -d ' ') 行）:"
      cat "$work/diff.txt"
      if [ "$new" != 0 ] || [ "$gone" != 0 ]; then
        echo "基準に無い組 ${new}・今は無い組 ${gone}。組を足した（消した）後なら、整理の前のコミットで save し直してから比べる"
      fi
      exit 1
    fi
    ;;
  *) echo "save か check"; exit 2 ;;
esac
