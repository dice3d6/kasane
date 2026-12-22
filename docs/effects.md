# エフェクト

日本語 | [English](effects.en.md)

[README に戻る](../README.md)


```sh
kasane in.png out.svg -q low --effect sakura.mp4
kasane in.png out.svg -q low --effect petals.mp4 --effect-type petals --effect-color d9655f --effect-slide 180 --effect-count 600
kasane in.png out.svg -q low --effect aurora.mp4 --effect-type aurora --effect-dim 0.6
kasane in.png out.svg -q low --effect away.mp4 --effect-type tornado-away --effect-at 300,700
kasane in.png out.svg -q low --effect hole.mp4 --effect-type blackhole-away --effect-len 12 --effect-hole-spin 0.1 --effect-hole-trail golden
kasane in.png out.svg -q low --effect snow.mov --effect-alpha --effect-type snow
kasane in.png out.svg --style sketch --effect sand.mp4 --effect-type sand --effect-slide 180,0.09
kasane in.png out.svg -q draft --effect fire.mov --effect-alpha --effect-type wildfire-away
kasane in.png out.svg -q low --effect fire.mp4 --effect-type wildfire --effect-at 100,600 --effect-wind 0 --effect-fire-bias 0.8
```

描いた図形と元の写真から作る動画です。崩す族のほかは、頭と終わりがつながるループです。種類は `--effect-type` で選び（既定 `sakura`）、5 つの族に分かれます。

| 族 | 種類 | 元になるもの | `--effect-region` | `--effect-color` |
|---|---|---|---|---|
| 散る | `sakura` 桜・`petals` 花びら・`leaves` 落ち葉・`embers` 火の粉・`tornado` 竜巻 | 描いた図形のうち、範囲と色で選んだものの写し | 写しにする図形を選ぶ範囲 | 写しにする図形の色 |
| 降る | `snow` 雪・`rain` 雨・`confetti` 紙吹雪・`sakura-storm` 桜吹雪・`bubbles` シャボン玉 | 画面全体に新しく作る粒 | 使わない（付けると誤り） | 紙吹雪の紙の色だけ |
| 光る | `fireflies` 蛍・`aurora` オーロラ・`rainbow` 虹・`meteor` 流れ星・`meteor-shower` 流星群・`lightning` 雷・`sparkle` 光の粒・`stars` 星空・`moon` 月・`sun` 太陽・`butterflies` 蝶 | 範囲の中に新しく作る光（蝶・虹は半透明） | 出る所（既定は種類ごと。空のものは絵の上半分） | 光の色（使う種類だけ） |
| 揺らす | `mirage` 蜃気楼（陽炎）・`ripple` 波紋・`sway` そよぐ・`motion` 色の動き | 写真そのものをずらす（`sway`・`motion` は描いた図形を動かす） | 揺らす所（既定は絵の下 1/3・下半分。`sway`・`motion` は動かす図形を選ぶ範囲） | 使わない（付けると誤り。`sway`・`motion` は動かす色） |
| 崩す（一度きり） | `tornado-away` 竜巻で崩れる・`tornado-build` 竜巻が組み上げる・`sand` 砂になって描いた絵へ・`sand-away` 砂になって消える・`wildfire` 野火で描いた絵へ・`wildfire-away` 野火で燃え尽きる・`blackhole-away` 黒い穴に吸い込まれる・`blackhole-build` 黒い穴から組み上がる | 描いた図形の全部（竜巻・黒い穴）・写真と描いた絵（砂・野火） | 使わない（付けると誤り） | 竜巻・黒い穴は使わない（付けると誤り）・砂は縁の光の色（`sand`）か現れる地の色（`sand-away`）・野火は炎の色 |

