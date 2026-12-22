# 部品箱の動画

日本語 | [English](parts.en.md)

[README に戻る](../README.md)


```sh
kasane in.png out.svg --style mosaic -n 2000 --parts parts.mp4
kasane in.png out.svg --style mosaic -n 2000 --parts parts.mp4 --parts-texts quiz
```

縦長（720×1280）の画面の上に絵、下に部品箱を置き、描いた図形を大きさで 5 つの箱（特大・大・中・小・極小）に分けて、大きな箱から 1 つずつ絵へ運んで完成させる動画（雪崩なしで 75 秒ほど）を書きます。最後は図形がはじけて元の写真になります。

- 場面（箱 1〜5・しめの間・完成形）の始まりで 0.5 秒止めます（`--parts-pause 秒` で変える。0 で止めない）
- **文言:** 既定は文字なしです。`--parts-texts "文言,文言,…"` で 7 つの席（箱 1〜5・しめの間・完成形。空なら出さない）に文言を入れられます。`--parts-texts quiz` は基本の組（「ここで分かったら「ガチ恋！」」「最推し級」「やや推しかな？」「ふつう！」「マ？」「正解は・・・」）です。quiz の最後は答えの文字を出さず、写真が画面いっぱいに広がります（比が違う絵は 25% まで切って広げ、残りはぼかした写真。`--answer` は要りません）。入力が描く大きさ（長い辺 800）より大きければ、この写真は元の解像度から作ります（縮めた絵ではなく元の絵を渡すと、最後がくっきりします）。図形の少ない絵で空の箱があるときは、その席は使われません
- **クイズの演出だけ（文字なし）:** `--parts-quiz` を付けると、文言なしで quiz と同じ演出（雪崩が既定・最後は写真が画面いっぱい・元の解像度の写真）になります。`--parts-texts quiz` は `--parts-quiz` と基本の組を合わせたものです。自分の文言（7 つ）と一緒に付けると、7 つ目（完成形）は出しません（知らせを 1 行出します）。全画面の最後だけ欲しいなら `--parts-quiz --no-parts-avalanche`。文字を読む間が要らなければ `--parts-pause 0`。`--parts-reverse` とは一緒に使えません
- **雪崩:** `--parts-avalanche` を付けると、大の箱の後に残りの部品（中・小・極小）を 3 段にまとめた箱が入り、中・小・極小の 3 つの雪崩が、絵の右下の部品から順に飛んではまります（順は `--parts-order-*` で変えられます）。次の雪崩は前の雪崩が終わる前に始まり、重なりながら 15 秒ほどで細かくなっていきます（モザイク 2000 枚で 53 秒ほど。雪崩なしは 75 秒ほど）。文言の席 3〜5 は雪崩の始まりごとに帯に出ます。**`--parts-texts quiz`・`--parts-quiz` のときは雪崩が既定**で、雪崩なしにするなら `--no-parts-avalanche` を付けます
- **部品が飛ぶ順（`--parts-order-*`）:** 雪崩（逆向きの雪崩を含む）とストリーム UI で、部品が飛ぶ順を型で選べます。図形ごとに順の値（0 が先）を求め、雪崩は段（中・小・極小・超極小）ごとに、ストリーム UI は全部を 1 つの順で飛ばします。完成形は SVG と同じで、何も付けなければ今までと同じ動画です（雪崩は右下から斜め・ストリーム UI は置いた順）
  - 型（`--parts-order-pattern`）: `diag` 右下から斜め・`line` まっすぐ（`dir` の向きへ）・`wave` 波打つ前線・`scan` 帯ごとの走査（`rows`・`axis`・`snake`）・`ring` 点から丸く・`diamond` ひし形・`square` 四角・`edge` ふちから内へ・`spiral` 渦巻き（`turns`・`arms`）・`sweep` 時計の針・`petal` 花びら（`petals`・`depth`）・`trace` 点を結んだ道・`tiles` 升目ごとにばらばら（`cells`）・`cloud` 雲のように（`scale`）・`random` ばらばら（`seed`）・`bright` 明るい図形から・`hue` 色相の順・`size` 大きい図形から・`place` 置いた順・`auto`（雪崩は `diag`・ストリーム UI は `place`）。段ごとに変えるならカンマで 4 つまで並べます（ストリーム UI は `--parts-order-group size` のときだけ）（`--parts-order-pattern ring,spiral,random`。足りない段は最後の型）。`--parts-order-invert on` で逆の順
  - 始まりの点（`--parts-order-at X,Y+X,Y`）: 元の絵の画素か、末尾に `%` で絵の幅・高さの割合。16 まで。`ring`・`spiral` などは全部の点から同時に広がり、`--parts-order-at-mode seq` なら点の順に、その点にいちばん近い図形の組を 1 つずつ飛ばします。`trace` は点を結んだ道をたどります
  - 範囲の順（`--parts-order-area 範囲[:型]+…`）: 範囲は `x,y,r` の円・`x0,y0,x1,y1` の四角・`x,y,x,y,…` の多角形。書いた順に、その範囲の図形の組を飛ばし（重なる所は先の範囲）、どの範囲にも入らない図形は最後（`--parts-order-rest first` で最初）。`:型` でその範囲の中の順を変えられます。`--parts-order-overlap` で組どうしを重ねます
  - 雪崩の時間は `--parts-avalanche-*`（`len` 1 つの雪崩の長さ・`spread` 順で散らす割合・`jitter` 揺らし・`next` 次の雪崩までの間）。`--parts-order-spacing rank` で、飛び立つ数を時間で一定にします（雪崩だけ）。ストリーム UI で `--parts-order-group size` を付けると、大きい図形の段から順に、段の中を型の順で流します（大きい図形が先に絵を覆うので、型の形は細かい図形にしか出ません。段ごとの型はこのときだけ使えます）
  - 例: `kasane in.png out.svg --style mosaic -n 2000 --parts p.mp4 --parts-avalanche --parts-order-pattern spiral --parts-order-at 50%,50%`・`kasane in.png out.svg -n 2000 --parts p.mp4 --parts-ui stream --parts-order-area 0%,0%,50%,100%:ring --parts-order-pattern wave`
  - 数字の図形で列の順に意味があるとき（`--digit-order` が `free`・`random` でない・`--digit-order-text`・`--digit-order-file`）は、ストリーム UI で並べ替えられません（列が読めなくなるため）。値の一覧は `kasane -h parts-order`
