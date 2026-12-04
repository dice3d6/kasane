# 寄稿の手引き / Contributing

日本語 | [English](#english)

## 日本語

### README

- README は日本語の `README.md` が正で、英語版の `README.en.md` はその訳です。食い違ったときは日本語版に従います
- `README.md` を直したら、同じコミット（または同じプルリクエスト）で `README.en.md` も直してください。英語が苦手なら、日本語版だけ直して、プルリクエストにその旨を書いてもらえればかまいません
- この `CONTRIBUTING.md` も同じで、日本語の節が正です。直すときは両方の節を直してください

### コード

- 中身は Rust の標準ライブラリだけで書いています。外部の crate は足さないでください
- OS に頼る所（絵の読み込み・文字・動画・音）は `platform/swift/` の Swift の層に置き、Apple の枠組みだけを使います。Swift の層には判断を持たせません
- 送る前に `cargo build --release` と `cargo test` を通してください
- 振る舞いを変えない整理は、`scripts/golden.sh save` を直す前に、`scripts/golden.sh check` を直した後に走らせて、出力が変わらないことを確かめてください
- 画質に関わる変更は、`scripts/quality.sh` で描いた結果の PSNR を前後で比べてください

### 素材

- 外の素材（見本の絵・フォント・音・コードの断片）を入れるときは、ライセンスの条件を確かめてください。`MIT OR Apache-2.0` と合わないものは入れません
- 版権のある絵（漫画・アニメ・ゲームの絵など）や、権利のはっきりしない写真を見本に使わないでください。見本には `examples/` の絵か、自分で権利を持つ絵を使ってください

### ライセンス

送ってもらった寄稿は、別の定めを明示しない限り、`MIT OR Apache-2.0` で取り込みます（`README.md` の「ライセンス」の節）。

---

## English

### README

- The Japanese `README.md` is the primary version, and `README.en.md` is its translation. If the two differ, the Japanese one is correct
- When you change `README.md`, update `README.en.md` in the same commit (or the same pull request). If you are not comfortable writing English, change only the Japanese version and say so in the pull request
- The same applies to this `CONTRIBUTING.md`: the Japanese section is primary. When you change it, update both sections

### Code

- kasane is written with the Rust standard library only. Do not add external crates
- Anything that depends on the OS (reading images, text, video, sound) goes in the Swift layer under `platform/swift/`, which uses Apple frameworks only. The Swift layer makes no decisions of its own
- Before sending a change, make sure `cargo build --release` and `cargo test` pass
- For refactoring that should not change behavior, run `scripts/golden.sh save` before your change and `scripts/golden.sh check` after it, and confirm the output is unchanged
- For changes that affect image quality, compare the PSNR of the drawn result before and after with `scripts/quality.sh`

### Materials

- Before adding outside materials (sample images, fonts, sounds, code snippets), check their license terms. Do not add anything that is not compatible with `MIT OR Apache-2.0`
- Do not use copyrighted artwork (manga, anime, game art, etc.) or photos whose rights are unclear as samples. Use the images in `examples/` or images you hold the rights to

### License

Unless you explicitly state otherwise, contributions are accepted under `MIT OR Apache-2.0` (see the License section of `README.en.md`).
