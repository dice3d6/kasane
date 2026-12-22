# kasane (重ね, "layering")

[日本語](README.md) | English. The Japanese README is the primary version; if the two differ, the Japanese one is correct.

kasane is a **generative art** tool: it produces pictures from fixed procedures and random numbers. It recreates an image by layering tens of thousands of semi-transparent rotated ellipses (the default), triangles, or rectangles, and writes the result as SVG. It was inspired by the way players of the Forza racing games paint pictures onto car bodies by layering shapes. Its field is **non-photorealistic rendering (NPR)**, the area of computer graphics that, instead of showing photos or illustrations realistically as they are, renders them in styles such as illustration, pointillism, mosaic, or geometric shapes. kasane helps with making works in techniques like these:

- **Reconstruction with shapes:** It rebuilds a picture by layering ellipses, triangles, and rectangles. With styles (`--style`) it can also draw low poly (`lowpoly`), mosaic (`mosaic`), pointillism (`pointillism`), oil-painting brushwork (`brush`), stained glass (`stainedglass`), and more
- **Image mosaic / typographic portrait:** It rebuilds a picture out of digits and characters. You can layer digit shapes (`--shape digit`, including placing them in the order of pi with `--digit-order pi`), place characters in the order of your own text or lyrics (`--digit-order-text`, including a text block readable in the finished image and a typographic portrait that fills the grid with text), line digits or characters up on a grid (`--digit-grid`, `--digit-chars`), trace outlines with line characters as line AA (`--style aa`), or make a screen of 0s and 1s (`--style binary`) (see [docs/glyphs.en.md](docs/glyphs.en.md))
- **Motion and staging:** It makes a [sculpture](#sculpture---orbit) that lines up the shapes of two pictures in depth, a [tossing video](#tossing-video---toss) in which the same fragments fly from picture to picture, [a picture drawn by a song](#a-picture-drawn-by-a-song---song), and [a breathing still picture](#a-breathing-still-picture---breathe), and turns the drawing process, a [quiz](#quiz), a [parts box](#parts-box-video), and [effects](#effects) (wildfire, sand, tornado, and more) into videos. It can also draw the picture split into layers (background, person, objects in front, and so on) and make a preview with mouse-driven parallax or a camera video (see [Splitting into layers and moving them](#splitting-into-layers-and-moving-them))

Samples (SVGs, styles, and videos drawn from a single picture, with their commands) are in [examples/index.html](examples/index.html) (clone the repository and open `examples/index.html` in a browser).

**How it works:** Each time it places a shape, it searches for the ellipse (position, size, orientation) that most reduces the difference from the original picture. Once the shape is fixed, its color can be computed, so only the shape is searched. Candidates are placed where the current difference is large; it starts with large shapes and quickly moves to fine ones. Shapes that do not overlap are searched at the same time, so it gets faster in proportion to the number of cores.

The default settings aim for a quality that can be viewed as a faithful copy of the original picture (long side 800px, about 45,000 shapes; about 23 seconds on an Apple M4 (10 cores), and the SVG is about 4MB. It accounts for how much of each pixel a shape's edge covers, so it matches the result as rendered in a browser. With fewer cores it is correspondingly slower; with 1 core it takes several times longer).

**This is a tool for macOS and iOS.** It can be used as a command on macOS, and as a library from iOS and macOS apps. The core is written using only the Rust standard library (no external crates). Image loading, text, video export, and audio reading and writing are delegated to a small Swift layer that uses the macOS and iOS frameworks (the same layer can be used from iOS and macOS apps).

- [Getting started (from clone to running)](#getting-started-from-clone-to-running)
- [Requirements](#requirements)
- [Installation](#installation)
- [Usage](#usage)
- [Quality levels](#quality-levels)
- [Styles](#styles)
- [Video](#video)
- [Quiz](#quiz)
- [Parts box video](#parts-box-video)
- [Effects](#effects)
- [Transparent images and early stopping](#transparent-images-and-early-stopping)
- [Splitting into layers and moving them](#splitting-into-layers-and-moving-them)
- [Shape types](#shape-types)
- [Tools (`scripts/`)](#tools-scripts)
- [Good fits and poor fits](#good-fits-and-poor-fits)
- [Measuring quality (development)](#measuring-quality-development)
- [Structure and iOS (development)](#structure-and-ios-development)
- [Contact](#contact)
- [License](#license)

## Getting started (from clone to running)

The steps on macOS (Apple Silicon) from getting the code to drawing your first picture.

1. **Install the tools** (first time only)

   ```sh
   xcode-select --install                                          # Swift compiler (not needed if Xcode is installed)
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh  # Rust (rustup; if already installed, rustup update)
   ```

2. **Get it and build it** (about 30 seconds)

   ```sh
   git clone https://github.com/dice3d6/kasane.git
   cd kasane
   cargo build --release            # the result is target/release/kasane
   ./target/release/kasane --version
   ```

   To build a particular version, choose its tag first, such as `git checkout v1.0.0` (changes in each version are in [CHANGELOG.en.md](CHANGELOG.en.md)).

3. **Draw the sample picture** (a few seconds)

   ```sh
   ./target/release/kasane examples/in_00.jpg out.svg -q low
   open -a Safari out.svg           # open the SVG in a browser (Chrome and others work too)
   ```

   `-q low` is the level for quick tries. Without it, the picture is drawn at the default quality (about 20 seconds).

4. **Try styles and videos too**

   ```sh
   ./target/release/kasane examples/in_00.jpg poster.svg --style poster
   ./target/release/kasane examples/in_00.jpg quiz.svg -q low --quiz quiz.mp4 \
     --title "What pattern is this?" --answer "Pink flowers"
   open quiz.mp4
   ```

5. **Make it callable from anywhere** (optional): `cargo install --path .` lets you call it as `kasane`.

From here, see the samples page [examples/index.html](examples/index.html) (styles and videos with their commands) and `kasane -h` (a guide to what you can make and the options). For your own photo, replace `examples/in_00.jpg`. Before publishing what you make, see [Rights to check before publishing](#rights-to-check-before-publishing) (source images, fonts, music, and so on).

## Requirements

- Built for macOS and iOS. The command runs on macOS (tested on Apple Silicon); on iOS it is used as a library from an app (see "Structure and iOS" below)
- A recent stable Rust (tested with 1.99; edition 2024)
- On macOS, the Swift compiler (Xcode or the Command Line Tools; `xcode-select --install`). `build.rs` links the Swift layer in `platform/swift`
- Platforms other than macOS and iOS are not supported. It can be built, but it can only read BMP, and video, quiz, and parts box videos are not available

## Installation

```sh
cargo build --release          # target/release/kasane
cargo install --path .         # make it callable as kasane from anywhere
```

Check the version with `kasane --version`. Changes in each version are in [CHANGELOG.en.md](CHANGELOG.en.md) (each version can be referred to by its `vX.Y.Z` tag).

## Usage

```sh
# Input can be BMP, JPEG, PNG, HEIC, etc. (non-BMP files are read with macOS ImageIO; orientation is corrected and colors converted to sRGB)
kasane in.jpg out.svg

# Choose the accuracy by level (draft, low, normal, high, max; default normal)
kasane in.jpg out.svg -q low        # about 3 seconds
kasane in.jpg out.svg --draft       # alias for -q draft (under 1 second)

# Also write the drawing process as an MP4 video (about 11 seconds)
kasane in.jpg out.svg --movie out.mp4

# Draw each frame of a video with shapes, going from a coarse picture to a gradually sharper one
kasane in.mp4 out.svg --video out.mp4

# A 0/1 screen (0s and 1s arranged in a digit grid). Embed a message and read it back
kasane in.jpg out.svg --style binary --digit-message "かさね"
kasane --digit-read out.svg

# Choose a style (poster, low poly, placeholder image, etc.)
kasane in.jpg out.svg --style poster
kasane in.jpg out.svg --colors 5                      # pick 5 colors from the picture and draw with only those
kasane in.jpg out.svg --palette 1e1817,b8957b,f2e8d5  # specify the colors (without #)

# A quiz staging video (about 21 seconds)
kasane in.jpg out.svg --quiz quiz.mp4 --title "この人は誰でしょう？" --answer "正解は〇〇さん"

# Make a portrait (9:16), square (1:1), or 4:5 video for social media (the margins are filled with a blurred picture)
kasane in.jpg out.svg --quiz quiz.mp4 --aspect 9:16

# Also write an intermediate SVG every 5000 shapes
kasane in.jpg out.svg -e 5000

# Draw with triangles (low-poly look; a bit faster than ellipses, and the SVG is smaller)
kasane in.jpg out.svg --shape triangle
```

Files to read and files to write are checked before drawing. The output must be `.svg` (it cannot write to `/dev/null` and the like), videos must be `.mp4` (`.mov` is also allowed with `--effect-alpha` and `--movie`), and `--preview` must be `.html`. If an output is the same as a file being read (the input, a text file, etc.), if two outputs are the same (including differences only in `./` or letter case), or if an output folder or an input file does not exist, it stops without drawing. The segment table `NAME.txt` and the cue table `NAME.cues.txt` written next to a parts box video are also compared. Giving the same option twice is an error (a value from an `--args` file cannot be overridden on the command line either; the options that can be given any number of times are `--effect-under`, `--effect-at`, `--effect-sway`, `--effect-motion`, `--parts-finale-text`, and `--parts-script`). On an error, it prints only a one-line error and a pointer to `kasane -h`; the usage from `kasane -h` is printed to standard output (you can read it with `kasane -h | less`).

When the long side of the input exceeds 800, it is shrunk to 800 for evaluation (change this with `-s`). The SVG is displayed at the original picture's size. The settings needed to recreate it (version, input file name, options) are written into the SVG's `<metadata>`.

These are the main options. The options for videos, the parts box, effects, and digit shapes are in their own sections, and `kasane -h` prints a short guide, `kasane -h toss` (with a topic name) prints every option of that feature, and `kasane -h all` prints the full list.

| Option | Meaning | Default |
|---|---|---|
| `-n, --shapes N` | Number of shapes to search (the number placed is slightly smaller by those discarded due to overlap; 1–1000000) | 45000 |
| `-e, --every N` | Also write an intermediate SVG every N shapes (`output_N.svg`; up to 1000 intermediate SVGs) | none |
| `-s, --size N` | Size for evaluation and output (pixels on the long side; up to 8192). Larger is finer and slower (8192 uses about 5.5 GB of memory) | the smaller of the input's long side and 800 |
| `-a, --alpha A` | Shape opacity | 0.5 |
| `-k, --searches K` | Number of searches per shape (up to 1024). More is better and slower | 4 |
| `--batch M` | Number of shapes searched at once (up to 1024). Only non-overlapping ones are placed (the result depends on M) | 16 |
| `--pow P` | How shape size changes over time. Larger values get fine sooner | 12 |
| `--seed N` | Random seed (same version, same environment, and same settings give the same result regardless of `-j`) | 0 |
| `-j, --threads N` | Number of threads (up to 1024). The result does not change, only the speed | number of CPUs |
| `--frame-threads N` | Number of threads that draw video frames (the parts-box video, etc.). The result does not change | same as `-j` |
| `--frame-memory SIZE` | Upper limit of working memory for drawing video frames (`512m`, `1g`, ...; 1m to 1t). Fewer frame threads are used to stay under it (the result does not change) | `1g` |
| `-V, --version` | Print the version (e.g. `kasane 1.0.0`) | — |
| `-q, --quality LEVEL` | Quality level (table below). The level's multiplier is applied to `-n` and to a layer's `n` | `normal` |
| `--draft` | Alias for `-q draft` | — |
| `--movie FILE.mp4` | Also write a video of the drawing process (with `.mov`, outside the drawn area is transparent; with `--layers`, one video that paints the layers from back to front; see "Video" below) | none |
| `--quiz FILE.mp4` | Also write a quiz staging video (see "Quiz" below) | none |
| `--title TEXT` / `--answer TEXT` | The quiz title and answer. In a parts box video (`--parts`), shown in the margin around the picture (`"top line\|bottom line"` for 2 lines; above and below the picture in landscape, in a band above the picture in portrait) | 「これは何でしょう？」 / none |
| `--aspect W:H` | Screen aspect ratio of videos (`--movie`, `--quiz`, `--camera`, `--morph`, `--effect`, `--orbit`, `--toss`, `--song`, `--breathe`) (1:3 to 3:1). The picture is not enlarged and is centered; the margins are filled with a blurred picture. For `--parts`, `9:16` (default) or `16:9` (landscape 1280×720) | the picture's shape |
| `--camera FILE.mp4` | A camera video that pans sideways according to layer depth and slowly zooms in (about 8 seconds; use with `--layers`) | none |
| `--anim FILE.mp4` | A video of layer motion (blinking, nodding) (6 seconds; use with `--layers`; see "Splitting into layers and moving them" below) | none |
| `--morph FILE.mp4 --to B` | A video in which the shapes move and change from the input picture to picture B (6 seconds; see "Morphing" below) | none |
| `--toss FILE.mp4 --toss-to B,C…` | A tossing video. One set of fragments flies and lands as the input picture, then B, C, and so on (see "Tossing video" below) | none |
| `--orbit FILE.mp4 --orbit-to B` | A sculpture video. The camera circles a cloud of shapes that shows the input picture from the front and picture B from behind (see "Sculpture" below) | none |
| `--song FILE.mp4 --song-music MUSIC` | A video drawn by a song. Shapes appear with the sound of the music, and the picture is complete when the song ends (see "A picture drawn by a song" below) | none |
| `--breathe FILE.mp4` | A breathing still picture. Loops several drawings of the same picture that differ only in the random seed (see "A breathing still picture" below) | none |
| `--preview-mode mouse\|scroll` | How the preview is driven (see "Splitting into layers and moving them" below) | `mouse` |
| `--style NAME` | Style (see "Styles" below). Explicitly given options take precedence | none |
| `--colors N` | Pick N colors (2–64) from the picture and choose shape colors from among them | none |
| `--palette COLOR,…` | Choose shape colors from the given colors (`rrggbb` values separated by commas) | none |
| `--shape KIND` | Shape kind. `ellipse`, `triangle`, and `rect` separated by commas (`mix` means all 3). `digit` is the shape of digits (alone only; see "Digit shapes" below) | `ellipse` |
| `--region FILE` | Area to draw (a polygon or a black-and-white image). Nothing is drawn outside it, and the SVG is clipped too | whole picture |
| `--holes FILE` | Holes (a polygon or a black-and-white image). They are filled with the surrounding colors before drawing | none |
| `--fill h\|v\|s` | How holes are filled (`h`: blend from left and right / `v`: copy from below / `s`: smooth from the surroundings). See "Splitting into layers and moving them" for how to choose | `h` |
| `--grow N` | Width by which holes are expanded (in original picture pixels), so the fill colors are not taken from outline strokes | 3 |
| `--layers FILE` | Layer settings file. Layers are drawn in order, and one combined SVG plus one SVG per layer are written | none |
| `--preview FILE` | Write an HTML file for viewing the layers stacked and moving (use with `--layers`) | none |
| `--args FILE` | Options file. The words written in it are inserted at that position (below) | none |

**Options file (`--args`):** You can write a long command into a file and use it as `kasane --args e.args`. It can be given any number of times and mixed with options written directly on the command line.

```text
# e.args (from a # at the start of a word to the end of the line is a comment; one option per line is recommended)
examples/in_00.jpg
out.svg
--shape digit
-n 2500
--digit-order-file e.txt
--digit-order-file-as digits
--parts out.mp4
--parts-ui stream
--parts-stream-mark-color "#ff3b30"   # enclose values starting with # in quotes (otherwise they are comments)
--parts-finale-text "当ててみて！"
```

- Words are split the same way as in a staging script (separated by whitespace; enclosing in `"…"` makes whitespace part of the word; escapes inside are `\"` and `\\`; a leading BOM is skipped). Quotes do not span lines
- It is treated the same as writing on the command line. Giving the same option twice is an error, so a value in the file cannot be overridden on the command line (edit the file instead)
- Relative paths in the file are resolved from the current working directory, not from the file (since the file is a copy of a command). A `~/` at the start of an unquoted word is expanded from `HOME` (`"~/…"` is not expanded; in an app, `HOME` is inside the sandbox)
- `--args` inside the file is an error (no nesting). `--digit-read` cannot be written in an options file. JSON and YAML are not read

## Quality levels

Values for the reference photo (800×450) on an Apple M4 (10 cores). Quality is the PSNR of the drawn result (`scripts/quality.sh`).

| Level | Size | Shapes (multiplier) | `-k` | `--batch` | Time | Quality | SVG |
|---|---|---|---|---|---|---|---|
| `draft` | 220 | 2250 (1/20) | 4 | 4 | 0.7 s | 26.5dB | 0.2MB |
| `low` | the smaller of the input and 800 | 11250 (1/4) | 1 | 16 | 3 s | 34.3dB | 1.0MB |
| `normal` (default) | same as above | 45000 (1) | 4 | 16 | 23 s | 41.8dB | 4.0MB |
| `high` | same as above | 90000 (2) | 4 | 16 | 40 s | 45.6dB | 8.1MB |
| `max` | same as above | 135000 (3) | 8 | 16 | 2 min | 47.9dB | 12MB |

- Specifying `-s`, `-k`, or `--batch` takes precedence over the level's value. For the number of shapes, `-n` (and `n` in the layer settings) is read as the count at `normal`, and the level's multiplier is applied (`-q high -n 1000` gives 2000 shapes)
- The SVG's `<metadata>` records the values after the multiplier is applied (`n`, `size`, `searches`, `batch`) and `quality`. To recreate the same SVG, pass `-s`, `-n`, `-k`, and `--batch` with those values, without `-q`

## Styles

Values for the reference photo (800×450) on an Apple M4.

| `--style` | Look | Setup | Time | SVG |
|---|---|---|---|---|
| `poster` | Poster look with flat color areas | ellipses, 6 colors, opaque, 4500 shapes | 5 s | 0.36MB |
| `woodcut` | 3-color woodblock print look | triangles, 3 colors, opaque, 4500 shapes | 5 s | 0.27MB |
| `lowpoly` | Low-poly look with triangular faces | triangles, opaque, 600 shapes | 4 s | 17KB |
| `mosaic` | Mosaic look with rectangular strokes | rectangles, opaque, 800 shapes | 4 s | 38KB |
| `abstract` | Abstract painting look with large ellipses | ellipses, semi-transparent, 225 shapes | 2 s | 21KB |
| `brush` | Brush-stroke look (oil painting look). Long thin strokes follow the waves on the sea and the ridgelines on mountains | ellipses, elongation 6 or more, thickness 2.5 or more, opacity 0.8, 1500 shapes | 5 s | 92KB |
| `icon` | Flat colors, few shapes (for logos and icons) | ellipses and triangles, 4 colors, opaque, 900 shapes | 3 s | 40–45KB |
| `placeholder` | A placeholder image of a few KB (shown on the web until the image loads) | ellipses, evaluated at 64px, 60 shapes | under 0.1 s | 6KB |
| `sketch` | Line drawing / pen drawing | lines extracted from the photo, white and black, long thin strokes, 3000 shapes | 7 s | 0.23MB |
| `pencil` | Pencil sketch | only dark areas kept on white paper, thin dark-gray strokes layered lightly, 6000 shapes | 4 s | 0.48MB |
| `pointillism` | Pointillism | saturation boosted, only small round dots, opaque, 6000 shapes | 2 s | 0.48MB |
| `watercolor` | Watercolor (layered washes of light color, white paper) | saturation slightly boosted and blurred, ellipses with opacity 0.3, 600 shapes | 10 s | 26KB |
| `mono` | Black-and-white photo | converted to brightness only, same count as the default | 25 s | 4MB |
| `sepia` | Old-photo look | converted to sepia, same count as the default | 25 s | 4MB |
| `blueprint` | Blueprint (white lines on blue) | lines extracted from the photo, blue and white, long thin strokes, 3000 shapes | 8 s | 0.23MB |
| `chalk` | Chalk drawing on a blackboard (white lines on dark green) | lines extracted from the photo, dark green and white, semi-transparent strokes, 3000 shapes | 5 s | 0.24MB |
| `popart` | Pop art (5 loud colors) | saturation boosted, 5 colors (pink, yellow, blue, black, white), opaque, 4500 shapes | 5 s | 0.36MB |
| `comic` | Comic / anime look (flat colors and black outlines) | lines burned into the photo, 7 colors, opaque, 4500 shapes | 6 s | 0.37MB |
| `stainedglass` | Stained glass (vivid colored glass and lead frames) | saturation boosted, triangles, 10 colors, opaque, 800 shapes, dark lines on shape edges (SVG only; not in videos) | 4 s | 30KB |
| `colorpencil` | Colored pencil (colored strokes layered on white paper) | pushed toward white paper while keeping the original colors, long thin strokes layered lightly, 3500 shapes | 4 s | 0.28MB |
| `pixelart` | Pixel art (grid-aligned square colors, dot art) | long side divided into 64 cells, grid-aligned rectangles, 16 colors, opaque, 3000 shapes | 3 s | 0.13MB |
| `binary` | 0/1 screen (0s and 1s neatly arranged on black, with the picture emerging through color) | digit grid of 96 columns, 0 and 1 (Menlo-Bold), error-diffusion dithering, opaque, evaluation 960 | 0.1 s | 0.39MB |
| `aa` | Line AA (traces outlines with line characters; also to text with `--digit-text`) | converted to line art, character grid of 60 columns, the best-matching characters from the full-width space and `／＼｜＿ー（）ノ丶ヽ〉〈⌒` (HiraginoSans-W3), white and ink, evaluation 1200 | 0.2 s | 0.14MB |
| `neon` | Neon (glowing colored lines on a dark ground) | lines extracted from the photo, bright colored lines with glow on a dark ground, 3000 shapes | 6 s | 0.23MB |

- A style only sets defaults; specifying `--shape`, `-n`, `-a`, `--colors`, `--palette`, `-s`, `--batch`, or `--pow` takes precedence. The `-q` multiplier applies to the number of shapes. Styles cannot be used with `--layers`
- `--colors` picks colors from the picture at evaluation size, so the colors differ between `--draft` and the final run. If you like a palette, pass the displayed `パレット: …` to `--palette` to fix it
- When a palette is used, the minimum shape thickness is raised (radius 3) so that thin shapes are not bundled to make intermediate colors. Even when opaque, pixels on shape edges are blended
- `placeholder` looks natural when blurred on the display side (e.g. CSS `filter: blur(20px)`)
- For pictures with flat colors, text, line art, or diagrams, drawing stops before reaching the shape count once it is nearly done (see "Stopping point" below)
- `sketch` through `neon` (and `pixelart`) process the photo before drawing (line extraction, black and white, sepia, blur, saturation). The final "to the photo" step of a quiz uses the photo before processing. The same processing is applied to the target picture of `--morph`
- To recreate, pass the values from the SVG's `<metadata>` without `--style` and `-q`. However, some values exist only in a style's setup (the elongation and thickness of `brush` and others, the processing, dot size, and ground color of styles with preprocessing), so include `--style` when recreating as well
- Large-format printing: SVG is vector, so edges do not get rough when enlarged. To add more detail, use `-q high` or `-q max`

## Video

With `--movie out.mp4`, the process of shapes layering into a picture is written as MP4 (H.264, 30 frames per second, about 11 seconds). It is a replay produced after drawing finishes, and the early part (where large shapes are being placed) is shown more slowly.

- Frames are written directly to MP4 with macOS AVFoundation (nothing else needs to be installed). Available only on macOS (and iOS)
- While writing, it writes to a temporary name in the same place as the output (`OUTPUT.mp4.kasane-NUMBER.tmp.mp4`) and renames it to the output name when finished (if interrupted, the previous output remains; when interrupted, the file with the temporary name may be left behind)
- Video reduces colors, so it looks a little coarser than the SVG. The size stays at the evaluation size (220px with `--draft`)
- Adding `--movie` does not change the SVG
- **With transparency:** `--movie out.mov` writes ProRes 4444 in which everything outside the drawn area (transparent parts of the input, outside `--region`, the `--aspect` margins) is transparent. You can layer it with other pictures or videos in an editing app (straight alpha; normal blending). It cannot be used with `--movie-paper` or with an image or video `--ground`
- **How the ground appears:** `--movie-base flat` (the default for a single picture; the ground covers everything from the start) or `fade` (the picture appears where shapes have landed, and the ground grows denser in proportion to time, so the picture emerges from white paper or from transparency)
- **Lengths:** painting length `--movie-paint SECONDS` (default 10 for a single picture), hold length `--movie-hold SECONDS` (default 1), the exponent that slows the early part `--movie-pow` (default 3), and the color outside the drawn area `--movie-paper rrggbb` (`.mp4` only). See `kasane -h movie` for the values

### A video that paints the layers in order (`--layers` with `--movie`)

Make layers from pictures with transparency, such as the distant view, the near view, and a person, and write one video that paints them in order from the back layer. A layer that has been painted can get its own effect (flowers swaying, snow falling, fireflies flying, and so on).

```text
# From the back: night sky (stars) → hill of flowers (red and cream flowers sway) → person (fireflies once everything is painted)
far  n=2500 input=far.png effect=stars effect-amount=2
near n=3500 input=near.png effect=sway effect-color=ad5250,c0b8b2 effect-fade=2
fig  n=2500 input=fig.png effect=fireflies effect-amount=2.5 effect-start=end
```

```sh
kasane far.png out.svg --layers layers.txt --movie out.mp4    # out.mov for transparency
```

- The length to paint a layer is `paint=SECONDS` in the layer settings (default `--movie-paint`, which is 6 in the layered video). Between layers it waits `--movie-gap` (default 0.5 seconds), and after all layers are painted it holds for `--movie-hold` (default 5 seconds). The ground is `fade` by default (a layer appears where shapes have landed, over the layers behind it). Where no layer is drawn is white (`--movie-paper`), or transparent with `.mov`
- **Layer effects** `effect=TYPE`: `sway` and `motion` (move that layer's shapes), and the scatter, fall, and light families (they appear above that layer and below the next one, and are hidden by the layers in front). The sway family's `mirage` and `ripple` and the collapse family cannot be used. One per layer
- Effect values are written in the layer settings with the `effect-` prefix: `effect-sway` and `effect-motion` (groups; any number of times), `effect-color`, `effect-region`, `effect-amount`, `effect-wind`, and `effect-at` (they mean the same as the `--effect-*` options of the same name in [docs/effects.en.md](docs/effects.en.md)). Files are relative to the layer settings file
- An effect starts when its layer has been painted (`effect-start=end` starts it when all layers have been painted; the default is `--movie-effect-start`), and its strength rises from 0 over `effect-fade` seconds (default 1). The seconds per cycle of `sway` and `motion` are as given (not rounded to fit a loop)
- A layer with no colors to move or no shapes to copy gets a notice and is written without the effect. Writing `effect-*` on a layer without `effect=`, or a value the type does not use, is an error (the layer settings are checked even without `--movie`)
- The layered video does not use `depth` or `move` (they are values for `--camera` and `--anim`). Without effects, the last frame is the same as the layers stacked together (`--camera` before shifting)

### Morphing

```sh
kasane a.jpg out.svg -q low --morph morph.mp4 --to b.jpg
```

After drawing the input picture (A), it draws B at the same size and settings, pairs up the shapes by placement order, and writes a video that interpolates their position, shape, and color (1 second on A, 4 seconds of change, 1 second on B). Large shapes move first, so midway the picture shows "B's form appearing while A's details remain".

- B is center-cropped to A's aspect ratio
- Available only when there is one shape kind (the default ellipse, `--shape triangle`, etc.). Cannot be used with `--layers`, `--movie`, `--quiz`, or `-e`. `--aspect` can be used
- Since B is drawn as well, it takes about twice as long. With `-q low`, two 512×512 pictures take about 8 seconds. Only A's SVG is written

### Sculpture (`--orbit`)

```sh
kasane a.jpg out.svg --orbit out.mp4 --orbit-to b.jpg
kasane a.jpg out.svg -q low --orbit out.mp4 --orbit-to b.jpg --orbit-way once   # end on the picture behind (a quick try)
kasane a.jpg out.svg --orbit out.mp4 --orbit-to b.jpg --orbit-piece needle       # the pieces turn into needles only while circling
```

Lines up the shapes of two pictures in depth, in the order they were stacked and back to back, and writes a video of the camera circling them (by default one turn takes about 14 seconds, and the end joins the start). From the front you see the input picture, from the side a cloud of fragments, and from behind the `--orbit-to` picture.

- **Picture behind:** It is center-cropped to the input's aspect ratio and drawn with the same settings. The shape kind and count can be changed with `--orbit-to-shape` and `--orbit-to-n`
- **SVG:** The input picture is written. The shapes are semi-transparent, so the picture behind is drawn first and its show-through is used as the ground for drawing the input picture; that way the picture behind is not visible from the front. That ground is included in the SVG. From behind, the show-through of the input picture is not cancelled
- **Motion:** Length of the stops `--orbit-hold`, length of a half turn `--orbit-turn`, a full turn or ending behind `--orbit-way loop|once`, direction `--orbit-dir right|left`, angle of looking down `--orbit-pitch`, depth `--orbit-depth`, camera distance `--orbit-camera`. For the other values, see `kasane -h orbit`
- **Shape of the pieces:** With `--orbit-piece shard|needle|diamond`, the shapes turn into shards (irregular triangles), needles (thin, pointed at both ends), or diamonds only while the view is sideways. The front and back pictures and the SVG do not change (without the option, the shapes stay as they are). Sharpness `--orbit-piece-sharp` (larger is thinner and sharper), size `--orbit-piece-size`, length limit `--orbit-piece-max`, irregularity of shards `--orbit-piece-rough`, angles of the change `--orbit-piece-change`. The fewer the shapes (`-n`, `-q low`), the easier each one is to see
- **Surroundings:** The color is `--orbit-back`. With `--aspect`, the margins are filled with this color instead of a blurred picture, and shapes that stick out of the edges of the picture are visible there
- The default number of shapes is 15000 (`-n` or the style's number is used if present). Cannot be used with `--region`, `--holes`, or `--ground`. Transparency in the input is ignored
- Since two pictures are drawn, it takes about twice as long: just under 1 minute by default (long side 800px), about 10 seconds with `-q low` (10 threads)

### Tossing video (`--toss`)

```sh
kasane a.jpg out.svg --toss out.mp4 --toss-to b.jpg                                # the picture above falls and becomes b below
kasane a.jpg out.svg --toss out.mp4 --toss-to b.jpg --toss-dir right               # from left to right (left for the reverse)
kasane a.jpg out.svg --toss out.mp4 --toss-to b.jpg,c.jpg --toss-dir right,left     # bounce right to b, back left to c
kasane a.jpg out.svg --toss out.mp4 --toss-to b.jpg,c.jpg --aspect 16:9 --toss-at 0,0/100,100/50,50   # top left, bottom right, center
kasane a.mp4 out.svg --toss out.mp4 --toss-to b.mp4,c.jpg --toss-dir right,left     # videos work too (they play inside the landed picture)
```

One set of fragments (60000 rectangles by default) flies in from outside the screen, is the input picture for a moment, scatters, and becomes the next picture when it lands. The number, sizes, and stacking order of the fragments are the same for every picture. In flight, a fragment's path is set only by its launch speed and gravity.

- **Pictures:** up to 11 in `--toss-to`, separated by commas (12 with the input). The fragments land, stop, and bounce again toward the next picture. The same picture may be written more than once, so writing the input picture last makes the video end where it began. Aspect ratios are kept
- **Videos as pictures:** the input and `--toss-to` can also be videos (`.mp4`, `.mov`, `.m4v`), mixed with photos if you like. Once it has landed, the video plays inside the picture. By default a video starts once every fragment has landed (`--toss-video-from fly` starts it at the launch), the stop lasts as long as the rest of the video (1.2 to 8 seconds; the upper limit is `--toss-video-max`, and `--toss-hold` sets the length directly), and the last frame stays when it runs out (`--toss-video-end loop` repeats it). The second to start from is given in picture order, as in `--toss-video-start 0,2.5`. The first picture appears only for a moment as the fragments pass through it, so add `--toss-start rest` to show it at length (without it, a video shorter than 1.8 seconds ends before the picture comes together). `--toss-side` must be `each`. The SVG is the frame at which the input video starts
- **Sound of the videos:** `--toss-video-audio on` adds the sound of the videos used as pictures (without it there is no sound, the same as `off`; the earlier word `none` also works). It follows the same clock as the picture, and while the fragments fly, the previous sound fades down and the next one takes over. The level is `--toss-video-volume 1,0.5`, and the fades are given in seconds in picture order, as in `--toss-video-audio-fade-in 2,auto` and `--toss-video-audio-fade-out 3` (`auto` leaves it to kasane, 0 means no fade). When a video plays to its end before the launch, it is silent until the next landing; to join the sounds, launch earlier with `--toss-hold` or `--toss-video-max`
- **The landed picture:** in 0.3 seconds the fragments dissolve into the original picture or video, and they come back just before the launch, so this works as a scene transition. The length is `--toss-clear seconds`; 0 keeps the picture drawn with fragments. To switch scenes over the full screen, join pictures of the same shape with `--toss-dir hop --toss-gap 0`
- **Size of the screen:** the default is 4K (3840×2160 at 16:9; small pictures are drawn large too). To change it, give the long side, as in `--toss-long 1920`. 4K can take a few minutes, and `--frame-memory 4g` makes it faster. For a first try, `--toss-long 960 -q draft` is quick
- **Direction:** `--toss-dir` takes `down`, `up`, `right`, `left`, or `hop` (bounce in place) for each flight, separated by commas. If there are fewer than the flights, the last word repeats. Without it, the first flight is `down` and the rest are `hop`
- **Position:** instead of `--toss-dir`, `--toss-at x,y/x,y/…` sets the place of each picture, starting with the input. The values are percentages of the screen: `0,0` is the top left and `100,100` the bottom right. Pictures are never cut off, even at the edges. The size of the screen is `--toss-screen 2,2` (how many of the largest picture fit across and down); smaller values show the pictures larger
- **Fragment colors:** by default (`--toss-side each`) the fragments hold a color for each picture, and the next picture's color appears as a fragment flips over. `two` uses only a front and a back color, and `one` keeps a single color to the end. The more the pictures share colors, the coarser they get; `one` suits pictures with similar colors
- **Motion:** flight length `--toss-sec`, length of the stops `--toss-hold`, arc height `--toss-arc`, spread of the launch and landing times `--toss-spread` (0 for all at once), rotation `--toss-spin`, flipping `--toss-flip`, and mixing `--toss-mix`. To start from a still picture, use `--toss-start rest`. For the other values, see `kasane -h toss`
- **SVG:** the input picture drawn with the same fragments as the video. Because the fragments are shared, it is coarser than an ordinary SVG
- The shape is either `rect` or `ellipse`. No search is used, so `--style`, `--colors`, `--palette`, `-k`, `--batch`, and `--pow` cannot be combined with it, nor can `--region`, `--holes`, and `--ground`. The margins of `--aspect` are the `--toss-back` color
- When the longer side of the screen exceeds 1920 pixels, it is shrunk to fit. An 8-second video of two pictures takes about 10 seconds (10 threads)

### A picture drawn by a song (`--song`)

```sh
kasane in.jpg out.svg --song out.mp4 --song-music song.mp3
kasane in.jpg out.svg --song out.mp4 --song-music song.mp3 --song-start 45 --song-len 30   # 30 seconds from 0:45
```

Writes a video with music in which shapes appear at the onsets of the sound and the picture is complete when the song ends. Large shapes appear with low sounds, medium shapes with middle sounds, and small shapes with high sounds; shapes already placed also swell a little with the sound.

- **The last picture is the same as the SVG:** Shapes that appear later also go into their original place in the stacking order
- **Matching shapes and sounds:** `--song-split` (Hz) sets the borders between low, middle, and high; `--song-share` (%) sets how far down in size order the shapes go to the low and middle sounds. A larger `--song-curve` makes more of them appear in the second half
- **Look:** Size at the moment of appearing `--song-pop`, density `--song-pop-alpha`, swelling `--song-pulse` (0 for none). For the other values, see `kasane -h song`
- **Songs with little sound:** Shapes whose range has almost no onsets follow the sound of the whole song. For silence or a sound that just keeps ringing, shapes are spread evenly over time. You are told in both cases
- **Length:** Up to 600 seconds can be used. After the song, the finished picture is shown in silence (`--song-tail`, 1 second by default)
- The default number of shapes is 10000 (`-n` or the style's number is used if present). `--region`, `--holes`, `--ground`, and `--aspect` can also be used. An 18-second song takes about 10 seconds, and a 3-minute song about 25 seconds (10 threads)
- Choose music you are allowed to use (see "Rights to check before publishing" below)

### A breathing still picture (`--breathe`)

```sh
kasane in.jpg out.svg --breathe out.mp4
kasane in.jpg out.svg --breathe out.mp4 --breathe-keep 0 --breathe-rate 10   # everything trembles, faster
```

Draws the same picture several times (8 by default), changing only the random seed, and writes a looping video of them (about 6 seconds; the end joins the start). Like hand-drawn animation, a still picture trembles slightly.

- **How it trembles:** The large shapes placed first are the same in every drawing, and only the details tremble (`--breathe-keep`, the share kept the same, 0.25 by default; 0 makes everything tremble). `--breathe-count` sets the number of drawings, `--breathe-rate` how many are shown per second, and `--breathe-len` the length
- The default number of shapes is 2500 (`-n` or the style's number is used if present). The more shapes, the closer to the source picture and the smaller the trembling
- `--region`, `--holes`, `--ground`, and `--aspect` can also be used. The SVG is the first drawing, the same as one drawn with the same `-n` without `--breathe`
- It draws as many pictures as the count, so it takes about 30 seconds by default (10 threads)

Only one of sculpture, tossing, song, and breathing can be used at a time. They also cannot be used with the other video outputs (`--movie`, `--quiz`, `--parts`, `--effect`, `--video`, and so on), `--layers`, `-e`, `--shape digit`, `--no-paper`, or the style with edge lines (`stainedglass`).

### Drawing a video with shapes (`--video`)

```sh
kasane in.mp4 out.svg --video out.mp4
kasane in.mp4 out.svg --video out.mp4 --style mosaic -n 12000 --video-grain-steps 8   # a mosaic that gets finer in 8 steps
kasane in.mp4 out.svg --video out.mp4 --video-grain 0:1,5:0.05,10:1                  # fine -> coarse -> fine
kasane in.mp4 out.svg --video out.mp4 --style sketch                                  # lines increasing on white paper
```

Writes an MP4 in which each frame of the input video (`.mp4`, `.mov`, `.m4v`) is drawn with shapes at that moment's granularity. While `--movie` shows the drawing process of a single picture, `--video` draws the video itself.

- **Granularity:** A number from 0 to 1 meaning "how far into the shape placement plan to place" (shapes placed earlier are larger, so smaller granularity is coarser). Set it per time with `--video-grain TIME:GRAIN,…` (time is in seconds, or as a fraction of the output length such as `80%`; the default `0:0.005,80%:1` starts from a coarse picture of about 60 shapes and gets fine over 80% of the length). Decreasing and going back and forth can also be written. How points are connected is set with `--video-grain-curve linear|ease|log` (default `log` = linear in the logarithm of the shape count, so the apparent sharpness rises at a nearly constant rate). Splitting into K steps with `--video-grain-steps K` makes it jump to finer detail on the frame where the step changes
- **No flicker:** Shapes are carried over across frames. The shapes of the previous frame keep their form while their colors are refitted to the current frame, and only shapes that have become worse than when placed (`--video-renew`; default 0.5×) are replaced within the upper band of the current granularity (`--video-renew-band`; default 0.5). Where the picture is still, the shapes do not move
- **Range and size:** `--video-start SECONDS`, `--video-len SECONDS` (default is to the end; up to 600 seconds). The default evaluation size is 480 on the long side (changeable with `-s`), and the long side of the output screen is `--video-size` (default 1280; it is redrawn from the shapes, so it does not blur). The default number of shapes is 12000 (or `-n` or the style's count, if given)
- **Audio:** The audio of the video's used range is included (`--video-audio off` to omit it; `--video-volume`, `--video-audio-fade-in`, `fade-out`)
- **Time:** A 34-second 720×1280 video takes about 2 minutes with the defaults (10 threads)
- **Supported settings:** Shape kind, `--alpha`, `-n`, `-q`, `-s`, `-k`, `--batch`, `--pow`, `--seed`, `--palette` (a fixed set of colors). Styles: lowpoly, mosaic, abstract, brush, placeholder, sketch, pencil, pointillism, watercolor, mono, sepia, blueprint, chalk, popart, colorpencil, neon (preprocessing is per frame), plus binary (digit grid) and aa (character grid). poster, woodcut, icon, and comic can be used if the colors are set with `--palette`. Cannot be used with `--colors`, pixelart, stainedglass, `--no-paper`, `--layers`, `--region`, `--aspect`, or other video outputs. The SVG contains the shapes of the last frame
- **Ground color:** For styles that have a palette and no base layer (popart, `--palette`), the ground color is set to the palette color closest to the frame's average, holding on to the previous frame's color (`--video-ground-hold`; default 0.2; 0 changes it every frame, 1 keeps the first frame's color)

## Quiz

With `--quiz quiz.mp4`, it writes a quiz video (MP4, about 21 seconds) in the manner of "What is this?", which gradually sharpens until the answer is revealed.

1. Title (`--title`)
2. The first large shapes fly in from offset positions and settle into place
3. From black and white to color, gradually sharpening (progressing so that closeness to the original picture rises in constant increments)
4. It pauses at 2 points for "Hint 1" and "Hint 2"
5. "The answer is..."
6. The shapes burst and scatter, the original photo appears from underneath, and the answer (`--answer`) is shown

- **Hint text:** `--quiz-texts "ピンクの花びら,ふちがギザギザ,正解は？"` changes the text at the 3 points: Hint 1, Hint 2, and "The answer is..." (3 items separated by half-width commas; the full-width 「、」 can be used in the text). An item left empty (`",,正解は？"`) pauses for the same length without showing text or a band. Long text is shrunk until it fits the picture's width
- Text is drawn in Hiragino Kaku Gothic (W8). The video is written directly to MP4, as with `--movie`. Available only on macOS (and iOS)
- To try it out, use `-q low` (about 7 seconds) or `--draft` (about 3 seconds). With the default settings it takes about 27 seconds and is about 7MB
- The end of the video contains **the original photo itself**. When using a photo of a real person, be careful about the photo's copyright and the handling of the person's likeness
- Available only when drawing a single picture (cannot be used with `--layers`). Adding `--quiz` does not change the SVG, and the title and answer are not kept in the SVG
- **Starting from line art:** With `--quiz-from lines`, the flow becomes: lines fly onto white paper and settle, the line art is gradually drawn (Hint 1), and then shapes going from black and white to color are layered on top while the lines fade (Hint 2). The lines are drawn once more in the `sketch` style, so it takes a little longer (about 16 seconds with `-q low`). The length is the same, about 21 seconds
- **Length of the coloring section:** Can be chosen as a multiplier, like `--quiz-color-len 1.5` (0.5–3; default 1 = 6 seconds; 1.5 gives about 24 seconds in total). The line section and the hint pause lengths do not change. The steps in which shapes are placed themselves become finer

## Parts box video

```sh
kasane in.png out.svg --style mosaic -n 2000 --parts parts.mp4
kasane in.png out.svg --style mosaic -n 2000 --parts parts.mp4 --parts-texts quiz
```

Writes a video on a portrait (720×1280) screen with the picture at the top and the parts box at the bottom. The drawn shapes are sorted by size into 5 boxes (extra large, large, medium, small, tiny), and they are carried one by one from the largest box to the picture to complete it (about 75 seconds without avalanches). At the end the shapes burst apart and the original photo appears.

You can also add quiz captions, avalanches, stimulating effects, music and sound effects, streaming UIs (`--parts-ui`), and a staging script (`--parts-script`). In avalanches and the streaming UI, you can choose the order in which parts fly from 19 patterns, such as a spiral, rings from points, and random, and add start points and ordered areas (`--parts-order-*`).

The full description and option list are in [docs/parts.en.md](docs/parts.en.md).

## Effects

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

These are videos made from the drawn shapes and the original photo. Except for the collapse family, they are loops whose end connects back to the start. Choose the type with `--effect-type` (default `sakura`). The types fall into 5 families.

| Family | Types | Source | `--effect-region` | `--effect-color` |
|---|---|---|---|---|
| Scatter | `sakura` cherry blossoms, `petals` petals, `leaves` fallen leaves, `embers` embers, `tornado` tornado | Copies of drawn shapes, selected by region and color | Region for selecting the shapes to copy | Color of the shapes to copy |
| Fall | `snow` snow, `rain` rain, `confetti` confetti, `sakura-storm` cherry blossom storm, `bubbles` soap bubbles | New particles created across the whole frame | Not used (an error if given) | Only the color of the confetti paper |
| Light | `fireflies` fireflies, `aurora` aurora, `rainbow` rainbow, `meteor` shooting star, `meteor-shower` meteor shower, `lightning` lightning, `sparkle` sparkles, `stars` starry sky, `moon` moon, `sun` sun, `butterflies` butterflies | New light created inside the region (butterflies and rainbow are semi-transparent) | Where it appears (default depends on the type; sky types use the top half of the image) | Light color (only for types that use it) |
| Sway | `mirage` mirage (heat haze), `ripple` ripples, `sway` swaying, `motion` color motion | Shifts the photo itself (`sway` and `motion` move the drawn shapes) | Where to sway (default is the bottom 1/3 or bottom half of the image; for `sway` and `motion`, the region for selecting the shapes to move) | Not used (an error if given; for `sway` and `motion`, the colors to move) |
| Collapse (one-shot) | `tornado-away` collapses into a tornado, `tornado-build` a tornado builds it up, `sand` turns to sand to reveal the drawn image, `sand-away` turns to sand and vanishes, `wildfire` wildfire reveals the drawn image, `wildfire-away` burns away in a wildfire, `blackhole-away` sucked into a black hole, `blackhole-build` built up from a black hole | All drawn shapes (tornado, black hole); the photo and the drawn image (sand, wildfire) | Not used (an error if given) | Not used for tornado and black hole (an error if given); for sand, the color of the glowing edge (`sand`) or of the ground that appears (`sand-away`); for wildfire, the flame color |

The full description and option list are in [docs/effects.en.md](docs/effects.en.md).

## Transparent images and early stopping

- **Draw only the subject (make the background transparent):** If you pass the subject's area (a polygon or a black-and-white image) to `--region`, nothing is drawn outside the area and it becomes transparent. You can make the black-and-white image of the area with `scripts/cutout.py` (for a plain, nearly single-color background, the tool alone is enough; for a background such as sky and a cityscape, combine it with a polygon that roughly encloses the subject. Usage is in the comment at the top of the tool)
- **Make the ground transparent:** Adding `--no-paper` to `sketch`, `pencil`, `blueprint`, or `chalk` makes the paper color (white, blue, dark green) transparent and leaves only the lines (an SVG `<mask>`. Browsers and sips can render it)
- **Images with transparent areas** (PNG logos, icons, cut-out photos): only the opaque areas (α ≥ 128) are drawn, and the transparent areas stay transparent in the SVG. When shrinking, only the opaque pixels are averaged, so the outlines do not turn black. Semi-transparent areas (shadows, etc.) are treated as opaque where they are more than half opaque. In videos, transparent areas are shown as white. `--morph`, `--orbit`, and `--toss` ignore transparency. `scripts/quality.sh` compares only the opaque areas of the input
- **Early stopping:** When the difference in the evaluation drops to 0.4 or less on average (RMSE) and 8 levels or less at every pixel, drawing stops before the `-n` count is reached ("…stopped at shape N" is printed). Beyond this point, it would only match details finer than the difference between how browsers or sips render, so the rendered quality does not improve while the time and the SVG size grow. This is effective for text, line drawings, diagrams, logos, and flat-color images (for example, line drawing 3.0MB → 1.05MB and diagram 1.6MB → 0.71MB, with quality actually slightly higher; a 12×9 image goes from 3835 shapes and 400KB to about 670 shapes and 13KB). Photos do not get this low, so they are drawn to the end
- **Text, line drawings, diagrams:** Even with `-q low`, 18px text and 1px lines are indistinguishable from the original. The fraction of a pixel covered by a shape is counted with 6 lines per pixel, so near-horizontal edges also come out even (rendered with sips, about 53dB for text and 55dB for line drawings). It stops partway even with the defaults, so you can use it as is. Illustrations (images with outlines and flat colors, such as anime style) do not stop early, but the rendered quality levels off at about 10,000 shapes, so `-q low` is enough

## Splitting into layers and moving them

If you split a portrait or similar into layers such as "background, body, head" and draw each layer, you can move each one separately (2.5D parallax, nodding, etc.).

- **Region**: the part that goes into the layer. For example, for the head layer, the outline of the head
- **Holes**: parts hidden by a layer in front that become visible when it moves. They are filled with the surrounding colors before drawing, so no holes appear even if the layer in front shifts

Regions and holes are specified with a polygon file or a black-and-white image.

- **Polygon**: one per line, `x y x y …` in **coordinates of the original image** (separated by spaces, tabs, or commas; lines starting with `#` are skipped). Expand it slightly outside the outline so that it includes thin parts (hair, branches, cables). If it hugs the outline, the outline color remains in the layer behind, and a thin line shows when shifted
- **Black-and-white image**: the same size as the original image; bright areas (brightness of half or more) are inside. Suited to complex outlines such as hair. In the SVG it is cut out at the evaluation pixel level

The layer settings file (one layer per line, `name key=value …`. Upper lines are further back. File paths are relative to this settings file):

```text
bg    n=15000 holes=fig.txt   fill=h grow=8 depth=0.1
body  n=15000 region=body.txt holes=head.txt fill=v depth=0.6
head  n=15000 region=head.txt depth=1
```

The keys are `n` (number of shapes), `region`, `holes`, `fill`, `grow` (in pixels of the original image), `depth` (parallax strength 0 to 1), `shape` (shape type; can differ per layer), and `input` (a target image for that layer only). Names are alphanumerics, `_`, and `-`, starting with a letter.

A layer with `input=image` is drawn from that image instead of the input image. If you pass an image in which you have painted in the parts hidden by things in front, moving the front layer no longer reveals traces of filling with the surrounding colors (such as slanted lines stretched sideways). The image must be the same size as the input image. Transparent areas are not drawn. If you write the additions as an SVG, `scripts/overlay.sh` overlays them on the original image.

The keys for motion (`--anim`) are `move` (`blink` blinking, `nod` nodding) and `angle` (nod angle in degrees, default 6. The sign gives the direction: positive is clockwise. A profile facing left looks down with a negative value).

- **Blinking:** Make the area around the eyes a layer with `move=blink`, and in the face layer below it make the eyes a hole filled with `fill=h`. When the eye layer collapses vertically, the skin below shows and the eyes look closed (at 1.0 s and 4.2 s). Keep the eye polygon tight to the edge of the eyes (if expanded, the surrounding pattern collapses too)
- **Nodding:** If you make the head a layer with `move=nod`, that layer and the layers in front of it (such as the eye layer) rotate around the neck (the lowest part of the head region) and return (2.0 to 3.4 s). In the layer below the head, make the head a hole and fill it

```text
# Example (blinking and nodding)
bg    n=12000 holes=head.txt fill=h grow=6
head  n=16000 region=head.txt holes=eyes.txt fill=h move=nod angle=-6
eyes  n=8000  region=eyes.txt move=blink
```

Choosing how to fill holes (`fill`): for backgrounds with horizontal bands, such as sky, horizon, and ridgelines, use `h` (default; it mixes the colors to the left and right, so band boundaries continue); for patterned backgrounds such as sea, leaves, and walls, use `s` (it brings colors in from all surrounding directions; where there are horizontal bands, the colors mix into a haze); for things extending from below, such as a neck, use `v`. `s` uses only the colors inside the region.

```sh
kasane in.jpg out.svg --layers layers.txt --preview out.html --draft   # draft (or -q low)
kasane in.jpg out.svg --layers layers.txt --preview out.html           # final
```

It writes `out.svg` (all layers; one `<g id="name">` per layer), `out_name.svg` (per layer), and `out.html` (open it in a browser; moving the mouse shifts the layers).

- **Camera video:** `--camera cam.mp4` writes a video (about 8 seconds) in which layers drift sideways according to their depth (`depth`) while the whole view slowly zooms in. `--aspect 9:16` can also be used. Because layers in front are shifted, filled holes (faint horizontal streaks or blur in patterned areas) and thin lines from polygons that hug the outline may become visible (expand polygons slightly outward)
- **Web image that moves on scroll:** `--preview-mode scroll` writes a sample page in which layers move up and down with scrolling. The layer SVGs are loaded with `<img>`, so what you embed is small (about 2KB) and you can put any number on the same page. To embed in another page, copy from "ここから写す" to "ここまで" on the sample page, and place the layer SVGs in the same location relative to the HTML. When putting it on the web, reducing shapes (`-q low`, etc.) makes it lighter. The `<metadata>` of the layer SVGs contains the input file name. With the reduced-motion setting (`prefers-reduced-motion`), it does not move

- **A video that paints the layers in order:** together with `--movie`. For `paint=`, `effect=`, and `effect-*` in the layer settings, see "A video that paints the layers in order" above

With `--layers`, write `-n`, `--region`, `--holes`, `--fill`, `--grow`, and `--shape` in the layer settings.

## Shape types

| Type | Look | Quality (reference photo, default settings, rendered result) | Time | SVG |
|---|---|---|---|---|
| `ellipse` (default) | smooth | 41.8dB | 23 s | 4.0MB |
| `triangle` | sharp (low-poly look with few shapes) | 42.8dB | 21 s | 3.0MB |
| `rect` | angular, mosaic-like | 41.5dB | 27 s | 3.5MB |
| `ellipse,triangle` / `mix` | mixed | 42.7 to 42.8dB | 23 to 24 s | 3.1MB |

With the default settings, triangles come closest to the original (about 1dB better than ellipses). With `--draft`, which uses few shapes, ellipses are slightly better and also look smoother, so the default remains ellipses. When you want the most faithful result, use `--shape triangle`. With `-q high`, ellipses reach 45.6dB and triangles 46.3dB.

If you choose several kinds, candidates are generated evenly, but the share that gets accepted depends on the image (on the reference photo, triangles exceeded 80%). To compare quality across kinds, use the values from `scripts/quality.sh` (the "value within the evaluation" that kasane prints cannot be compared between kinds).

### Digit shapes (`--shape digit`)

Layers the shapes of digits 0 to 9 (font glyphs), searching for position, size, orientation, and color (macOS and iOS only). With `--digit-order pi`, the placement order can follow pi: 3, 1, 4, 1, 5, 9, ….

```sh
kasane in.png out.svg --shape digit --digit-order pi --digit-tilt 30 -a 1 -n 2500 --digit-min 5
```

It can also make digit grids, a 0/1 screen (`--style binary`), draw with any characters or text (including a text block placed so it can be read, and filling the grid with text), make line AA (`--style aa`), and embed text or lyrics as 0/1 bits and read them back.

The full description and option list are in [docs/glyphs.en.md](docs/glyphs.en.md).

## Tools (`scripts/`)

Scripts that help with the work. macOS only. Usage is in the comment at the top of each script.

- `work.sh`: make a working image (fix orientation, long side up to 800)
- `render.sh`: render an SVG to PNG
- `outline.sh`: overlay polygons on the image to check them
- `overlay.sh`: make a PNG with an SVG of painted-in additions overlaid on the original image (pass it to `input=` in the layer settings; requires ffmpeg)
- `shot.sh`: take a screenshot of the preview HTML (Chrome)
- `quality.sh`: measure the RMSE / PSNR of the rendered result
- `curve.sh`: graph of shape count versus quality, and intermediate images
- `cutout.py`: make a black-and-white image of the main subject's region
- `styles.py`: render all styles and combine them into one labeled overview image
- `digits.sh`: write the digits of irrational numbers and similar constants (pi, e, phi, sqrt2, ln2) to a digits-only src file (pass it with `--digit-order-file-as digits`)
- `golden.sh`: before/after comparison for refactoring that should not change behavior (development)

## Good fits and poor fits

- Good fits: recreating photos and paintings, front-facing busts, images split into layers and animated, text, line art, diagrams, and logos
- Poor fits: photos with a lot of fine patterns, and the like (somewhat blurry even with the defaults)

## Measuring quality (development)

```sh
scripts/mk_photo.sh photo.bmp            # reference photo (a macOS wallpaper scaled to 800px)
python3 scripts/mk_bench.py syn.bmp      # synthetic image
kasane photo.bmp out.svg
scripts/quality.sh photo.bmp out.svg out.png   # RMSE / PSNR of the rendered result (rendered image in out.png)
```

The "PSNR within the evaluation" that kasane prints at the end comes out about 0.5 dB higher than that of the rendered result (due to rounding of coordinates and colors, and differences in the rendering tools).

## Structure and iOS (development)

- The core (search, evaluation, SVG, video frames) is a Rust library (`src/lib.rs`), and the command is `src/main.rs`. The parts that depend on the OS (image loading, text, video export, and audio reading and writing) live only in the Swift layer `platform/swift/`, which Rust calls through C functions (`src/platform.rs`)
- From an app, include the Rust library (`cargo rustc --lib --release --target aarch64-apple-ios --crate-type staticlib`) and the same Swift files, and call the C entry point `kasane_run(argc, argv)` (same arguments as the CLI; header is `platform/include/kasane.h`)
- `scripts/ios_check.sh INPUT_IMAGE OUTPUT_DIR` builds for the iOS Simulator and runs as far as the parts box video in the running simulator
- To check whether video frames have changed, set `KASANE_RAW_MOV=1` to write `OUTPUT.mp4.raw.mov` (uncompressed QuickTime) instead of MP4. This lets you compare frames byte for byte without compression noise (`ffmpeg -i ... -f framemd5 -`)

## Contact

- X: [@dice_3d6](https://x.com/dice_3d6)
- Bug reports and requests are also welcome as Issues on the repository ([CONTRIBUTING.md](CONTRIBUTING.md))

## License

You may use kasane under either of the following, at your option (`MIT OR Apache-2.0`).

- MIT License ([LICENSE-MIT](LICENSE-MIT))
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))

The conditions of these licenses do not extend to files that kasane writes (SVG, HTML, videos). The kasane templates included in the output (HTML, CSS, JavaScript) may be used freely without any notice. Checking the rights to the source image, fonts (character-shape SVGs contain glyph outlines, and videos contain rendered text), and music or sound effects is up to the user (see "Rights to check before publishing" below).

### What users must do

This section is a summary of the license conditions. The exact conditions are those in the texts of [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE) (if they differ, the license texts take precedence).

There is no requirement to state that you used kasane. You need to include something only when you distribute kasane itself (all or part of the source, or binaries) to others.

It is not a license obligation, but when you publish what you make, it would make me happy if you mentioned in the description or credits that it was made with kasane. For example (any wording is fine):

```text
powered by kasane: https://github.com/dice3d6/kasane
```

| Use | Requirement |
|---|---|
| Running kasane on your own machine | None |
| Publishing or selling SVG, HTML, or videos made with kasane | None (as far as kasane's license is concerned; rights to the source image, fonts, and music are separate) |
| Distributing kasane's source or binaries (as-is, modified, or built into your own software or app) | Include the text of the chosen license (for MIT, also the copyright line; see below) |

What to include when distributing:

- **If you choose MIT:** the copyright line and the permission notice. Including [LICENSE-MIT](LICENSE-MIT) as is is enough
- **If you choose Apache-2.0:** include the license text ([LICENSE-APACHE](LICENSE-APACHE)). In any modified files, state prominently that you changed them. When distributing source, do not remove the copyright, patent, trademark, and attribution notices in the original source. kasane has no `NOTICE` file, so no copy of a `NOTICE` is needed

In either case, you do not need to show the name on screen or in credits. For an app, it is enough to include it in the license screen or in the accompanying documents.

### Rights to check before publishing

kasane's license does not restrict publishing what you make. But the materials you put in remain, transformed, in what you make. Before publishing or selling, check the following rights for each material (kasane does not check them; if in doubt, ask the rights holder or a professional).

| Material | What remains in the output | What to check |
|---|---|---|
| Source image (the input image or video, and images for `--to`, `--ground`, `--effect-under`, `--morph`, `--orbit-to`, `--toss-to`, and so on) | The picture redrawn with shapes (it resembles the source, so the source is recognizable) | Whether you took or drew it yourself. If it is someone else's photo, illustration, character, or logo, the permitted scope (modification, publication, commercial use). If people appear in it, their consent (portrait rights) |
| Fonts (character shapes `--shape digit`, digit grids, titles and texts, finale text) | Glyph outlines in character-shape SVGs, rendered text in videos | Whether the font's terms allow publishing or selling pictures and videos containing its glyph shapes (fonts included with macOS also follow their terms of use; choose the font with `--digit-font`) |
| Music and sound effects (`--parts-music`, `--parts-se`, `--parts-jingle`, `--song-music`, audio of video layers) | The audio of the video | The permitted scope (publication, commercial use, treatment on video sites). Sounds that kasane makes with `synth` may be used freely |
| Text for the src (`--digit-order-text`, `--digit-order-file`, `--digit-message`, lyrics) | The order of characters, and text embedded in the SVG (it can be read back) | If it is lyrics or someone else's writing, the permitted scope |
| Image parts (`--digit-order-unit image`, `@` lines) | Silhouettes of the shapes | If they are icons or logos, the permitted scope |

Also note that the SVG `<metadata>` holds the settings for recreating it (including the input file name). If you do not want to show the file names, remove it before publishing (removing it does not change the picture).

### Sample image

`examples/in_00.jpg` is an image from the theme "千代かみ御見本" (Chiyogami design samples) of the NDL Image Bank of the National Diet Library, Japan. Its copyright protection period has expired. The SVGs and videos in `examples/` were drawn from this image with kasane.

Source: National Diet Library "NDL Image Bank" (https://www.ndl.go.jp/imagebank)

### Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for how to contribute (keeping the English README in sync, and rules for code and materials).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