- **はじけるのありなし:** `--no-parts-burst` を付けると、最後の「はじける」の代わりに、描き終えた絵が動かずにそのまま写真へ移ります（同じ 2.4 秒。時刻と区切りの表の時刻は同じで、場面の名前が「写真へ移る」になります）。逆向きの型では、最初に図形が集まる代わりに、写真がそのまま描いた絵へ移ります。`--parts-burst`（既定）ではじけます
- **刺激の演出（`--parts-hype`）:** 短い動画で目を離させない演出を、元の流れの上に重ねます。図形がはまるたびに膨らんで光る（ポップ）・大きな図形が着くと画面が揺れ、特大は着く直前に一瞬溜めてからはまる・完成度のメーター（「完成度 37%」「×1284 個」）・箱が入るとランクの札（`SSR`・`SR`・`R`・`N`。特大は虹色の縁）・「正解は・・・」の間に集中線と寄りと文字の脈打ち・答えで閃光と紙吹雪。場面の長さと区切りの表の時刻は変わりません。`--parts-reverse` とは一緒に使えません
  - 値はすべて `--parts-hype-*` で変えられます（`kasane -h parts-hype` に、名前・範囲・既定の一覧）。演出の名前だけのオプションは倍率で、0 でその演出なし（例 `--parts-hype-shake 2` で揺れを倍に・`--parts-hype-flash 0` で閃光なし）。秒はコマに丸め、「〜まで」の番号は大きさ（1 特大 … 6 超極小）、色は `rrggbb`（`#` は付けない）
  - 例: `--parts-hype-meter-pos overlay`（メーターを絵の下の端に重ね、配置を変えない。既定 `top` は絵と箱の間に帯を取る）・`--parts-hype-rank "神,超,良,並,並"`（札の文字。`off` で札なし）・`--parts-hype-meter-percent-text "進み {p}%"`・`--parts-hype-confetti 6`（紙吹雪を倍に）
  - 閃光と揺れを強くすると（`--parts-hype-flash 4`・`--parts-hype-shake 4` など）、強い光の点滅や揺れが苦手な人には負担になります。公開する動画では既定の強さを目安にしてください
