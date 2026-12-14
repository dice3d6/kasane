# 数字・文字の図形

日本語 | [English](glyphs.en.md)

[README に戻る](../README.md)


0〜9 の数字の形（フォントの字形）を、位置・大きさ・向き・色を探して重ねます（macOS・iOS だけ）。`--digit-order pi` で、置く順を円周率 3, 1, 4, 1, 5, 9, … にできます。

```sh
kasane in.png out.svg --shape digit --digit-order pi --digit-tilt 30 -a 1 -n 2500 --digit-min 5
```

| オプション | 範囲 | 既定 | 意味 |
|---|---|---|---|
| `--digit-order` | `free`・`pi`・`random`・数字の列 | `free` | 置く順の数字の縛り（`free` は数字も探す。`random` は置いてよい字から乱数で並びを作る（`--seed` で決まる）。数字の列はそれを繰り返す。`free` 以外は 1 ラウンドに 1 枚だけ探すので遅くなる） |
| `--digit-font` | PostScript 名 | `HiraginoSans-W8` | 字形を取るフォント |
| `--digit-min` | 0.5〜100 | 4 | 字の高さの半分の下限（評価の画素）。上げると数字が読みやすい |
| `--digit-curve` | 1〜32 | 6 | 字の曲線を折れ線に分ける数 |
| `--digit-tilt` | 0〜180 度 | 180 | 字を傾けてよい幅（±。180 で自由。6 と 9 を見分けたいなら 30 など） |

- 既定（半透明・45000 枚）では元の絵に近くなりますが、数字が重なって読めません。数字を見せたいときは `-a 1`（不透明）・`-n 1500〜3000`・`--digit-min 5〜7` にします
- SVG は字形を `<defs>` に 1 回だけ書き、`<use>` で置きます
- 部品箱の動画（`--parts`）でも数字の形で飛びます。メーター（`--parts-hype`）は割合と数の文字の代わりに、着いた数だけ数字を右から詰めて並べ、あふれたら左から消えます（`--digit-order pi` なら 3.14159…。`--parts-hype-meter-digits off` で割合と数の文字）。円周率ではファインマン・ポイント（小数 762〜767 桁の 999999）が赤で、そこだけ動画全体をスローにして 1 桁ずつ出し、1 秒止め、左の端で切れるまでゆっくり流します（これは円周率の既定の台本 `pi-feynman`。どこを強調するかは演出の台本で好きに書けます。下の「演出の台本」。値は `--parts-hype-meter-digits-mark`・`-mark-color`・`-mark-step`・`-mark-hold`・`-mark-scroll`。`--parts-hype-meter-digits-mark-slow meter` なら動画は遅くせずメーターの列だけ遅らせ、後で `--parts-hype-meter-digits-catch` の速さで追いつく）
- 箱を使わないストリーム UI（`--parts-ui stream`）では、数字の列が右から流れ、左の端で数字の図形に変わってはまります（部品箱の動画の節）

## 演出の台本（`--parts-script`）・数字の列のファイル

部品箱の動画（箱 UI のメーター・ストリーム UI）の演出を、src（置く字の列の源）の中身に結び付けた台本のテキストで書けます。kasane は src が円周率か e か歌詞かを知らず、台本は列の中身と番号だけを見ます。円周率のファインマン・ポイントも、組み込みの台本 `pi-feynman`（`find=999999 color=auto slow=auto hold=auto ease=auto scroll=auto`）の 1 行です。

```text
# e.script（1 行 = どこで + 何を。語の頭の # から行末はコメント）
find=999      color=ffd60a slow=0.4 ease=6   # 列の中の 999（当たった所全部）を黄色にしてスロー
find=777      color=34c759 slow=0.3
n=101-110     color=#ff2d55                 # 101〜110 番目の図形（色だけ）
every=100     color=ffffff                  # 100 番目ごと
```

```sh
scripts/digits.sh e 2600 > e.txt     # e の桁を src のファイルに（pi・e・phi・sqrt2・ln2）
kasane in.png out.svg --shape digit -a 1 -n 600 --digit-min 5 --digit-tilt 30 \
  --digit-order-file e.txt --digit-order-file-as digits --digit-order-point on \
  --parts out.mp4 --parts-ui stream --parts-script e.script
```