- **散る族:** 図形の写しが現れて舞い、消えます。`sakura` は淡い桃と白の図形を桜色の花びらに、`petals` は選んだ図形を**その色のまま**花びらにします（花柄の絵の花を散らすなら `--effect-color` に花の色を渡す）。`leaves` は秋の色の図形が大きめの葉になってひらひら落ち、`embers` は火の色の図形から光る粒が立ちのぼります（火の色がなければ画面の下から）。`tornado` は範囲の真ん中に渦を回し、範囲の中の小さな図形を巻き上げます。種は小さい図形（大きさが絵の長い辺の 0.16〜1.35%）だけで、5000 を超えたら間引きます。種がなければ動画は書きません
- **崩す族:** ループしない一度きりの動画です。`tornado-away` は、写真 → 描いた絵 → 足元に竜巻が立ち、足元に近い細かい図形から順に剥がれて渦に吸い込まれ、昇って消える → 何もないキャンバス、の流れです（部品箱の動画の逆向きの型の竜巻版）。`tornado-build` はその逆再生で、竜巻が図形を吐き出して絵を組み上げ、最後に写真になります。竜巻の足元は `--effect-at X,Y`（元の絵の座標。付けなければ絵の下の端の真ん中）。`tornado`（ループの竜巻）にも `--effect-at` を付けられます。図形をそのまま描き直すので、動画は描く大きさ（長い辺 800 まで）で書きます。風・量・`--effect-dim` は使いません
- **黒い穴:** `blackhole-away` は、写真 → 描いた絵 → ゆっくり回る黒い穴が開き、穴に近い細かい図形から渦を巻いて吸い込まれ、縮みながら穴の縁から中へフェードして消える（1 つ 2.5 秒）→ 穴が閉じてキャンバスが残る、の流れです。穴の中の渦の腕と縁の光の輪のむらが回るので、回っているのが分かります。`blackhole-build` はその逆再生で、穴から図形が出てきて絵が組み上がり、最後に写真になります。穴の中心は `--effect-at X,Y`（既定は絵の真ん中）。値は `--effect-hole-*` で、穴の半径 `radius`（短い辺の割合。既定 0.06）・回る速さ `spin`（回転毎秒。既定 0.08。負で時計回り）・消えるまで `fade`（秒。既定 2.5）・回る数 `swirl`・開く `open`・閉じる `close`・最後に止める `hold`・順 `order near|far|random`・輪 `ring`・`ring-color`・穴の色 `color` などです（一覧は `kasane -h effect-hole`）。長さ（`--effect-len`）が足りなければ描く前に誤りになります
  - **黄金螺旋の軌跡:** `--effect-hole-trail spiral` で、穴のまわりに目が穴の中心にある黄金螺旋の線を、`golden` でそれに黄金長方形を正方形で区切った図を描きます。線は穴が開くと外から内へ描かれ（`trail-in` 秒。既定 1.5）、地面に刻んだ溝のように影が付き、図ごと穴と一緒に回ります（`trail-rotate off` で止める）。既定は穴の回る向きと逆に巻き、線が穴へ流れ込んで見えます（`trail-flip on` で同じ向き）。大きさは既定で画面全体（図がどう回っても画面を覆い、螺旋が穴に届くまで正方形を増やす）で、`trail-size 9` のように数を書くと穴の半径の倍率になります。正方形の数 `trail-squares`・向き `trail-angle`（度）・色 `trail-color`・太さ `trail-width`・濃さ `trail-alpha`・区切りの濃さ `trail-grid`・影 `trail-shadow`。`trail` が `none`（既定）のまま `trail-*` を付けると誤りです
  - **別の絵へつなぐ:** away の後に、別の絵（または別の作風で描いた同じ絵）の build をつなぐと、吸い込まれた後に穴から別の姿が組み上がります。2 本は同じ `--aspect` で書きます（画面の大きさがそろう）。build は時間の逆なので、同じ `--effect-hole-spin` のままなら away と逆に回ります（同じ向きにそろえるなら build の `spin` を負に）。`--effect-hole-hold 0` で、つなぎ目で穴が閉じている時間が短くなります。キャンバスの色は絵ごとの地の色なので、つなぎ目は 0.5 秒以内で混ぜます: `ffmpeg -i away.mp4 -i build.mp4 -filter_complex "[0][1]xfade=transition=fade:duration=0.4:offset=11.6,format=yuv420p" both.mp4`（offset は away の長さ − 0.4）