- **曲を差し込む（`--parts-music 曲`）:** 自分で用意した曲（MP3・M4A・WAV・AIFF など macOS・iOS が読める音）を、MP4 に AAC で入れます。曲は動画の長さで切り、終わりの 2 秒でフェードアウトします。**曲の使用条件（著作権・利用許諾）は使う人の責任です。** kasane は曲を同梱しません。買った曲など守られたファイルは読めません
  - 使う所と鳴らし方: `--parts-music-start 秒`（曲のどこから。サビから始めるなど。途中から始めると既定で 0.3 秒のフェードイン）・`--parts-music-volume 倍率`（0〜2）・`--parts-music-fade-in 秒`・`--parts-music-fade-out 秒`・`--parts-music-fade-curve sine|linear`・`--parts-music-delay 秒`（動画の何秒目から鳴らすか。曲を頭から聞かせたいときにも）
  - **ループ:** `--parts-music-loop` で、曲（使う区間）が動画より短いとき繰り返します。`--parts-music-loop-end 秒` で折り返す所、`--parts-music-loop-xfade 秒`（既定 0.5）で継ぎ目のクロスフェード（ループ用に作られた素材は 0 でそのまま継ぐ）、`--parts-music-loop-xfade-curve sine|linear`。ループ用の素材は WAV か M4A を使ってください（MP3 は頭と終わりに無音が入り、継ぎ目が空くことがあります）。繰り返さないときは、曲が先に終わるとその後は無音です（1 行知らせます）
  - 音の形式と抑え: `--parts-audio-rate 44100|48000`・`--parts-audio-channels 1|2`・`--parts-audio-bitrate kbps`（既定 48000 Hz・2 ch・192 kbps。書けない組は描き始める前に誤りになります）。最後に割れないよう抑えます（`--parts-audio-limiter lookahead`＝先読みで少し手前から音量を下げる・既定 ／ `soft`＝超えた分を曲線で縮める ／ `clip`＝切る。`--parts-audio-limit`・`--parts-audio-lookahead`・`--parts-audio-release`）
  - 読めない曲・使う所が曲の外・書けない音の形式は、描き始める前に誤りになります。音は MP4 にだけ入ります（`KASANE_RAW_MOV=1` の確かめ用の `.mov` には入れません）