| どこで | 意味 |
|---|---|
| `find=値` | 列の要素（1 字・丸ごとの顔文字）のラベルをつないだ中を左から重ならないように探し、要素の境目にそろう当たり全部。並びが `free` のときは使えません |
| `n=a-b`・`n=a`・`n=a-` | 列の番号（置いた順の図形の番号。1 始まり・両端を含む。`a-` は最後まで） |
| `every=k` | k 番目ごと |

| 何を | 意味 | 効く UI |
|---|---|---|
| `color=rrggbb\|auto` | 字の色 | ストリーム・箱（メーター） |
| `slow=秒\|auto` | 1 字を出す間をこの秒にする（遅くするだけ） | ストリーム・箱 |
| `hold=秒\|auto` | 出そろったら止める長さ | 箱 |
| `ease=字の数\|auto` | スローへ入る・抜ける字の数 | ストリーム |
| `scroll=秒\|auto` | 止めた後、流し去る 1 字の間 | 箱 |

- `auto` は、その UI の印のオプションの値（ストリーム UI は `--parts-stream-mark-color`・`-mark-step`・`-mark-ease`、箱 UI は `--parts-hype-meter-digits-mark-color`・`-mark-step`・`-mark-hold`・`-mark-scroll`）。書かなかったキーは、その効果なし。その UI に無い効果は、`auto` なら黙って、数を書けば知らせて読み飛ばします
- 同じ字に効く値は、キーごとに後の行が勝ちます
- `--parts-script` は何回でも書け、書いた順に行をつなぎます。組み込みの名前（`pi-feynman`）・`none`（台本なし）・ファイルのパスの順に解きます（同じ名前のファイルは `./none`）
- `--parts-script` を書かず、印のオプションが `auto` なら、src の既定の台本を読みます（今は円周率 → `pi-feynman` だけ）。印のオプションに範囲を書くと、それが台本の行の近道になります（1 つ目の範囲は色と時間の効果、2 つ目からは色だけ）。`off` で印なし。印のオプションの番号は小数の桁（ファインマン・ポイントは 762-767）、台本の `n=` は列の番号（763-768）です
- `t=`・`cue=`・`speed`・`zoom`・`shake`・`flash`・`text`・`se` は使えません（先の版のために取ってあります）
- 数字の列のファイル: `--digit-order-file 名前.txt --digit-order-file-as digits` で、0〜9 と空白だけのファイルを数字の列（`--digit-order` の数字の列と同じ。箱 UI のメーターも使える）として読みます。`scripts/digits.sh 名前 桁の数` は、`bc` で無理数の桁を求めて数字だけを書き出します（多めに求めて切る。頭の 0 は落とす）
- `--digit-order-point auto|on|off`: メーター・流れる列で頭の字の後に小数点を書くか（`auto` は `--digit-order pi` のときだけ on）。`on` なら e も `2.718…` と流れます
- `--layers`・`--morph`・`--effect`・縁の線や格子の作風（`stainedglass`・`pixelart`）とは一緒に使えません

## 好きな字・文で描く（文字の図形・`--digit-order-text`）

数字の代わりに好きな字を、円周率と同じく探して重ねられます（文字の図形）。`--digit-chars` で字の組を決め、`--digit-order random` で乱数の順に置きます。`--digit-order-text`・`--digit-order-file` では、文（応援メッセージ・歌詞など）の字の順に置きます（文の順。字の組は文から取ります）。文が図形の数より短ければ、残りは図形で補います（`--digit-order-fill`）。ファイルはどの形式でも字として読めます（`--digit-order-file-as`。絵や実行ファイルを `bytes` で読むと「バイナリっぽい」字の列になります）。