- **そよぐ:** `sway` は、指定の色の図形とその近くの図形が風にそよぐループです。色の組を `--effect-sway 色,色[:tol=差][:amp=強さ][:speed=速さ][:near=近くの範囲][:region=ファイル+ファイル…]` で何組でも指定でき、組ごとに強さ・速さ・範囲を変えられます（既定 tol 48・amp 1・speed 1・near 0.022）。1 組だけなら `--effect-color 色` でも書けます。近くの図形も一緒に動くので、花は白いふちごとまとまって揺れます。地を塗る大きな図形は動きません。描いた絵を長い辺 1280 で描き直し、揺れの回数はループのため整数に丸めます（速さ 1 は 12 秒で 8 回）。細い茎は少しにじみます
- **色の動き:** `motion` は、指定の色の図形を、選んだ動きの型でループで動かします。色の組を `--effect-motion 色,色[:move=型][:キー=値]…` で何組でも指定でき、組ごとに型と値を変えられます（1 組だけで型が `spin` なら `--effect-color 色` でも書けます）。型は `spin` 自転・`swing` 首振り（`angle` 度で行き来）・`orbit` ぐるぐる（元の場所のまわりに輪を描く）・`turn` まとめて回る（組の図形が 1 つの板のように中心 `at` のまわりを回る。`face=keep` で図形の向きを保つ観覧車に）・`pulse` 脈打つ（`scale`）・`bob` 弾む（`bob-dir` の向きへ）です
  - **選ぶ色の幅:** `tol`（許す差。図形の塗りの色と組の色の RGB の距離。既定 48）に、なだらかな縁 `soft` を足すと、差が `tol` を少し超えた図形も、離れるほど弱く動きます。地を塗る大きな図形（`big`。既定は絵の長い辺の 3.5% 以上）は選びません（`big=1` で大きさを問わない）。近くの図形も一緒に動かすなら `near`（`sway` と同じ。既定 0）
  - **範囲:** `--effect-region` は全部の組の範囲です。組だけの範囲は、`--region` と同じ形のファイル `region=ファイル` か、元の絵の座標の四角 `box=x0,y0,x1,y1`（ファイルを作らずに書ける）で付けます。どちらも `+` でつなぐか繰り返していくつでも書け、どれかの中にある図形を選びます
  - **角度を付けた軸:** `tilt`（度）で回す軸を傾けます。0 は画面の中で回り、大きいほど回りながら面が傾きます。45 より小さいと皿がぐらつくように回り、90 で軸のまわりに裏返ります。傾ける向きは `axis`（0 で上下に・90 で左右に裏返る）。`spin`・`swing`・`orbit`・`turn` で使えます（`orbit` は輪の面が傾いて細い楕円の道になる）
  - **動きのそろえ方:** `phase=sync`（そろえる。`spin` の既定）・`random`（ばらばら。ほかの既定）・`wave`（位置で遅らせ、波のように伝わる。波の数 `waves`・進む向き `wave-dir`）。回る向きは `dir=cw|ccw|mix`（`mix` は図形ごとに半々）
  - 1 回の動きの秒 `sec`（既定は型ごと: `spin` 4・`swing` 2・`orbit` 3・`turn` 10・`pulse` 1.5・`bob` 2）は、ループに整数回入るよう丸めます（知らせに実際の秒が出ます）。`--effect-amount` は動きの幅（`spin`・`turn` には効かない）。キーの一覧と範囲・既定は `kasane -h effect` にあります。その型で使わないキーを書くと誤りです（打ち間違いを捨てない）
  - 例: `--effect-type motion --effect-motion d8665e,c85a55:tol=55:move=turn:tilt=60 --effect-motion 2f8597:move=swing:box=0,0,600,1000`
