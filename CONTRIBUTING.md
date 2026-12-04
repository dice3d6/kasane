# 寄稿の手引き / Contributing

日本語 | [English](#english)

## 日本語

issue・プルリクエストは日本語でも英語でもかまいません。

### README

- README は日本語の `README.md` が正で、英語版の `README.en.md` はその訳です。食い違ったときは日本語版に従います
- `README.md` を直したら、同じコミット（または同じプルリクエスト）で `README.en.md` も直してください。英語が苦手なら、日本語版だけ直して、プルリクエストにその旨を書いてもらえればかまいません。日本語が書けなければ、英語版だけ直して、プルリクエストにその旨を書いてください（日本語版はこちらで直します）
- 日本語版が合っていて、英語の訳だけが誤っているときは、`README.en.md` だけ直してかまいません
- `docs/` の文書も同じです。`docs/名前.md` が正で、`docs/名前.en.md` がその訳です
- 変更の記録 `CHANGELOG.md`（正）と `CHANGELOG.en.md`（訳）も同じです
- この `CONTRIBUTING.md` も同じで、日本語の節が正です。直すときは両方の節を直してください

### コード

- 開発と確かめは macOS で行います。`scripts/` の道具は macOS 専用です
- 中身は Rust の標準ライブラリだけで書いています。外部の crate は足さないでください
- OS に頼る所（絵の読み込み・文字・動画・音）は `platform/swift/` の Swift の層に置き、Apple の枠組みだけを使います。Swift の層は読み書きだけをします。何をどう描くかを決める処理は Rust の側に置きます
- コードは rustfmt の形にそろえていません。`cargo fmt` や保存時の整形をかけず、周りの書き方に合わせてください
- コメント・ヘルプにある `GDR-XXX-NNN` は作者の手元にある設計の記録の番号で、公開していません。読み飛ばしてかまいません
- 送る前に `cargo build --release` と `cargo test` を通してください
- 振る舞いを変えない整理は、直す前のコミットで `cargo build --release` → `scripts/golden.sh save`、直した後に `cargo build --release` → `scripts/golden.sh check` の順に走らせて、出力が変わらないことを確かめてください（`golden.sh` は自分ではビルドせず、そのときの `target/release/kasane` を使います）
- 画質に関わる変更は、`scripts/quality.sh` で描いた結果の PSNR を前後で比べてください（手順は `README.md` の「画質を測る（開発）」）

### 素材

- 外の素材（見本の絵・フォント・音・コードの断片）を入れるときは、ライセンスの条件を確かめてください。`MIT OR Apache-2.0` と合わないものは入れません
- 他人が権利を持つ絵や写真（漫画・アニメ・ゲームの絵、macOS の壁紙など）や、権利のはっきりしないものを、見本に使わないでください。画質を測るための基準の絵（`scripts/mk_photo.sh`）とその模写も、リポジトリには入れません。見本には `examples/` の絵か、自分で権利を持つ絵を使ってください

### ライセンス

寄稿のライセンスは、`README.md` の「ライセンス」の節の「寄稿」にある文のとおりです（`MIT OR Apache-2.0` のデュアル）。

---

## English

Issues and pull requests may be written in Japanese or English.

### README

- The Japanese `README.md` is the primary version, and `README.en.md` is its translation. If the two differ, the Japanese one is correct
- When you change `README.md`, update `README.en.md` in the same commit (or the same pull request). If you are not comfortable writing English, change only the Japanese version and say so in the pull request. If you cannot write Japanese, change only the English version and say so in the pull request (the author will update the Japanese version)
- If the Japanese version is correct and only the English translation is wrong, you may change only `README.en.md`
- The same applies to the documents in `docs/`: `docs/NAME.md` is primary and `docs/NAME.en.md` is its translation
- The same applies to the change log: `CHANGELOG.md` is primary and `CHANGELOG.en.md` is its translation
- The same applies to this `CONTRIBUTING.md`: the Japanese section is primary. When you change it, update both sections

### Code

- Development and checks are done on macOS; the tools in `scripts/` are macOS only
- The core is written with the Rust standard library only. Do not add external crates
- Anything that depends on the OS (reading images, text, video, sound) goes in the Swift layer under `platform/swift/`, which uses Apple frameworks only. The Swift layer only does the I/O; anything that decides what or how to draw belongs on the Rust side
- The code is not formatted with rustfmt. Do not run `cargo fmt` or format on save; follow the style of the surrounding code
- The `GDR-XXX-NNN` numbers in comments and the help are numbers of the author's private design records, which are not published. You can ignore them
- Before sending a change, make sure `cargo build --release` and `cargo test` pass
- For refactoring that should not change behavior, run `cargo build --release` then `scripts/golden.sh save` on the commit before your change, and `cargo build --release` then `scripts/golden.sh check` after your change, and confirm the output is unchanged (`golden.sh` does not build by itself; it uses the current `target/release/kasane`)
- For changes that affect image quality, compare the PSNR of the drawn result before and after with `scripts/quality.sh` (see "Measuring quality (development)" in `README.en.md`)

### Materials

- Before adding outside materials (sample images, fonts, sounds, code snippets), check their license terms. Do not add anything that is not compatible with `MIT OR Apache-2.0`
- Do not use artwork or photos owned by others (manga, anime, game art, macOS wallpapers, etc.), or anything whose rights are unclear, as samples. The reference images for measuring quality (`scripts/mk_photo.sh`) and copies drawn from them are not added to the repository either. Use the images in `examples/` or images you hold the rights to

### License

Contributions are licensed as stated under "Contributing" in the License section of `README.en.md` (dual licensed, `MIT OR Apache-2.0`).