```sh
kasane in.png out.svg --shape digit --digit-chars "ニサ京エカ水日月空鳥心東森" --digit-order random -n 1500 --parts out.mp4 --parts-ui stream
kasane in.png out.svg --shape digit --digit-order-text "がんばれ！いつも応援してるよ。" -n 1500 --parts out.mp4 --parts-ui stream
kasane in.png out.svg --shape digit --digit-order-file lyrics.lrc -n 3000 --digit-tilt 30 --digit-min 8
kasane in.png out.svg --shape digit --digit-order-file photo.jpg --digit-order-file-as bytes -n 1500   # 絵のファイルのバイトを字に
kasane in.png out.svg --shape digit --digit-order-text "がんばれ！" --digit-order-fill ellipse,rect,triangle -n 1500
kasane in.png out.svg --shape digit --digit-order-text "がんばれ！" --digit-order-fill kaomoji -n 1500 --parts out.mp4 --parts-ui stream
```

| オプション | 範囲 | 既定 | 意味 |
|---|---|---|---|
| `--digit-order-text` | 文 | 空（使わない） | この文の字の順に置く。空白・改行は飛ばす |
| `--digit-order-file` | ファイル | 空（使わない） | 文の順の文のファイル（どの形式でも。読み方は下） |
| `--digit-order-file-as` | `text`・`lossy`・`bytes`・`hex` | `text` | `text` は UTF-8 の文として丸ごと読む（読めなければ誤り。時刻付きの歌詞 LRC なら、時刻の印のない行を読まず、行を時刻の順に並べ、行の中の時刻 `<分:秒.xx>` を外す）。`lossy` は UTF-8 で読めないバイトを飛ばす。`bytes` は 1 バイトを 1 字（Windows-1252。PNG の頭は `‰PNG`）。`hex` は 1 バイトを 16 進の 2 字（`89504E47…`）。`lossy`・`bytes`・`hex` は置ける字が図形の数に届くまでしか読まない |
| `--digit-order-file-max` | 1〜4096 MiB | 16 | ファイルを読む上限（`lossy`・`bytes`・`hex` はここで止め、`text` は超えたら誤り） |
| `--digit-order-fill` | `--shape` と同じ書き方・`repeat`・`kaomoji` | `ellipse` | 文が図形の数より短いとき、残りを補う図形。`ellipse,rect,triangle` のように並べると図形ごとに乱数で選ぶ。`repeat` は文を頭から繰り返す。`kaomoji` は顔文字で補う（下） |
| `--digit-order-fill-kaomoji` | 顔文字を空白で区切る | 空（組み込みの 20 個） | 顔文字で補うときの一覧。空白を含む顔文字は書けない |
| `--digit-order-fill-kaomoji-whole` | 0 以上 | 40 | 顔文字で補う頭の何枚を、顔文字を丸ごと 1 枚の図形にするか（大きな図形）。その後は顔文字の字を 1 字ずつ置く |

- 字は字の枠の位置のまま置きます（ストリーム UI の帯で文として読めます）。全角と半角が混ざっていてもかまいません
- 文は置ける字が図形の数になった所で切ります。フォントにない字（絵文字など）・輪郭のない字は飛ばし、種類と数を知らせます。文の字が 255 種を超えたら、256 種目の字の手前で切ります。`--digit-chars` は 64 字までです
- 図形で補うとき、文の字は最初の大きな図形として置かれ、後の図形の下になるので、できあがりの絵ではほとんど見えません。部品箱の動画では帯と飛ぶ途中で字が見えます。字の間は 1 ラウンドに 1 枚ずつ、補う図形は `--batch` の数ずつ探します。できあがりの絵で文を読ませるなら、文のブロック（`--digit-order-text-at block`。下の節）を使います
- 顔文字で補うとき、顔文字は一覧から乱数（`--seed` で決まる）で選びます。フォントで置けない字を含む顔文字は外します。丸ごとの顔文字は横長なので、大きさは横幅で 1 字と釣り合うように探し、ストリーム UI の帯でも横に長く流れます。カラーの絵文字（😀 など）はフォントに輪郭がないので使えません
- SVG から置いた字の順は読み戻せます（`hex` ならファイルの頭のバイトそのもの）。秘密の入ったファイルは渡さないでください
- 字は探して大きさが決まるので、頭の字は画面いっぱいの大きさで、向きも自由です。読ませたいときは `--digit-tilt 30`・`--digit-min` を上げます。ストリーム UI の帯の字は置くときの色と向きのまま流れます（白いまっすぐな文字にするなら `--parts-stream-look text`）
- 文の順は `--digit-order`・`--digit-set`・`--digit-chars`・文を埋める（`--digit-message`）と、`random`・文の順は `--video` とは一緒に使えません。`random` は格子では使えません。部品箱のメーターに字は並べません。`--digit-grid` と一緒なら、文で格子を埋めます（下の「文で格子を埋める」）
- SVG には文そのものは書かず、字の数だけを書きます（作り直すには文のファイルが要ります）