- **合図の表（`{名前}.cues.txt`）:** 部品箱の動画を書くと、区切りの表の隣に、効果音を付ける時刻の表も書きます。1 行に「時刻（秒）・種類・強さ」。種類は `land`（図形がはまった）・`big`（大きな図形がはまった。既定は特大・大）・`box`（箱が入り始める）・`charge`（「正解は・・・」の始まり）・`reveal`（答え＝はじける）・`finale`（全画面の完成形の広がり始め）。時刻はその出来事が初めて映るコマの時刻で、編集ソフトで音を並べるときの目印に使えます。着地は近いものを 1 行にまとめ、強さは数で決まります（`--parts-cues-merge 秒`・`--parts-cues-merge-av 秒`（雪崩の中）・`--parts-cues-full 個`・`--parts-cues-big-to 番号`・`--parts-cues-digits 桁`）。`--parts-cues ファイル` で書き先、`--no-parts-cues` で書かない。逆向きの型では書きません
- **効果音（`--parts-se 種類=ファイル,…`）:** 自分で用意した効果音を、合図の表の行の時刻に鳴らします。例 `--parts-se land=pop1.wav+pop2.wav@0.7,big=thud.wav,box=whoosh.wav,charge=drumroll.wav,reveal=tada.wav`。書かなかった種類は鳴らしません（`big` を書かなければ `land` の音で鳴らします）。`@倍率`（0〜2）はその直前のファイルの音量、`+` で並べたファイルは鳴らすたびに替わります（`--parts-se-pick cycle|random|shuffle`・`--parts-se-seed`）。表の行と鳴る音は 1 対 1 です（まとめ方は合図の表の側で決めます）
  - 調整: `--parts-se-volume`・`--parts-se-land-min`（少ない着地でも聞こえる下限）・`--parts-se-voices`（`land`・`big` が同時に鳴る数の上限。超えたら古い音から絞って止める）・`--parts-se-voice-fade`・`--parts-se-fade-out`（動画の終わりで鳴り残りを絞る）
  - 曲と一緒のとき（`--parts-music`）: 効果音が鳴っている間、曲を下げます（`--parts-se-duck`。既定は `land` では下げず、ほかは 0.6。`--parts-se-duck 0.4` で `land` 以外の全部、`--parts-se-duck charge=0.2,reveal=0.3` で種類ごと）。合図の少し前（`--parts-se-duck-attack`）から下げ始め、鳴り終わりから `--parts-se-duck-release` で戻します。下げる間はファイルの長さで決まるので、余韻や無音の尻尾が長いファイルでは、その間ずっと下がります
  - **はまる音を図形から作る（`synth`）:** `land`・`big` にファイルの代わりに `synth` と書くと（例 `--parts-se land=synth@0.35,big=synth`）、kasane がはまる図形ごとに音を作ります。叩いた膜の固有振動を重ねる作り方（モーダル合成）で、形から振動の比（楕円は円い膜のベッセル関数の零点の比を細長さで割った近似・長方形は長方形の膜・三角形は正三角形の膜）、大きさから基音（面積の平方根に反比例。大きい図形ほど低い）、色から音色（明るい色ほど明るい音）と響き（鮮やかな色ほど長い）、横の位置から左右を決めます。基音は 110〜660 Hz に折り返し、長調のペンタトニック（C）に寄せます（曲の調に合わせるなら `--parts-se-synth-key G` など・寄せないなら `--parts-se-synth-scale none`）。値は全部 `--parts-se-synth-*`（高さ `ref-freq`・`size-exp`・`low`・`high`、音色 `modes`・`split`・`aspect-max`・`bright`、響き `decay`・`decay-size`・`sat`、左右 `pan`）。はまる音と大物の音で別々に決められる 3 つ（`click` 叩いた瞬間の接触音・`damp` 響きの長さの倍率・`octave` オクターブ。例 `--parts-se-synth-click big=0.8`）は、既定で大物だけを「ビタッ」とさせます（大物: 接触音 0.6・響き 0.3 倍・1 オクターブ上）。素材のファイルが要らず、同じ絵なら同じ音です。`synth` という名前のファイルを使うときは `./synth` と書いてください
  - **箱の音・ドラムロール・ジャジャーンも作る（`synth`）:** `box=synth`（風が通る「シュッ」）・`charge=synth`（だんだん速く大きくなるドラムロール。長さは「正解は・・・」から答えまでに自動で合わせ、答えの瞬間に鳴り終わる）・`reveal=synth`・`finale=synth`（金管の和音とシンバル・キック、締めのティンパニの「ジャジャーン」）。値は `--parts-se-whoosh-*`（`len`・`tone-low`・`tone-high`・`pan`）・`--parts-se-drumroll-*`（`len`・`gap-start`・`gap-end`・`level-start`・`curve`・`pitch`・`snap`・`body`）・`--parts-se-fanfare-*`（`key`・`octave`・`len`・`tone`・`crash`・`kick`・`blat`・`end`）。曲の調に合わせるなら `--parts-se-fanfare-key` と `--parts-se-synth-key` の両方を
  - **まとめて書く・音無し:** `--parts-se synth` の 1 語で `land`・`big`・`box`・`charge`・`reveal` の 5 つを作った音にします（`finale` は含めません。続けて 2 回ジャジャーンが鳴るため）。書いた種類はファイルに差し替わり（`--parts-se synth,reveal=answer.wav`）、`none` と書いた種類は鳴りません（`--parts-se synth,box=none`）。`synth`・`none` という名前のファイルは `./synth`・`./none` と書いてください
  - 効果音の使用条件は使う人の責任です（kasane は効果音を同梱しません）。曲と効果音は足してから、最後に 1 度だけ割れないよう抑えます（`--parts-audio-limiter`）