- **選ぶ図形を確かめる:** `sway`・`motion` で `--effect-pick 名前.svg` を付けると、動画は書かずに、選んだ図形だけを元の色にした SVG を書きます（重みが 1 未満の図形は半ば・ほかと地は薄い灰色・`box` は枠の線）。`tol`・`soft`・範囲を詰めるのに使います（`--effect` も書きます。その動画は書きません）
- **絵が流れる（花びらの組）:** `sakura`・`petals`・`leaves` にも `--effect-slide 向き[,速さ]` を付けられます。絵が鏡写しで並んで流れ、花びらは飛び立つときの絵の上の位置から舞います。ループがつながるよう、速さ（と向き）は「ループの長さで絵 2 枚分の整数倍」に丸めます（丸めた値は知らせに出る）
- **砂:** `sand` は、絵が流れながら 1 点（`--effect-at X,Y`。既定は絵の真ん中）から写真が砂になって崩れ、縁が橙に光り、下から描いた絵が現れます（`--style sketch` で描くと線画が現れる）。`sand-away` は暗い地が残ります。絵の流れは `--effect-slide 向き[,速さ]`（向きは度で 0 右へ・90 上へ・180 左へ・270 下へ、速さは絵の幅の割合毎秒で 0〜0.5。既定 `180,0.09`。`none` で流れない）で、絵を上下左右に鏡写しで並べてつなぎます。砂の粒は流れの向きへ飛びます（`--effect-wind` で変えられる）。量は粒の数。長い辺 1280 で描きます
- **野火:** `wildfire` は、写真に 1 点（`--effect-at X,Y`。既定は横 0.5・縦 0.9 の下の真ん中）から火が付き、燃えやすさのむら・風・飛び火で不規則に燃え広がります。前線の先は焦げ、前線は炎の舌を上げて燃え、後ろは炭になり、炭がまだらに崩れて下から描いた絵が現れます。煙と火の粉も上がります。`wildfire-away` は焼け野原の地が残ります
  - **下に動画を出す:** `--effect-alpha`（`.mov`）で書くと、燃え尽きた所が透明になります。編集ソフトで下に好きな動画を置けば、野火の跡から動画が現れます。重ね方は**通常**です（写真が入っているので加算では重ねません）。透明では `wildfire` と `wildfire-away` は同じ動画です。ProRes は大きく、1280×966 の 15 秒で 470MB ほど
  - 流れ: 火が付くまで `hold` 秒（既定 1.5）写真のまま → 広がる → 最後の数秒（既定 4 秒。燃える・炭・崩れる・煙の長さから決まる）で下のもので止まります。値を長くして広がる時間が 3 秒に足りなければ誤りになり、要る長さを知らせます
  - **下に別の絵を出す:** `--effect-under 絵`。描いた絵（`wildfire`）・焼け野原（`wildfire-away`）の代わりに、その絵が燃えた跡から現れます。絵は写真と同じ縦横比に真ん中で切り抜き、大きさを合わせます。`--effect-alpha` とは一緒に使えません（透明では下のものを入れないので、編集ソフトで置く）
  - **順に燃え継ぐ:** `--effect-under` を何回でも書くと、写真 → 1 枚目 → 2 枚目 … と段ごとに燃え継ぎます（8 枚まで）。前の段が燃え尽きて煙も消えてから、次の段の絵を `hold` 秒見せて火が付きます。最後の絵は残して終わります（`--effect-fire-last burn` で最後の絵も燃やし、描いた絵か焼け野原が現れる）。段ごとの値は部品箱の完成形の文字と同じく、カンマで段の順に並べます（足りない段は最後の値）: `--effect-fire-spread 25,15`・`--effect-fire-hold 1.5,3`。火の付く所は `--effect-at` を段の数だけ書きます（書かなければ 下の真ん中 → 左下 → 右下 を回す）。長さを合わせるときの上限は 180 秒です。前の段が燃え尽きる前に次の段を燃え始めさせるなら `--effect-fire-overlap 秒`（次の火を早める長さ。段の境ごとにカンマ。前の段の燃え尽きた所から次の段の火が見え、炎・煙・火の粉は `--effect-fire-fadein 秒` でフェードインする。既定 0 で重ねない）
  - **炎の色と動き:** 色の組 `--effect-fire-palette natural|blue|green|purple|white|rainbow`（段ごとにカンマ。`natural` は `--effect-color` の色で、`--effect-color` もカンマで段ごとに並べられる）。芯と終わりの色は `--effect-fire-core-color`・`--effect-fire-deep-color`（段ごと。`auto` で組から）。遅く燃える所ほど赤く冷める `--effect-fire-cool`、炎を下に現れる絵の色に寄せる `--effect-fire-tint`（焼け野原・透明では使わない）。動きは `--effect-fire-rise`（舌の流れる速さ）・`tongue-width`・`tongue-len`・`smoke-life`・`spark-life`・ちらつき `flicker`（既定 0.15。0 でなし）・突風 `gust`・`gust-period`。例: `--effect-fire-palette natural,blue --effect-fire-gust 0.5`
  - **まわりへの効き:** 照り返し `--effect-fire-glow`（燃えていない絵を炎の色で照らす）・光のにじみ `bloom`・陽炎 `haze`（`haze-len`・`haze-speed`）・届く半径 `reach`・火が付く瞬間の光 `ignite`（`ignite-len`・`ignite-radius`。飛び火にも小さく）と画面の揺れ `ignite-shake`（既定 0）・灰 `ash`（`ash-life`・`ash-color`・`ash-size`・`ash-rise`）。どれも 0 でなし。透明でも使える（陽炎は透けた所の下のものを揺らさない）
  - **燃え方の型:** `--effect-fire-style paper` で紙が燃える見た目（前線の先が広く茶に焦げ、細く光る縁が進み、焦げた縁のすぐ後ろで下のものが現れる。飛び火なし・炎は小さく・灰は多め）。型は書かなかった `--effect-fire-*` の既定を紙の組にするだけで、書いた値が優先する（`--effect-fire-style paper --effect-fire-flame 0.8` など）。焦げの濃さと色は `--effect-fire-scorch`・`--effect-fire-scorch-color`
  - **動画の層:** 入力と `--effect-under` に動画（`.mp4`・`.mov`・`.m4v`）を使える（画像と混ぜてよい）。燃やす側の動画は流れながら燃え、下の動画は現れた所から流れる。描く絵（SVG）は入力の動画の `--effect-video-start` の秒のコマから。層 0 が入力・層 k が k 番目の `--effect-under` で、層ごとの値はカンマで: どの秒から `--effect-video-start`・いつから流すか `--effect-video-from start|reveal`（既定 `reveal` は見え始めてから）・足りないとき `--effect-video-end loop|stop`（`hold` も `stop` と同じ）。音は `--effect-video-audio none|follow|層の番号`（既定 `none`。`follow` は燃え継ぐのに合わせて層から層へ音が移る。音量 `--effect-video-volume`・`--effect-video-audio-fade-in`・`fade-out`・`curve`・`xfade`。透明とは使えない）。例: `kasane top.mp4 out.svg -q draft --effect fire.mp4 --effect-type wildfire --effect-under bottom.mp4 --effect-fire-spread 15 --effect-video-audio follow`
  - **音の差し込みと合図の表:** 既定は音なし。自分の音のファイルを `--effect-fire-se 種類=ファイル[@倍率],…` で差し込む（部品箱の `--parts-se` と同じ書き方。倍率 0〜2）。`ignite`（段の火）・`spot`（飛び火）・`peak`（いちばん燃えている時）・`end`（段の終わり。最後の段の終わりは動画の終わりなので鳴らない）は 1 回鳴らし、`burn` は燃えている間ずっと繰り返して、大きさを燃えている広さに合わせる（`--effect-fire-se-follow 0` で一定）。値は `--effect-fire-se-volume`・`se-follow`・`se-xfade`・`se-fade-in`・`se-fade-out`。動画の層の音と一緒なら足して鳴る。透明とは使えない。例: `--effect-fire-se burn=fire_loop.wav,ignite=match.wav@0.8`。`--effect-fire-cues on` で `{動画の名前}.cues.txt`（火・飛び火・いちばん燃えている時刻・段の終わり。部品箱の合図の表と同じ形）を書く（透明でも書ける）
  - **燃える速さ:** `--effect-fire-spread 秒`（3〜55）で燃え広がる時間を決めます。長いほどゆっくり燃えます。`--effect-len` を付けなければ、長さを「火が付くまで + 燃え広がる + 終わり」に合わせます（例: `--effect-fire-spread 25` で 30.5 秒）。付けなければ、燃え広がる時間は長さから決まります（既定 15 秒で 9.5 秒）
  - 風: `--effect-wind 度`（既定 90 = 上へ）の向きの風下へ速く広がり、炎・煙・火の粉が傾きます。強さは `--effect-fire-bias`。炎の色は `--effect-color`（既定 `ff8c28`。芯は明るい成分ほど白へ寄せる）。火の粉の量は `--effect-amount` と `--effect-fire-sparks`
  - 値は全部 `--effect-fire-*` で変えられます（部品箱の `--parts-hype-*` と同じ形。一覧と範囲・既定は `kasane -h effect-fire`）: `spread`（燃え広がる時間）・`hold`（火が付くまで）・`fuel`（むら。0 で丸く）・`patch`（むらの大きさ）・`bias`（風の強さ）・`spots`（飛び火の数）・`rough`（前線のぎざぎざ）・`heat`（焦げ）・`burn`（燃える長さ）・`char`（炭の長さ）・`fade`（崩れる長さ）・`flame`（炎の高さ。0 でなし）・`smoke`（煙の量。0 でなし）・`sparks`（火の粉。0 でなし）・`char-color`（炭の色）・`smoke-color`（煙の色）・`ground`（`wildfire-away` の地の色）
  - 長い辺 1280 で描きます（写真は元の解像度から、描いた絵は図形を拡大して描き直す）。1280×966 の 15 秒で、描くのと合わせて 6 秒ほど（Apple M4）