## 文の字を置く時・文のブロック（`--digit-order-text-at`）

文の字を、補う図形（`--digit-order-fill` が図形のとき）のどこで置くかを選べます。`tail`・`spread` は部品箱の動画で「絵ができてから文が飛んで来る」「途中に文が混ざる」並びにします。探して置くので、できあがりの絵では字が下の絵の色に合い、溶け込みます。`block`（文のブロック）は、絵を描いた後に、文の字を探さずに枠の中へ読む順に並べ、下の絵との明暗の差を付けて置きます。できあがりの絵で文が読めます。

```sh
kasane in.png out.svg --shape digit --digit-order-text "がんばれ！" -n 1500 --digit-order-text-at tail --digit-order-text-min 14 --digit-order-text-max 20 --digit-order-text-tilt 15
kasane in.png out.svg --shape digit --digit-order-file msg.txt -n 1500 --digit-order-text-at block
kasane in.png out.svg --shape digit --digit-order-text "がんばれ！" -n 1500 --digit-order-text-at block --digit-order-text-box 0.1,0.05,0.9,0.3 --digit-order-text-color ffffff -a 1
```

| オプション | 範囲 | 既定 | 意味 |
|---|---|---|---|
| `--digit-order-text-at` | `head`・`tail`・`spread`・`block` | `head` | 文の字を置く時。`head` は頭から（今まで）・`tail` は補う図形の後の最後のラウンドで・`spread` は補う図形の間に等しく散らす・`block` は補う図形の後に枠の中へ並べる |
| `--digit-order-text-force` | `auto`・`on`・`off` | `auto` | 文の字を、差が増えても置くか（`auto` は `tail`・`spread` で on・`head` で off）。off の `tail`・`spread` は、番のラウンドで置けない字を落として数を知らせます |
| `--digit-order-text-min` | 0.5〜100 | `--digit-min` と同じ | 文の字の高さの半分の下限（評価の画素）。`tail`・`spread` の字の大きさはほぼこれで決まります |
| `--digit-order-text-max` | 0.5〜1000 | 上限なし | 文の字の高さの半分の上限（頭の字が画面いっぱいになるのを止める） |
| `--digit-order-text-tilt` | 0〜180 | `--digit-tilt` と同じ | 文の字を傾けてよい幅（±度。`block` では使えません） |

文のブロック（`block`）だけのオプション:

| オプション | 範囲 | 既定 | 意味 |
|---|---|---|---|
| `--digit-order-text-box` | 0〜1 を 4 つ | `0.05,0.7,0.95,0.95` | 枠（絵の幅・高さに対する割合で 左,上,右,下） |
| `--digit-order-text-size` | 0.5〜1000 | 枠に入るいちばん大きい | 字の高さの半分（評価の画素。`-min`・`-max` とは一緒に使えません。付けなければ `-min`〜`-max` の中で全部の字が入るいちばん大きい大きさ） |
| `--digit-order-text-align` | `left`・`center`・`right` | `center` | 行の中の揃え |
| `--digit-order-text-valign` | `top`・`middle`・`bottom` | `middle` | 行のかたまりの縦の揃え |
| `--digit-order-text-gap` | 0〜2 | 0.05 | 字の間（字の高さに対する割合） |
| `--digit-order-text-leading` | 0〜3 | 0.25 | 行の間（字の高さに対する割合） |
| `--digit-order-text-break` | `keep`・`flow` | `keep` | src の改行で行を改めるか（`flow` は空白 1 つと同じ） |
| `--digit-order-text-color` | `contrast`・`fit`・`rrggbb` | `contrast` | 字の色。`contrast` は下の絵との明暗の差を付ける・`fit` は絵に合わせる・`rrggbb` はその色 |
| `--digit-order-text-contrast` | 0〜1 | 0.6 | `contrast` で、見える色を明暗の反対へ寄せる割合 |
| `--digit-order-text-pivot` | 0〜255 | 128 | `contrast` で、明るい・暗いを分ける明るさ（0.299R + 0.587G + 0.114B） |
| `--digit-order-space` | `auto`・`skip`・`keep` | `auto` | src の空白・改行（`auto` はブロックと格子で `keep`）。`keep` は空白の続き 1 つを空白 1 つ分あける・`skip` は詰める |