- **ジングル（`--parts-jingle 場所=ファイル,…`）:** 場面の区切りで 1 回だけ鳴らす短い曲です。場所は `open`（動画の頭）・`charge`（「正解は・・・」）・`reveal`（答え）・`finale`（完成形）・`end`（鳴り終わりが動画の終わりにそろうよう逆算）。例 `--parts-jingle open=intro.wav,reveal=answer.wav,end=outro.wav`。短い音を何度も鳴らすなら効果音（`--parts-se`）、曲を止めて聞かせるならジングルです（同じ場所に両方書けば両方鳴ります）
  - 曲（`--parts-music`）との関係: ジングルの間は曲を止めます（`--parts-jingle-duck 0.3` で下げるだけ、`--parts-jingle-duck reveal=0.3` のように場所ごとにも）。少し前（`--parts-jingle-duck-attack`）から下げ、鳴り終わりから `--parts-jingle-duck-release` で戻します。`--parts-jingle-stop-music reveal` のように書いた場所のジングルの後は、曲を戻しません。`open` のジングルの間も曲は下で進むので、曲を頭から聞かせたいときは `--parts-music-delay` で遅らせてください
  - ジングルは同時に 1 本で、次が鳴り始めると前を `--parts-jingle-switch-fade` で絞ります。動画の終わりで鳴り残りを `--parts-jingle-fade-out` で絞ります
  - **完成形を延ばす:** 答えのジングルなどが動画の終わりを越えるとき、`--parts-jingle-extend` で完成形の止める長さを延ばし、鳴り終わるまで見せます（上限 `--parts-jingle-extend-max`。既定 30 秒）。延びるのは区切りの表の最後の行とコマの数だけです。付けなければ終わりで絞って切り、あと何秒かを知らせます
  - **シリーズで替える:** `reveal=answer1.wav+answer2.wav+answer3.wav` のように `+` で並べ、`--parts-jingle-index 数`（この動画が何本目か）で 1 本を選びます（`--parts-jingle-pick cycle|random|shuffle`・`--parts-jingle-seed`）。`--parts-jingle-extend` と一緒だと、選ばれた曲の長さで動画の長さが変わります
  - 音量は `@倍率`（ファイルごと）と `--parts-jingle-volume`。ジングルの使用条件は使う人の責任です
- **完成形に文字を重ねる（`--parts-finale-text`・`--parts-finale-cta`）:** 答えの写真を見せた後、説明欄などへの誘導の文字を何段でも重ねます。`--parts-finale-cta` だけで、誘導に向いた既定の 2 段（赤い帯で脈打つ「詳細は説明欄に ↓」と、暗い帯の「チャンネル登録・高評価もよろしくね」）。自分の文言は `--parts-finale-text "文字"` を何回でも（1 回が 1 段。`|` でも段を分ける）。段は 1 秒ずつ遅れて出て、最後の段を 2 秒読めるまで完成形を延ばします（`--parts-finale-text-read 0` で延ばさない）
  - 段ごとの値はカンマで並べます（1 つなら全部・足りない段は最後の値）: `--parts-finale-text-size 64,40`（0 で自動）・`-color`・`-weight w8,w6`（ヒラギノ角ゴ W8・W6）・`-shadow`・`-band-color`・`-band`・`-pulse`。塊の場所は `-pos top|center|bottom`・`-margin`（既定は縦長 320・横長 48 画素。ショート動画の下の表示を避ける目安）・`-width`、時刻は `-delay`・`-step`・`-fade`・`-gap`・`-pulse-speed`
  - 全画面の完成形でも出ます（席の 7 つ目の文言は出しません）。逆向きの型では使えません