- **色:** `--effect-color rrggbb,…`。散る族は図形の塗りの色（SVG の `fill`）との差が 48 以内のもの。半透明の図形の塗りの色は、写真の見た目より明るい・濃い側に振れます。紙吹雪と蝶の色は、付けなければ写真から取ります（鮮やかな色を多い順に 6 色まで）
- **風の向き:** `--effect-wind 度`（0 右へ・90 上へ・180 左へ・270 下へ）。既定は種類ごと（桜 180・雪 200・雨 250・流れ星 210 など）。風を使わない種類に付けても誤りにはせず、「使わない指定」と知らせます（量も同じ）
- **量:** `--effect-amount 倍率`（0.1〜5。既定 1）。`sakura`・`petals`・`leaves` は `--effect-count 枚数`（1〜10000）で、画面の中に同時に出ている花びら・葉の枚数の平均を指定できます（作って数え、合うまで倍率を直す。知らせに「同時に平均 X 枚」と出る）。**長さ:** `--effect-len 秒`（10〜60。既定 15。野火の既定は、燃え継ぐ段の数 × 15 で、`--effect-fire-spread` を書けばその時間に合わせた長さ）。散り方は `--seed` で変わります（描く図形も少し変わります）
- **背景を暗くする:** `--effect-dim 割合`（0〜1。既定 0）。光る族は暗い所で映えるので、明るい写真では `--effect-dim 0.5` ほどを付けてください。雪・雨も明るい写真では見えにくくなります
- **雷:** 画面全体が一瞬明るくなります。光に敏感な人のために、どの 1 秒にも明滅は 3 回までにしています
- **大きさ:** 画面（余白を含む）の長い辺が 1920 までの大きさで書きます。入力が描く大きさ（長い辺 800）より大きければ、背景は元の解像度から作ります（元の絵を直接渡すとくっきりします）。`--aspect 9:16` などで画面の比を変えると、余白はぼかした絵で埋まり、降るものは余白にも出ます
- 背景は作風の下ごしらえの前の写真です（作風を付けても背景は写真のまま。種の色は作風の後の色）。図形を使わない種類でも SVG は描きます（`-q draft` で速く描いても動画は同じ）
- 1 枚で描くときだけ使えます（`--layers`・`--morph` とは一緒に使えません）。`--movie`・`--quiz`・`--parts` とは一緒に書けます。層ごとの演出は、層の設定の `effect=` で層を順に描く動画に付けます（README の「層を順に描く動画」）
- **透明で書き出す:** `--effect-alpha`（`--effect` は `.mov`）。写真を入れず、エフェクトだけを透明付きの ProRes 4444 で書きます。編集ソフトで写真や人物の層と重ねれば、空を人物の後ろに、雪を前後に、といった重ね方ができます。散る・降る・光る族と `sway`・`motion`・砂・野火で使えます（`mirage`・`ripple` と、竜巻・黒い穴の崩す族は写真ごと動かすので使えません）
  - **`sway`・`motion`:** 描いた絵は今と同じで、描く所（入力の不透明な所・`--region` の内）の外が透明です。縁は重みを不透明度にします
  - **砂（`sand`・`sand-away`）:** 写真は入り、崩れた所が透明になります（崩れる写真・砂粒・光る縁だけ）。下に現れるもの（描いた絵・暗い地）は入らないので、編集ソフトで好きな絵や動画を下に置きます。描いた絵を置くなら PNG にして、知らせの位置・大きさで置いてください。絵が流れるときは下のものは流れないので、付けないときと同じ絵にするなら `--effect-slide none` にします
  - **野火（`wildfire`・`wildfire-away`）:** 未燃の写真・焦げ・炎・炭は不透明、燃え尽きた所は透明、崩れる途中・煙は半透明です。下のものは入りません。重ね方は通常です。火の粉の光（加算）は、燃え尽きた所の上では付けないときより少し暗く見えます
  - 画面の大きさと絵の置き場所は付けないときと同じで、知らせに「絵は左上 (x, y) に 幅×高さ」と出ます。`--aspect` の余白も透明です（ぼかした絵は入りません）
  - 重ね方: 半透明の種類（散る族・降る族・月・虹・蝶）は**通常**で重ねます。光を足すだけの種類（`embers`・`fireflies`・`aurora`・`meteor`・`meteor-shower`・`lightning`・`sparkle`・`stars`・`sun`）は**加算**で重ねると、付けないときと同じ明るさになります（通常で重ねると、明るい写真の上では光が弱く見えます）
  - `--effect-dim` は黒い半透明の膜として入ります（通常の重ね方でだけ効きます）
  - 透明は straight（透明を掛けない色）です。縁が白く飛ぶ・黒ずむときは、編集ソフトの素材の設定で straight を選んでください
  - ProRes は大きく、縦長 1016×1804 の 15 秒で、雪 105MB ほど。かかる時間は付けないときとほぼ同じです
- 作るのにかかる時間は、1016×766 の 15 秒で 5 秒ほど、縦長 1016×1804 の 60 秒で 11 秒ほど（`-q low`）。崩す族は図形 44,391 枚（`-q normal`）でも描く時間を含めて 30 秒ほど