- `tail`・`spread`・`block` は、`--digit-order-fill` が図形のときだけ使えます（`repeat`・`kaomoji` は誤り）。文の字の番はラウンドの番号で決まり、補う図形が重なりで捨てられても番は遅れません。止めどころで早く止まるときも、残りの文の字は置きます
- 文の字は、描いてよい画素（透明な所・`--region` の外でない所）に掛かる所にだけ置きます
- `contrast` は、字が覆う所の今の絵の平均の明るさで向きを決め、見える色を `-contrast` の割合だけ暗く（明るい所）・明るく（暗い所）します。字は不透明度 `-a` で重なるので、書く色はその分だけ強めます（`-a` より大きい割合は黒・白で頭打ち）。字ごとに向きを決めるので、明るさが `-pivot` の近くでは隣の字と向きが入れ替わることがあります。はっきりさせたいときは `-a 1` か `rrggbb` の色を使います
- `block` は `--digit-order-unit char` と `--digit-order-file-as text`・`lossy` のときだけです。行は 1 字ずつ折り返し（語の境は見ません）、行の頭の空白は置きません。枠に入らない字・枠の幅より広い字から後は置かずに知らせます。置く字が図形の数以上なら誤りです（絵を描く図形がなくなる）
- 部品箱の動画のストリーム UI（`--parts-ui stream`）と撃ち込む UI は置いた順に運ぶので、`tail`・`block` は絵ができた後に文の字が飛んで来ます（`block` はブロックの位置へはまる）。箱 UI は図形を大きさで箱に分けて運ぶので、文の字は大きさの近い図形と同じ箱で運ばれ、絵ができる前に現れることがあります。台本の `find=` は置いた順の字に当たります
- SVG の metadata には、付けたオプションの値を書きます

## 行・塊・画像を 1 つの部品にする（`--digit-order-unit`）

文の順の src を、何を 1 つの部品にするかで区切れます。顔文字を 1 行に 1 つ書けば、顔文字が丸ごと 1 つの図形になります。行のパスの画像の形（シルエット）も部品にできます。

```sh
# 1 行 = 1 部品（顔文字・I love you は丸ごと 1 つの図形。空白は空く）
kasane in.png out.svg --shape digit --digit-order-file kao.txt --digit-order-unit line --digit-order-fill repeat -n 1500
# 画像の形を部品に（1 行に 1 つのパス。src のファイルからの相対）
kasane in.png out.svg --shape digit --digit-order-file icons.txt --digit-order-unit image --digit-order-fill repeat -n 1500
# 行の頭の記号で行ごとに選ぶ（記号なし 1 字ずつ・= 丸ごと・@ 画像・\ 次の字を記号として読まない）
kasane in.png out.svg --shape digit --digit-order-file mix.txt --digit-order-unit mixed --digit-order-fill repeat -n 1500 --parts out.mp4 --parts-ui stream
```

`mix.txt` の例（zsh では語の頭の `=` が展開されるので、`--digit-order-text` に直に書くときは引用符で囲みます）:

```text
きみに届け
=(・∀・)
@icons/heart.png
\=は等号
```