- **音の既定:** 曲の音量の既定は 0.8、`--parts-se synth` の作る音は はまる音 0.35・大物 0.9・箱 0.6（`@倍率` で変える）、効果音の間の曲の下げはドラムロール 0.3・ジャジャーン 0.2 です
- **横長:** `--aspect 16:9` で YouTube の普通の動画の横長（1280×720）になります。絵を左に大きく（最大 800×672）、部品箱をその右に置き、箱は下から入って上へ抜けます。横長の絵に向きます（時刻・文言は縦長と同じ）
- **逆向き:** `--parts-reverse` で逆向きの型になります。写真 → 図形が集まって描いた絵（止める）→ まとめた箱が入り、雪崩で部品が絵から抜けて箱へ戻る（極小 → 小 → 中の順に重なり、絵の左上から。部品はゆっくり離れて加速して飛び込む）→ 大・特大の箱に戻る → 何も描いていないキャンバスで止めて終わり（50 秒ほど）。文言なし（`--parts-texts` とは一緒に使えません）。雪崩なしにするなら `--no-parts-avalanche`。縦長・横長とも使えます
- **部品の出し方（`--parts-ui box|stream`）:** 既定の `box`（箱 UI）は箱から部品を運びます。`stream`（ストリーム UI）は箱なしにします。楕円・三角形・長方形では、部品が同じ大きさにそろって自分の色のまま右から流れ、左の端から絵の場所へ飛んで大きさと濃さを変えながらはまります（例 `kasane in.png out.svg -n 2000 --parts stream.mp4 --parts-ui stream`）。数字の図形（`--shape digit`）では次のとおりです。数字の列（既定は置くときの色と向きのままの数字の図形。`--parts-stream-look text` なら同じ色のまっすぐな文字）が右から左へ流れ、左の端で半分切れた数字が、そのまま絵の場所へ飛んで大きさを変えながらはまります（`text` では向きと色もここで移ります）。列の n 番目の数字が、置いた順の n 番目の図形です。始めはゆっくり、だんだん速くなります。印の桁（既定は円周率のファインマン・ポイント）は赤で、印が右の端に見えてから左の端で飛び立つまで、動画全体をスローにします。最後は写真へ移り、完成形の文字（`--parts-finale-text`）を重ねられます。曲（`--parts-music`）は使えますが、効果音・ジングル・合図の表・`--parts-hype`・箱の型のオプションとは一緒に使えません
  - 値は `--parts-stream-*`: `y`（列の高さ）・`size`（列の部品・数字の高さ）・`look`（数字の列の見た目。`part` 部品の色と向きのままの数字の図形・既定 ／ `text` 同じ色のまっすぐな文字。数字のときだけ）・`color`（数字の `text` のときだけ）・`shadow`・`lead`（最初が飛び立つまで）・`start`（始めの 1 桁の間）・`ramp`（速くなりきるまでの桁の数）・`build`（全部を流しきる秒。スローの分を除く）・`fly`（飛ぶ時間）・`arc`（道の膨らみ）・`mark`・`mark-color`（この 2 つは数字のときだけ。印は演出の台本の近道で、`auto` は src の既定の台本）・`mark-step`（スローの間の 1 桁の秒）・`mark-ease`（スローへ移る桁の数）・`hold`・`fade`（写真へ移る秒）・`end`（完成形で止める秒）
  - 例: `kasane in.png out.svg -a 1 -n 2500 --shape digit --digit-order pi --digit-min 5 --digit-tilt 30 --parts stream.mp4 --parts-ui stream`