| オプション | 範囲 | 既定 | 意味 |
|---|---|---|---|
| `--digit-order-unit` | `char`・`line`・`word`・`image`・`mixed` | `char` | `char` は 1 字ずつ（既定）。`line` は 1 行（頭と終わりの空白を除く）を丸ごと 1 つの字形に。`word` は空白で区切った塊を丸ごと。`image` は 1 行が 1 つの画像のパス。`mixed` は行の頭の記号で選ぶ |
| `--digit-order-unit-max` | 1〜64 | 16 | 1 つの塊の置く字の数の上限（空白は数えない。超える塊は頭から切って知らせる。`line`・`word`・`mixed`） |
| `--digit-order-prefix-whole`・`-image`・`-escape` | 1 字 | `=`・`@`・`\` | `mixed` の行の頭の記号。`\` は次の字が記号の字のときだけ消える（`\(^o^)/` はそのまま） |
| `--digit-image-threshold` | 0〜1 | 0.5 | 画像の形の閾値。透明のある画像は不透明度がこれ以上の所、ない画像は明るさがこれより暗い所が形 |
| `--digit-image-invert` | `off`・`on` | `off` | 形を閾値の反対側にする |
| `--digit-image-size` | 16〜1024 | 128 | 形を作る大きさ（長い辺の画素。小さい画像は広げない） |
| `--digit-image-simplify` | 0〜8 | 1 | 輪郭の間引き（画素） |

- 1 字の字・塊・画像は、src に初めて出た順に 1 つの表に並びます（255 種まで。超えたら 256 種目の部品の手前で切ります）。同じ塊・同じ画像は何度出ても 1 種です
- 塊は字を送り幅どおり横に並べた形で、横長なので大きさは横幅で釣り合うように探します。画像の形は外接の箱の高さを字の枠の高さにそろえます
- 画像は BMP・PNG・JPEG など OS が読める形式です（Apple の OS だけ）。形は 1 色で塗り、画像の色は使いません。読めない画像・形が空の画像は行の番号付きの誤りです
- `char` でないときは `--digit-order-file-as text` だけで、`--digit-order-fill kaomoji` は使えません。`image` はフォントを使わないので `--digit-font`・`--digit-curve` は付けられません
- 台本（`--parts-script`）の `find=` は、塊なら置いた字の並び（空白を除く。`find=Iloveyou`）、画像なら書いたパス（`find=icons/heart.png`）に当たります
- SVG には部品の数（`digit-order-text=Nparts`）と区切りの設定だけを書き、文・画像のパスは書きません
- `examples/icons/`（`flower.png`・`heart.png`・`ring.png`）は、この README のために描いた白黒のアイコンです

## 数字の格子・0/1 の画面（`--digit-grid`・`--style binary`）

数字を升目に並べ、1 マスに 1 字を置きます（探しません）。字の色は絵に合わせ、どの字を置くかは選び方で決めます。`--style binary` は 0 と 1 だけの「ビットの画面」の組です（黒地・96 列）。近くで見ると 0 と 1 の並び、離れると絵になります。

```sh
kasane in.jpg out.svg --style binary
kasane in.jpg out.svg --style binary --digit-grid 48 --digit-grid-pick ordered
kasane in.jpg out.svg --shape digit --digit-grid 64 --digit-order pi -a 1 -s 1200   # 円周率が左上から並ぶ
```

| オプション | 範囲 | 既定 | 意味 |
|---|---|---|---|
| `--digit-set` | 0〜9 の字 | `0123456789` | 置いてよい数字（自由に探すときもこの中から） |
| `--digit-grid` | 0・2〜512 | 0 | 数字の格子の列の数（0 は使わない） |
| `--digit-grid-gap` | 0〜2 | 0.15 | 字の間（字の箱に対する割合） |
| `--digit-grid-pick` | `auto`・`diffuse`・`ordered`・`ink`・`delta` | `auto` | 字の選び方。地との差が大きいマスほど墨の多い字（0 は 1 より墨が多い）。`diffuse` は誤差拡散のディザ（0 と 1 が混ざる）・`ordered` は表のディザ（規則的な模様・動画で入れ替わりにくい）・`ink` は等分の段（字のかたまり）・`delta` はいちばん合う字（色が自由だと墨の多い字に片寄る。`--palette` で色を絞るとき向け）。`auto` は 1 枚の絵で `diffuse`・`--video` で `ordered` |
| `--digit-grid-norm` | `rank`・`abs` | `rank` | 地との差の揃え方（`rank` はそのコマの順位。0 と 1 の割合が絵の明るさに依らない） |
| `--digit-grid-min` | 1〜512 | 8 | `--video` で粗い段の列の下限 |
| `--digit-grid-hold` | 0〜1 | 0.1 | `--video` で前のコマの字を保つ度合い（地との差の変化が小さいマスは字を替えない。1 は最初の字のまま） |

- 字の大きさは列の数と評価の大きさ（`-s`）で決まります。いちばん細かい格子の字が `--digit-min` より小さいと誤りになり、足りる `-s` を出します
- 並びの縛り（`--digit-order`）・埋める文（下）があれば、マスの順（上の行から、行の中は左から右へ）にその字を置き、色だけを合わせます
- `-n`・`-k`・`--batch`・`--pow`・`--seed`・`--digit-tilt`・`--movie`・`--quiz`・`-e`・`--region`・`--holes` とは一緒に使えません。`--video` とは使えます（粒度で列を 2 で割っていき、格子が段ごとに 2 倍ずつ細かくなる）
- 部品箱の動画（`--parts`）とも使えます。ストリーム UI（`--parts-ui stream`）では、0/1 の列が流れ、マスの順（上の行から）に 1 字ずつはまって画面が印字のように埋まります。文を埋めると、流れる列が文のビットになります。箱 UI は面積で箱に分けます。マスは 6000 までなので列を指定します（例 `--style binary --digit-grid 48 --parts out.mp4 --parts-ui stream`。超えると、その絵で入るいちばん大きい列を出します）。透明のある絵では、透明なマスの字も部品として飛びます

## 文字の格子・線の AA（`--digit-chars`・`--style aa`・`--digit-text`）

数字の格子に、数字の代わりに好きな字を置けます。字はフォントの字の枠の中の位置のまま置くので、`＿` は下・`ー` は真ん中・`⌒` は上に並びます。`--style aa` は、絵を線画にしてから、線の字の中からマスの線に合う字を選ぶ「線の AA」の組です。`--digit-text` で、格子をそのまま行ごとのテキストに書き出せます。

```sh
kasane in.png out.svg --style aa --digit-text out.txt
kasane in.png out.svg --style aa --digit-chars "　／＼｜＿ー（）ノ丶ヽ〉〈⌒くし" --digit-grid 80
kasane in.jpg out.svg --style binary --digit-text bits.txt      # 0 と 1 のテキスト
```

| オプション | 範囲 | 既定 | 意味 |
|---|---|---|---|
| `--digit-chars` | 1〜64 字 | 空（使わない） | 数字の代わりに置く字。格子では半角・全角の空白は「何も置かない」候補（線の AA では入れる）。格子なしなら文字の図形（上の節） |
| `--digit-text` | ファイル | 空（書かない） | 格子の字を行ごとのテキストに書く（UTF-8・LF。空白の字と、色が地と同じ見えない字は空白。字が全角なら全角の空白） |

- 線の AA は、輪郭のはっきりした絵（イラスト・画面・ロゴ）に向きます。細かい模様の多い写真では線が散らばります
- 格子では、字は送り幅がすべて同じであること（等幅のフォントか、全角の字だけ）。違うと誤りになります。`--digit-font` で字のフォントを変えられます
- 格子では `--digit-order`・`--digit-set`・文を埋める（`--digit-message`）とは一緒に使えません。選び方の `auto` は `delta`（合う字）で、`--video` では前の字と新しい字の残りの差で字を保ちます（`--digit-grid-hold`）
- 何も置かないマスは図形を作りません。部品箱の動画（`--parts`）は置いた字の数で 6000 までを確かめます。部品箱のメーターに字は並べません
- テキストは等幅のフォントで見ると絵と同じ行と列に並びます（縦横の比は表示する側の行の高さで変わります）。`--video` では最後のコマの格子を書きます（例 `kasane in.mp4 out.svg --video out.mp4 --style aa --digit-text out.txt`。最後のコマの粒度が 0 なら空のテキスト）
- `kasane --digit-read` は文字の格子の SVG を読みません

## 文で格子を埋める（`--digit-grid` と文の順）

文字の格子に、文（応援メッセージ・歌詞）の字をマスの順（上の行から、行の中は左から右へ）に置きます。字の色はマスごとに絵に合わせるので、近くで見ると文、離れると絵になります（タイポグラフィの肖像）。文がマスの数より短ければ、区切りを挟んで頭から繰り返します。

```sh
kasane in.png out.svg --shape digit --digit-grid 64 -a 1 --digit-order-file lyrics.txt --digit-text out.txt
kasane in.png out.svg --shape digit --digit-grid 48 -a 1 --digit-order-text "がんばれ！いつも応援してるよ。" --digit-order-sep "　♪　"
kasane in.jpg out.svg --style binary --digit-order-text "HELLO WORLD"     # 作風 binary（格子 96・Menlo-Bold）に文
```

| オプション | 範囲 | 既定 | 意味 |
|---|---|---|---|
| `--digit-order-sep` | 文字 | 全角の空白 1 つ | 繰り返しの間に挟む文字列（空白は空きのマス・ほかの字は置く字。空なら挟まない）。探して置く `--digit-order-fill repeat` でも、空白でない字を挟みます |
| `--digit-order-space` | `auto`・`skip`・`keep` | `auto`（格子は `keep`） | src の空白・改行の続き 1 つを空きのマス 1 つにする（`keep`）か、詰める（`skip`） |

- 全角と半角が混ざってよく、マスの大きさはいちばん広い字で決まり、狭い字はマスの真ん中に置きます
- `--digit-order-unit char` だけです。`--digit-order-fill` は `repeat` だけ（付けなければ `repeat`）。`--digit-grid-pick`・`--digit-grid-norm` と、置く時（`--digit-order-text-at` など）は使えません
- 文はマスの数で切ります。字の種類は 255 種まで（空きのマスの字も 1 種に数えます）
- `--digit-text` でテキストに書き出せます（空きのマスは空白）。部品箱の動画（`--parts`）は置いた字が 6000 まで。`--video` とは一緒に使えません
- 作風 `binary` に文の順を付けると、文で埋める格子になります（日本語の字はフォント `Menlo-Bold` にないので、`--digit-font` を替えます）。作風 `aa` は字の組を決めているので、文の順とは使えません

## 文・歌詞を 0/1 に埋める（`--digit-message`・`--digit-read`）

文を UTF-8 のビット（上の桁から。区切りに 0 のバイト）にして、0 と 1 の並びに埋めます。絵は色で浮かぶので崩れません。`kasane --digit-read 絵.svg` で読み戻せます。隠す仕組みではなく、誰でも読めます。

```sh
kasane in.jpg out.svg --style binary --digit-message "かさねは重ね"
kasane --digit-read out.svg                    # → かさねは重ね
kasane mv.mp4 out.svg --video out.mp4 --style binary --digit-message-file lyrics.lrc
```

- `--digit-message 文` か `--digit-message-file ファイル`（UTF-8）。文がマスに入りきらなければ、頭から入るだけ埋めて知らせます（読み戻しは「途中まで」）
- ファイルが時刻付きの歌詞（LRC の `[分:秒.xx]行`）なら、`--video` ではコマの時刻の行を埋め、行が替わるとマスの字が一斉に入れ替わります。時刻の印だけの行・最初の行より前は 0 の画面です。`--digit-message-offset 秒` で歌詞と音のずれを直します（正の値で早く出る）。1 枚の絵ではすべての行をつないで埋めます（ほぼ入りきりません）
- SVG の `<metadata>` には文を書きません（バイトの数だけ）。`--video` の SVG は最後のコマなので、そのコマの文が読めます