- **開始時の下地（`--ground`）:** 図形を置き始める前の絵を選べます。前の動画をそのまま渡すと、その最後の画面から続けて塗り始めるので、動画をつないだときに画面を引き継いだように見えます（一枚絵も渡せます）
  ```sh
  kasane 次の絵.png out.svg -n 2000 --parts 続き.mp4 --parts-ui stream --ground 前の動画.mp4          # 前の画面から塗り始め、背景は 10 秒で消える
  kasane 次の絵.png out.svg -n 2000 --parts 続き.mp4 --parts-ui stream --ground 背景.jpg --ground-fade 0   # 背景を消さずに下地として残す
  ```
  - `--ground auto|rrggbb|画像|動画`（既定 `auto` = 描く範囲の平均の色）。色はその 1 色を下地に（探索・SVG・動画の地）。画像・動画（`.mp4`・`.mov`・`.m4v`）は、部品箱の動画では画面全体（720×1280・横長 1280×720）に合わせ、始まりのコマを下地そのものにします。動画はどのコマかを `--ground-at end|秒`（既定は最後のコマ）、合わせ方を `--ground-fit cover|contain|stretch`（既定 `cover`）
  - **背景を消す形（部品箱の動画の既定）:** 背景は `--ground-fade` 秒（既定 10）で、`--ground` を付けないときの地へ移ります（`--ground-fade-start`・`--ground-fade-curve ease|linear`）。遅くとも写真へ移り始めるまでに消えます（縮めたら知らせます）。探索・SVG・`--movie`・`--quiz` には入らず、`--ground` なしと同じです。ストリーム UI・撃ち込む UI の列や照準は、始めの `--ground-ui-in` 秒（既定 0.3）で現れます
  - **下地を残す形（`--ground-fade 0`。部品箱の動画がないときもこれ）:** 下地の上に重ねる前提で図形を探し、SVG の地にも下地の絵（描く場所の部分。BMP）を埋めます（SVG が数 MB 大きくなります）。部品箱の動画の余白だけは `--ground-margin-fade` 秒（既定 0.7。0 で残す）で今の地の色へ戻します。`--digit-grid`・`-e` とは一緒に使えません
  - `--parts` を付けるかどうかで形が変わるので、どちらの形になったかを 1 行知らせます。`--layers`・`--no-paper`・`--video`・`--morph`・`--effect`・（画像・動画の下地で）`--parts-reverse` とは一緒に使えません。6 桁の 16 進の名前のファイルは `./abcdef` と書きます
  - 動画を 1 本につなぐのは kasane の外で（例 `ffmpeg -i 前.mp4 -i 続き.mp4 -filter_complex "[0:v][1:v]concat=n=2:v=1[v]" -map "[v]" 1本.mp4`。音があれば `:a=1` と `[0:a][1:a]` を足す）
- **題:** `--title "何の絵でしょう？|当ててみて"` で、絵のまわりの余白に題を出します。横長は絵の上と下の余白に 1 行ずつ（絵が縦に長くて余白が狭いときは出しません）、縦長は絵の上に帯を空けて 1 行にします。0.3 秒から現れ、「正解は・・・」の前に消えます。逆向きの型とは一緒に使えません
- 動画の最後には**元の写真そのもの**が入ります（逆向きの型は最初に）。実在の人の写真や、人の作品を使うときは、著作権と肖像の扱いに気を付けてください
- 動画と同じ名前の `.txt` に、場面ごとの始まりと終わりの時刻を書きます（動画編集で文言を入れるときに使えます）
- 図形は 6000 枚まで（`-n` に `-q` の倍率をかけた数）。`--style mosaic -n 2000` などで描いてください。**はめ込む部品を増やして細かい所まで描くなら `-n 6000`**: 置いた図形が 3000 枚を超えると、極小より小さい「超極小」（面積 0.01% 未満）の箱が加わり、雪崩は 4 段になります（席 5 の文言のまま。横長の絵で作るのに 40 秒ほど）
- 作るのにかかる時間は 1 分ほど（2000 枚）
- 1 枚で描くときだけ使えます（`--layers`・`--morph` とは一緒に使えません）。`--aspect` は `9:16`（既定）か `16:9` だけです（`--quiz` などと一緒のときは、`16:9` なら部品箱も横長、ほかの比は部品箱では効きません）
