# kasane (重ね, "layering")

[日本語](README.md) | English. The Japanese README is the primary version; if the two differ, the Japanese one is correct.

**This is a tool for macOS and iOS.** It can be used as a command on macOS, and as a library from iOS and macOS apps.

Samples (SVGs, styles, and videos drawn from a single picture, with their commands) are in [examples/index.html](examples/index.html) (clone the repository and open `examples/index.html` in a browser).

This command recreates an image by layering semi-transparent rotated ellipses (the default), triangles, or rectangles, and writes the result as SVG. It can also draw the picture split into layers (background, person, objects in front, and so on) and make a preview with mouse-driven parallax. The core is written using only the Rust standard library (no external crates). Image loading, text, video export, and audio reading and writing are delegated to a small Swift layer that uses the macOS and iOS frameworks (the same layer can be used from iOS and macOS apps).

kasane is a **generative art** tool: it produces pictures from fixed procedures and random numbers. Its field is **non-photorealistic rendering (NPR)**, the area of computer graphics that, instead of showing photos or illustrations realistically as they are, renders them in styles such as illustration, pointillism, mosaic, or geometric shapes. kasane helps with making works in techniques like these:

- **Reconstruction with shapes:** It rebuilds a picture by layering ellipses, triangles, and rectangles. With styles (`--style`) it can also draw low poly (`lowpoly`), mosaic (`mosaic`), pointillism (`pointillism`), oil-painting brushwork (`brush`), stained glass (`stainedglass`), and more
- **Image mosaic / typographic portrait:** It rebuilds a picture out of digits and characters. You can layer digit shapes (`--shape digit`, including placing them in the order of pi with `--digit-order pi`), place characters in the order of your own text or lyrics (`--digit-order-text`), line digits or characters up on a grid (`--digit-grid`, `--digit-chars`), trace outlines with line characters as line AA (`--style aa`), or make a screen of 0s and 1s (`--style binary`) (see the "Shape types" section)

Each time it places a shape, it searches for the ellipse (position, size, orientation) that most reduces the difference from the original picture. Once the shape is fixed, its color can be computed, so only the shape is searched. Candidates are placed where the current difference is large; it starts with large shapes and quickly moves to fine ones. Shapes that do not overlap are searched at the same time, so it gets faster in proportion to the number of cores.

The default settings aim for a quality that can be viewed as a faithful copy of the original picture (long side 800px, about 45,000 shapes; about 23 seconds on an Apple M4 (10 cores), and the SVG is about 4MB. It accounts for how much of each pixel a shape's edge covers, so it matches the result as rendered in a browser. With fewer cores it is correspondingly slower; with 1 core it takes several times longer).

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
- [License](#license)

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

Files to read and files to write are checked before drawing. The output must be `.svg` (it cannot write to `/dev/null` and the like), videos must be `.mp4` (`.mov` with `--effect-alpha`), and `--preview` must be `.html`. If an output is the same as a file being read (the input, a text file, etc.), if two outputs are the same (including differences only in `./` or letter case), or if an output folder or an input file does not exist, it stops without drawing. The segment table `NAME.txt` and the cue table `NAME.cues.txt` written next to a parts box video are also compared. Giving the same option twice is an error (a value from an `--args` file cannot be overridden on the command line either; the options that can be given any number of times are `--effect-under`, `--effect-at`, `--effect-sway`, `--parts-finale-text`, and `--parts-script`). On an error, it prints only a one-line error and a pointer to `kasane -h`; the usage from `kasane -h` is printed to standard output (you can read it with `kasane -h | less`).

When the long side of the input exceeds 800, it is shrunk to 800 for evaluation (change this with `-s`). The SVG is displayed at the original picture's size. The settings needed to recreate it (version, input file name, options) are written into the SVG's `<metadata>`.

These are the main options. The options for videos, the parts box, effects, and digit shapes are in their own sections, and the full list is in `kasane -h`.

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
| `-q, --quality LEVEL` | Quality level (table below). The level's multiplier is applied to `-n` and to a layer's `n` | `normal` |
| `--draft` | Alias for `-q draft` | — |
| `--movie FILE.mp4` | Also write a video of the drawing process (see "Video" below) | none |
| `--quiz FILE.mp4` | Also write a quiz staging video (see "Quiz" below) | none |
| `--title TEXT` / `--answer TEXT` | The quiz title and answer. In a parts box video (`--parts`), shown in the margin around the picture (`"top line\|bottom line"` for 2 lines; above and below the picture in landscape, in a band above the picture in portrait) | 「これは何でしょう？」 / none |
| `--aspect W:H` | Screen aspect ratio of videos (`--movie`, `--quiz`, `--camera`, `--morph`, `--effect`) (1:3 to 3:1). The picture is not enlarged and is centered; the margins are filled with a blurred picture. For `--parts`, `9:16` (default) or `16:9` (landscape 1280×720) | the picture's shape |
| `--camera FILE.mp4` | A camera video that pans sideways according to layer depth and slowly zooms in (about 8 seconds; use with `--layers`) | none |
| `--anim FILE.mp4` | A video of layer motion (blinking, nodding) (6 seconds; use with `--layers`; see "Splitting into layers and moving them" below) | none |
| `--morph FILE.mp4 --to B` | A video in which the shapes move and change from the input picture to picture B (6 seconds; see "Morphing" below) | none |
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
- Available only when drawing a single picture (cannot be used with `--layers`). Adding `--movie` does not change the SVG

### Morphing

```sh
kasane a.jpg out.svg -q low --morph morph.mp4 --to b.jpg
```

After drawing the input picture (A), it draws B at the same size and settings, pairs up the shapes by placement order, and writes a video that interpolates their position, shape, and color (1 second on A, 4 seconds of change, 1 second on B). Large shapes move first, so midway the picture shows "B's form appearing while A's details remain".

- B is center-cropped to A's aspect ratio
- Available only when there is one shape kind (the default ellipse, `--shape triangle`, etc.). Cannot be used with `--layers`, `--movie`, `--quiz`, or `-e`. `--aspect` can be used
- Since B is drawn as well, it takes about twice as long. With `-q low`, two 512×512 pictures take about 8 seconds. Only A's SVG is written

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

- The video pauses for 0.5 seconds at the start of each scene (boxes 1-5, the closing pause, the finished picture) (change it with `--parts-pause seconds`; 0 for no pause)
- **Captions:** By default there is no text. `--parts-texts "caption,caption,…"` puts captions in 7 slots (boxes 1-5, the closing pause, the finished picture; an empty one shows nothing). `--parts-texts quiz` is the basic set (「ここで分かったら「ガチ恋！」」「最推し級」「やや推しかな？」「ふつう！」「マ？」「正解は・・・」). The quiz ending shows no answer text; instead the photo expands to fill the screen (a picture with a different aspect ratio is cropped by up to 25% and expanded, and the rest is a blurred copy of the photo; `--answer` is not needed). If the input is larger than the drawing size (800 on the long side), this photo is made from the original resolution (pass the original picture rather than a shrunk one for a sharp ending). For a picture with few shapes that leaves a box empty, that slot is not used
- **Quiz staging only (no text):** With `--parts-quiz` you get the same staging as quiz without captions (avalanches by default, the photo filling the screen at the end, the photo at the original resolution). `--parts-texts quiz` is `--parts-quiz` plus the basic set. When used with your own captions (7 of them), the 7th (the finished picture) is not shown (a one-line notice is printed). If you only want the full-screen ending, use `--parts-quiz --no-parts-avalanche`. If you do not need time to read the text, use `--parts-pause 0`. It cannot be used with `--parts-reverse`
- **Avalanches:** With `--parts-avalanche`, after the large box comes a box that holds the remaining parts (medium, small, tiny) in 3 tiers, and three avalanches (medium, small, tiny) fly in and fit into place, starting from the parts at the bottom right of the picture. Each avalanche starts before the previous one ends, and they overlap and get finer over about 15 seconds (about 53 seconds for a 2000-shape mosaic; about 75 seconds without avalanches). Caption slots 3-5 appear in a band at the start of each avalanche. **With `--parts-texts quiz` or `--parts-quiz`, avalanches are the default**; add `--no-parts-avalanche` to turn them off
- **Burst on or off:** With `--no-parts-burst`, instead of the final burst, the finished picture stays still and transitions directly into the photo (the same 2.4 seconds; the times in the timing and section table are the same, and the scene name becomes "transition to photo"). In the reverse type, instead of the shapes gathering at the start, the photo transitions directly into the drawn picture. `--parts-burst` (default) bursts
- **Stimulating effects (`--parts-hype`):** Layers effects meant to keep viewers watching short videos on top of the original flow. Each shape swells and glows as it fits in (pop); the screen shakes when a large shape lands, and extra large shapes pause for a moment just before fitting in; a completion meter ("完成度 37%", "×1284 個"); a rank tag when a box enters (`SSR`, `SR`, `R`, `N`; extra large has a rainbow border); speed lines, a zoom-in and pulsing text during "正解は・・・"; a flash and confetti at the answer. Scene lengths and the times in the section table do not change. It cannot be used with `--parts-reverse`
  - Every value can be changed with `--parts-hype-*` (the last section of `kasane --help` lists the names, ranges and defaults). Options named only after an effect are multipliers, and 0 turns that effect off (for example `--parts-hype-shake 2` doubles the shake, `--parts-hype-flash 0` removes the flash). Seconds are rounded to frames, "up to" numbers are sizes (1 extra large … 6 ultra tiny), and colors are `rrggbb` (no `#`)
  - Examples: `--parts-hype-meter-pos overlay` (overlays the meter on the bottom edge of the picture without changing the layout; the default `top` reserves a band between the picture and the box), `--parts-hype-rank "神,超,良,並,並"` (the tag text; `off` for no tags), `--parts-hype-meter-percent-text "進み {p}%"`, `--parts-hype-confetti 6` (doubles the confetti)
  - Stronger flash and shake (such as `--parts-hype-flash 4` or `--parts-hype-shake 4`) can be hard on people who are sensitive to strong flashing light or shaking. For videos you publish, use the default strength as a guide
- **Adding music (`--parts-music track`):** Puts a track you provide (MP3, M4A, WAV, AIFF, or any audio macOS/iOS can read) into the MP4 as AAC. The track is cut to the video length and fades out over the last 2 seconds. **You are responsible for the terms of use of the track (copyright and licensing).** kasane does not bundle any music. Protected files, such as purchased tracks, cannot be read
  - Which part to use and how to play it: `--parts-music-start seconds` (where in the track to start, for example from the chorus; starting partway through gives a 0.3-second fade-in by default), `--parts-music-volume multiplier` (0-2), `--parts-music-fade-in seconds`, `--parts-music-fade-out seconds`, `--parts-music-fade-curve sine|linear`, `--parts-music-delay seconds` (at what second of the video to start playing; also useful when you want the track heard from the beginning)
  - **Looping:** `--parts-music-loop` repeats the track (the used section) when it is shorter than the video. `--parts-music-loop-end seconds` sets the loop point, `--parts-music-loop-xfade seconds` (default 0.5) sets the crossfade at the seam (use 0 to join material made for looping as is), and `--parts-music-loop-xfade-curve sine|linear`. Use WAV or M4A for loop material (MP3 adds silence at the start and end, which can leave a gap at the seam). Without looping, if the track ends first, the rest is silent (a one-line notice is printed)
  - Audio format and limiting: `--parts-audio-rate 44100|48000`, `--parts-audio-channels 1|2`, `--parts-audio-bitrate kbps` (defaults 48000 Hz, 2 ch, 192 kbps; a combination that cannot be written is an error before drawing starts). At the end the audio is limited so it does not clip (`--parts-audio-limiter lookahead` = looks ahead and lowers the volume slightly in advance, the default / `soft` = compresses the excess along a curve / `clip` = cuts it off; `--parts-audio-limit`, `--parts-audio-lookahead`, `--parts-audio-release`)
  - An unreadable track, a section outside the track, or an audio format that cannot be written is an error before drawing starts. Audio goes only into the MP4 (it is not put into the `.mov` for checking made with `KASANE_RAW_MOV=1`)
- **Cue table (`{name}.cues.txt`):** When a parts box video is written, a table of times for adding sound effects is written next to the section table. Each line is "time (seconds), kind, strength". The kinds are `land` (a shape fit in), `big` (a large shape fit in; by default extra large and large), `box` (a box starts to enter), `charge` (the start of "正解は・・・"), `reveal` (the answer = the burst) and `finale` (the start of the full-screen finished picture expanding). The time is that of the first frame that shows the event, and you can use it as a marker when placing sounds in editing software. Nearby landings are merged into one line, and the strength is set by the count (`--parts-cues-merge seconds`, `--parts-cues-merge-av seconds` (during avalanches), `--parts-cues-full count`, `--parts-cues-big-to number`, `--parts-cues-digits digits`). `--parts-cues file` sets the destination, and `--no-parts-cues` writes nothing. It is not written in the reverse type
- **Sound effects (`--parts-se kind=file,…`):** Plays sound effects you provide at the times of the lines in the cue table. Example: `--parts-se land=pop1.wav+pop2.wav@0.7,big=thud.wav,box=whoosh.wav,charge=drumroll.wav,reveal=tada.wav`. Kinds you do not list are not played (if you do not list `big`, the `land` sound is played for it). `@multiplier` (0-2) is the volume of the file just before it, and files joined with `+` alternate each time a sound is played (`--parts-se-pick cycle|random|shuffle`, `--parts-se-seed`). Table lines and played sounds correspond one to one (merging is decided on the cue table side)
  - Tuning: `--parts-se-volume`, `--parts-se-land-min` (the minimum level so that even a few landings are audible), `--parts-se-voices` (the maximum number of `land` and `big` sounds played at once; beyond that, the oldest sounds are faded out and stopped), `--parts-se-voice-fade`, `--parts-se-fade-out` (fades out sounds still ringing at the end of the video)
  - With music (`--parts-music`): the music is lowered while a sound effect plays (`--parts-se-duck`; by default it is not lowered for `land` and is 0.6 for the others; `--parts-se-duck 0.4` sets all except `land`, and `--parts-se-duck charge=0.2,reveal=0.3` sets it per kind). Lowering starts slightly before the cue (`--parts-se-duck-attack`) and recovers over `--parts-se-duck-release` after the sound ends. The lowered span is set by the file length, so with a file that has a long tail of reverb or silence, the music stays lowered for all of it
  - **Generating the fit-in sound from the shape (`synth`):** If you write `synth` instead of a file for `land` or `big` (for example `--parts-se land=synth@0.35,big=synth`), kasane generates a sound for each shape that fits in. It uses modal synthesis, which stacks the natural vibration modes of a struck membrane. The shape sets the vibration ratios (an ellipse uses an approximation: the ratios of the zeros of the Bessel functions for a circular membrane, divided by the elongation; a rectangle uses a rectangular membrane; a triangle uses an equilateral triangular membrane). The size sets the fundamental (inversely proportional to the square root of the area; larger shapes sound lower). The color sets the timbre (brighter colors sound brighter) and the resonance (more saturated colors ring longer), and the horizontal position sets left/right. The fundamental is folded into 110-660 Hz and snapped to the major pentatonic scale (C) (to match the key of the music, use `--parts-se-synth-key G` and so on; to not snap, use `--parts-se-synth-scale none`). All values are `--parts-se-synth-*` (pitch: `ref-freq`, `size-exp`, `low`, `high`; timbre: `modes`, `split`, `aspect-max`, `bright`; resonance: `decay`, `decay-size`, `sat`; left/right: `pan`). Three values can be set separately for the fit-in sound and the big-shape sound (`click` the contact sound at the moment of striking, `damp` the multiplier for the resonance length, `octave` the octave; for example `--parts-se-synth-click big=0.8`), and by default only the big shapes get a tight "snap" (big shapes: contact sound 0.6, resonance 0.3×, one octave up). No source files are needed, and the same picture gives the same sounds. To use a file named `synth`, write `./synth`
  - **Also generating the box sound, drumroll and fanfare (`synth`):** `box=synth` (a "whoosh" of passing wind), `charge=synth` (a drumroll that gets faster and louder; its length is matched automatically to the time from "正解は・・・" to the answer, and it ends at the moment of the answer), `reveal=synth` and `finale=synth` (a "ta-da" of brass chords with cymbal and kick, closing with timpani). Values are `--parts-se-whoosh-*` (`len`, `tone-low`, `tone-high`, `pan`), `--parts-se-drumroll-*` (`len`, `gap-start`, `gap-end`, `level-start`, `curve`, `pitch`, `snap`, `body`) and `--parts-se-fanfare-*` (`key`, `octave`, `len`, `tone`, `crash`, `kick`, `blat`, `end`). To match the key of the music, set both `--parts-se-fanfare-key` and `--parts-se-synth-key`
  - **Writing them all at once, or silencing:** The single word `--parts-se synth` makes `land`, `big`, `box`, `charge` and `reveal` all generated sounds (`finale` is not included, since the fanfare would sound twice in a row). Kinds you list are replaced with files (`--parts-se synth,reveal=answer.wav`), and kinds you write as `none` are not played (`--parts-se synth,box=none`). Write files named `synth` or `none` as `./synth` or `./none`
  - You are responsible for the terms of use of sound effects (kasane does not bundle sound effects). Music and sound effects are mixed first, then limited only once at the end so they do not clip (`--parts-audio-limiter`)
- **Jingles (`--parts-jingle place=file,…`):** Short pieces played once at scene boundaries. The places are `open` (the start of the video), `charge` ("正解は・・・"), `reveal` (the answer), `finale` (the finished picture) and `end` (timed backward so that it finishes at the end of the video). Example: `--parts-jingle open=intro.wav,reveal=answer.wav,end=outro.wav`. Use sound effects (`--parts-se`) for short sounds played many times, and jingles to stop the music and let something be heard (if you write both for the same place, both play)
  - Relation to music (`--parts-music`): the music stops during a jingle (`--parts-jingle-duck 0.3` only lowers it, and it can be set per place like `--parts-jingle-duck reveal=0.3`). It starts lowering slightly before (`--parts-jingle-duck-attack`) and recovers over `--parts-jingle-duck-release` after the jingle ends. After a jingle at a place listed like `--parts-jingle-stop-music reveal`, the music does not come back. The music keeps running underneath during the `open` jingle, so if you want the music heard from the beginning, delay it with `--parts-music-delay`
  - Only one jingle plays at a time; when the next one starts, the previous one is faded out with `--parts-jingle-switch-fade`. Jingles still ringing at the end of the video are faded out with `--parts-jingle-fade-out`
  - **Extending the finished picture:** When a jingle such as the answer jingle runs past the end of the video, `--parts-jingle-extend` extends how long the finished picture is held, so it is shown until the jingle ends (up to `--parts-jingle-extend-max`; default 30 seconds). Only the last line of the section table and the frame count grow. Without it, the jingle is faded out and cut at the end, and a notice says how many seconds were left
  - **Varying across a series:** List files with `+`, like `reveal=answer1.wav+answer2.wav+answer3.wav`, and pick one with `--parts-jingle-index number` (which video in the series this is) (`--parts-jingle-pick cycle|random|shuffle`, `--parts-jingle-seed`). Together with `--parts-jingle-extend`, the video length changes with the length of the chosen piece
  - The volume is set by `@multiplier` (per file) and `--parts-jingle-volume`. You are responsible for the terms of use of jingles
- **Overlaying text on the finished picture (`--parts-finale-text`, `--parts-finale-cta`):** After the answer photo is shown, overlays any number of lines of text that point viewers to the description and so on. `--parts-finale-cta` alone gives 2 default lines suited for this (a pulsing "詳細は説明欄に ↓" on a red band, and "チャンネル登録・高評価もよろしくね" on a dark band). For your own text, use `--parts-finale-text "text"` as many times as you like (each use is one line; `|` also splits lines). Each line appears 1 second after the previous one, and the finished picture is extended until the last line can be read for 2 seconds (`--parts-finale-text-read 0` for no extension)
  - Per-line values are separated by commas (a single value applies to all, and lines without a value use the last one): `--parts-finale-text-size 64,40` (0 for automatic), `-color`, `-weight w8,w6` (Hiragino Kaku Gothic W8, W6), `-shadow`, `-band-color`, `-band`, `-pulse`. The block position is `-pos top|center|bottom`, `-margin` (default 320 pixels for portrait and 48 for landscape; a rough value to avoid the UI at the bottom of short videos) and `-width`; timing is `-delay`, `-step`, `-fade`, `-gap`, `-pulse-speed`
  - It also appears on the full-screen finished picture (the 7th slot caption is not shown). It cannot be used in the reverse type
- **Audio defaults:** The default music volume is 0.8; the sounds generated by `--parts-se synth` are 0.35 for fit-in, 0.9 for big shapes and 0.6 for boxes (change them with `@multiplier`); and the music is lowered under sound effects to 0.3 for the drumroll and 0.2 for the fanfare
- **Landscape:** `--aspect 16:9` gives the landscape format of a regular YouTube video (1280×720). The picture is large on the left (up to 800×672), the parts box is to its right, and boxes enter from the bottom and exit at the top. It suits landscape pictures (times and captions are the same as portrait)
- **Reverse:** `--parts-reverse` gives the reverse type. Photo → shapes gather into the drawn picture (pause) → the combined box enters, and in avalanches the parts leave the picture and return to the box (overlapping in the order tiny → small → medium, starting from the top left of the picture; the parts drift away slowly, then speed up and dive in) → back to the large and extra large boxes → ends paused on an empty canvas (about 50 seconds). No captions (it cannot be used with `--parts-texts`). To turn off avalanches, use `--no-parts-avalanche`. Both portrait and landscape are supported
- **How parts are delivered (`--parts-ui box|stream|shot`):** The default `box` (box UI) carries parts from the boxes. `stream` (stream UI) has no boxes. For ellipses, triangles and rectangles, the parts, all at the same size and in their own colors, flow in from the right, then fly from the left edge to their place in the picture, changing size and opacity as they fit in (for example `kasane in.png out.svg -n 2000 --parts stream.mp4 --parts-ui stream`). For digit shapes (`--shape digit`) it works as follows. A row of digits (by default digit shapes in the color and orientation they will be placed with; with `--parts-stream-look text`, upright characters in a single color) flows from right to left, and a digit cut in half at the left edge flies as it is to its place in the picture, changing size as it fits in (with `text`, the orientation and color also change here). The n-th digit in the row is the n-th shape in placement order. It starts slowly and gradually speeds up. The marked digits (by default the Feynman point of pi) are red, and the whole video slows down from when the mark appears at the right edge until it takes off at the left edge. At the end it transitions to the photo, and you can overlay finished-picture text (`--parts-finale-text`). Music (`--parts-music`) can be used, but sound effects, jingles, the cue table, `--parts-hype` and the box-type options cannot
  - Values are `--parts-stream-*`: `y` (row height position), `size` (height of the parts and digits in the row), `look` (appearance of the digit row; `part` digit shapes in the part's color and orientation, the default / `text` upright characters in a single color; digits only), `color` (only for digit `text`), `shadow`, `lead` (time until the first one takes off), `start` (interval of the first digit), `ramp` (number of digits until full speed), `build` (seconds to stream everything, excluding the slow-motion part), `fly` (flight time), `arc` (bulge of the path), `mark`, `mark-color` (these two are digits only; the mark is a shortcut for the staging script, and `auto` is the default script for src), `mark-step` (seconds per digit during slow motion), `mark-ease` (number of digits over which it shifts into slow motion), `hold`, `fade` (seconds to transition to the photo), `end` (seconds to hold on the finished picture)
  - Example: `kasane in.png out.svg -a 1 -n 2500 --shape digit --digit-order pi --digit-min 5 --digit-tilt 30 --parts stream.mp4 --parts-ui stream`
  - `shot` (shooting UI) also uses no boxes. A crosshair moves to the next part's place and stops, and the part is fired like a bullet from the bottom of the screen. An ×-shaped hit marker flashes where it fits in, and the crosshair kicks up a little with each shot. It starts by aiming one shot at a time and gradually becomes rapid fire. It works with any shape (for example `kasane in.png out.svg -n 2000 --parts shot.mp4 --parts-ui shot`). Values are `--parts-shot-*`: `lead` (time until the first shot), `start` (interval of the first shot), `ramp` (number of shots until full rapid fire), `build` (seconds to fire everything), `aim` (fraction of the time the crosshair moves), `fly` (time until the bullet arrives), `crosshair`, `crosshair-color`, `recoil`, `tracer` (color of the bullet streak), `flash`, `hit`, `hit-size`, `hit-color`, `mag` (number of rounds in one magazine; when it is emptied, firing stops and RELOAD appears; 0 for none), `reload` (reload seconds), `reload-text`, `reload-color` (red by default), `ammo` ("magazines left / magazine count" and "rounds left" at the bottom right; on or off), `ammo-size`, `ammo-color`, `bang` (sound-effect text at the moment of firing; default `BANG!`, empty to show nothing), `bang-rare` (text occasionally shown instead; default `PON!`), `bang-rare-rate` (its rate; default 0.08), `bang-size`, `bang-color`, `bang-time`, `bang-gap` (during rapid fire, one per this interval), `hold`, `fade`, `end`. Music (`--parts-music`) and finished-picture text can be used. Sound effects, jingles, `--parts-hype` and other box staging cannot
- **Starting ground (`--ground`):** Lets you choose the picture before shapes start being placed. If you pass the previous video as is, painting continues from its last frame, so when the videos are joined it looks as if the screen carries over (a still picture can also be passed)
  ```sh
  kasane 次の絵.png out.svg -n 2000 --parts 続き.mp4 --parts-ui stream --ground 前の動画.mp4          # start painting from the previous frame; the background disappears over 10 seconds
  kasane 次の絵.png out.svg -n 2000 --parts 続き.mp4 --parts-ui stream --ground 背景.jpg --ground-fade 0   # keep the background as the ground without removing it
  ```
  - `--ground auto|rrggbb|image|video` (default `auto` = the average color of the drawing area). A color uses that single color as the ground (for the search, the SVG and the video's ground). An image or video (`.mp4`, `.mov`, `.m4v`) is fitted to the whole screen in the parts box video (720×1280; landscape 1280×720), and the first frame is the ground itself. For a video, `--ground-at end|seconds` picks the frame (default is the last frame), and `--ground-fit cover|contain|stretch` sets how it is fitted (default `cover`)
  - **Background-removing form (the default for the parts box video):** The background transitions over `--ground-fade` seconds (default 10) to the ground used without `--ground` (`--ground-fade-start`, `--ground-fade-curve ease|linear`). It disappears no later than when the transition to the photo begins (a notice is printed if it is shortened). It does not affect the search, the SVG, `--movie` or `--quiz`, which are the same as without `--ground`. The row or crosshair of the stream UI and shooting UI appears over the first `--ground-ui-in` seconds (default 0.3)
  - **Ground-keeping form (`--ground-fade 0`; also used when there is no parts box video):** Shapes are searched on the assumption that they are layered on the ground, and the ground picture (the part covering the drawing area, as BMP) is embedded as the SVG's ground too (the SVG grows by several MB). Only the margins of the parts box video return to the current ground color over `--ground-margin-fade` seconds (default 0.7; 0 to keep them). It cannot be used with `--digit-grid` or `-e`
  - The form depends on whether `--parts` is given, so a one-line notice says which form was used. It cannot be used with `--layers`, `--no-paper`, `--video`, `--morph`, `--effect`, or (with an image or video ground) `--parts-reverse`. Write a file whose name is 6 hexadecimal digits as `./abcdef`
  - Joining the videos into one is done outside kasane (for example `ffmpeg -i 前.mp4 -i 続き.mp4 -filter_complex "[0:v][1:v]concat=n=2:v=1[v]" -map "[v]" 1本.mp4`; if there is audio, add `:a=1` and `[0:a][1:a]`)
- **Title:** `--title "何の絵でしょう？|当ててみて"` shows a title in the margin around the picture. In landscape it is one line each in the margins above and below the picture (not shown when the picture is tall and the margins are narrow); in portrait a band is reserved above the picture for one line. It appears from 0.3 seconds and disappears before "正解は・・・". It cannot be used with the reverse type
- **The original photo itself** is included at the end of the video (at the start in the reverse type). When using photos of real people or other people's works, take care with copyright and portrait rights
- The start and end times of each scene are written to a `.txt` with the same name as the video (useful for adding captions in video editing)
- Up to 6000 shapes (the number given by `-n` multiplied by the `-q` factor). Draw with something like `--style mosaic -n 2000`. **To fit in more parts and draw finer detail, use `-n 6000`**: when more than 3000 shapes are placed, an "ultra tiny" box (area under 0.01%) smaller than tiny is added, and avalanches have 4 tiers (still using the caption in slot 5; making it from a landscape picture takes about 40 seconds)
- It takes about 1 minute to make (2000 shapes)
- It can only be used when drawing a single picture (it cannot be used with `--layers` or `--morph`). `--aspect` must be `9:16` (default) or `16:9` (when used with `--quiz` and so on, `16:9` also makes the parts box landscape, and other ratios have no effect on the parts box)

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
| Sway | `mirage` mirage (heat haze), `ripple` ripples, `sway` swaying | Shifts the photo itself (`sway` moves the drawn shapes) | Where to sway (default is the bottom 1/3 or bottom half of the image; for `sway`, the region for selecting the shapes to sway) | Not used (an error if given; for `sway`, the colors to sway) |
| Collapse (one-shot) | `tornado-away` collapses into a tornado, `tornado-build` a tornado builds it up, `sand` turns to sand to reveal the drawn image, `sand-away` turns to sand and vanishes, `wildfire` wildfire reveals the drawn image, `wildfire-away` burns away in a wildfire, `blackhole-away` sucked into a black hole, `blackhole-build` built up from a black hole, `blackhole-move` a black hole moves and builds it up again | All drawn shapes (tornado, black hole); the photo and the drawn image (sand, wildfire) | Not used (an error if given) | Not used for tornado and black hole (an error if given); for sand, the color of the glowing edge (`sand`) or of the ground that appears (`sand-away`); for wildfire, the flame color |

- **Scatter family:** Copies of shapes appear, flutter, and disappear. `sakura` turns pale pink and white shapes into cherry-colored petals, and `petals` turns the selected shapes into petals **in their own colors** (to scatter the flowers of a floral image, pass the flower color to `--effect-color`). With `leaves`, shapes in autumn colors become larger leaves that flutter down, and with `embers`, glowing particles rise from fire-colored shapes (from the bottom of the frame if there are no fire colors). `tornado` spins a vortex at the center of the region and lifts the small shapes inside the region. Only small shapes (0.16 to 1.35% of the image's long side) are used as seeds, and they are thinned out above 5000. If there are no seeds, no video is written
- **Collapse family:** One-shot videos that do not loop. `tornado-away` runs: photo → drawn image → a tornado rises at the base, the fine shapes nearest the base peel off first, get sucked into the vortex, rise, and vanish → empty canvas (a tornado version of the reverse mode of the parts box video). `tornado-build` is its reverse playback: the tornado spits out shapes to build up the image, which finally becomes the photo. Set the tornado's base with `--effect-at X,Y` (coordinates in the original image; if omitted, the center of the bottom edge of the image). `tornado` (the looping tornado) also accepts `--effect-at`. Because the shapes are redrawn as they are, the video is written at the drawing size (long side up to 800). Wind, amount, and `--effect-dim` are not used
- **Black hole:** `blackhole-away` runs: photo → drawn image → a slowly spinning black hole opens, the fine shapes nearest the hole swirl in first, shrinking and fading from the hole's edge inward until they vanish (2.5 seconds each) → the hole closes and the canvas remains. The vortex arms inside the hole and the unevenness of the glowing ring at its edge rotate, so you can see it spinning. `blackhole-build` is its reverse playback: shapes come out of the hole and build up the image, which finally becomes the photo. Set the hole's center with `--effect-at X,Y` (default is the center of the image). Values are set with `--effect-hole-*`: hole radius `radius` (fraction of the short side; default 0.06), spin speed `spin` (revolutions per second; default 0.08; negative for clockwise), time to vanish `fade` (seconds; default 2.5), number of swirls `swirl`, opening `open`, closing `close`, final hold `hold`, order `order near|far|random`, ring `ring`, `ring-color`, hole color `color`, and others (the list is at the end of `kasane -h`). If the length (`--effect-len`) is too short, it is an error before drawing
  - **Golden spiral trail:** `--effect-hole-trail spiral` draws a golden spiral line around the hole with its eye at the hole's center, and `golden` adds a golden rectangle divided into squares. The line is drawn from outside inward as the hole opens (`trail-in` seconds; default 1.5), is shaded like a groove carved into the ground, and the whole figure rotates with the hole (`trail-rotate off` to stop it). By default it winds opposite to the hole's spin, so the line appears to flow into the hole (`trail-flip on` for the same direction). By default its size is the whole frame (it covers the frame however the figure rotates, adding squares until the spiral reaches the hole); writing a number such as `trail-size 9` makes it a multiple of the hole radius. Number of squares `trail-squares`, orientation `trail-angle` (degrees), color `trail-color`, width `trail-width`, opacity `trail-alpha`, opacity of the divisions `trail-grid`, shadow `trail-shadow`. Giving `trail-*` while `trail` is left at `none` (the default) is an error
  - **Move and rebuild:** `blackhole-move` is a single video: shapes are sucked into the first hole (default at 30% across) and fade out, the hole stays open and slides to the second location (default is the first mirrored left to right), and from there shapes come out, fade in, and build up the same image. The hole does not close in between and the ground does not change, so there is no flicker at the seam. Give the locations with `--effect-at` up to twice (the sucking hole and the building hole; if given once, the second is that location mirrored left to right). The travel time is `--effect-hole-move` (seconds; default 2.5), and while building, the hole spins in the opposite direction by default (`--effect-hole-move-spin same` for the same direction). The default length is 24 seconds. Example: `kasane in.png out.svg -q low --effect move.mp4 --effect-type blackhole-move --effect-hole-trail golden`
  - **Overlapping flow (default):** The default for `blackhole-move` is `--effect-hole-flow overlap`. From the start of sucking in to the end of building up, the hole keeps moving slowly from the first location to the second, winding like a snake, and leaves a black streak along its path. Shapes are sucked into the hole where it is at that moment, and after `--effect-hole-lag` seconds (default is the larger of (length − 2 × (2 + open)) ÷ 3 and 2 × fade; 6 seconds for 24 seconds; with two images (`--effect-hole-to`), × 0.6 instead of ÷ 3, so the second image appears later; 10.8 seconds for 24 seconds) they come out of the hole where it is then and return to their original places, so sucking in and building up overlap (the shorter the lag, the longer the overlap). The winding is set with `--effect-hole-path snake|straight`, `snake-amp` (fraction of the short side; default 0.12), and `snake-waves` (default 1.5); the streak with `streak` (opacity; default 0.6; 0 for none), `streak-width` (multiple of the hole radius), `streak-life` (seconds until it fades; 0 to never fade), and `streak-color`. The form that sucks in while stopped and builds up after moving is `--effect-hole-flow sequential` (uses `--effect-hole-move`)
  - **Two images:** With `--effect-hole-to image`, the input image (the first) is sucked in and the second image is built up (`blackhole-move`). The second image is drawn at the same size as the input (cropped from the center) with the same settings, and its shape type and count can be changed with `--effect-hole-to-shape` (same syntax as `--shape`; `digit` cannot be used) and `--effect-hole-to-n`. The ground color shifts smoothly from the first image's to the second's, and the video ends on the second photo. The first image finishes being sucked in early (`--effect-hole-suck fraction` shrinks the window in which shapes start being sucked in; if omitted, 0.6 with the overlapping flow and 1 with `sequential`; 1 gives the same window as the second image). It cannot be used with `--movie`, `--quiz`, `--parts`, or `-e`. Since two images are drawn, it takes about twice as long. Example: `kasane a.png out.svg -q low --effect two.mp4 --effect-type blackhole-move --effect-hole-to b.png --effect-hole-to-shape triangle`
  - **Connecting to another image:** With `blackhole-move`, another image can be written in a single video (`--effect-hole-to` above). To join two videos, follow an away video with a build video of another image (or the same image drawn in another style), so that a different figure builds up from the hole after the first is sucked in. Write both with the same `--aspect` (so the frame sizes match). Since build runs backward in time, it spins opposite to away if `--effect-hole-spin` is left the same (to match the direction, make build's `spin` negative). `--effect-hole-hold 0` shortens the time the hole is closed at the seam. The canvas color is each image's ground color, so blend the seam within 0.5 seconds: `ffmpeg -i away.mp4 -i build.mp4 -filter_complex "[0][1]xfade=transition=fade:duration=0.4:offset=11.6,format=yuv420p" both.mp4` (offset is the length of away − 0.4)
- **Swaying:** `sway` is a loop in which shapes of the given colors and the shapes near them sway in the wind. Specify any number of color sets with `--effect-sway color,color[:tol=difference][:amp=strength][:speed=speed][:near=nearby range][:region=file+file…]`, and each set can have its own strength, speed, and region (defaults tol 48, amp 1, speed 1, near 0.022). For a single set, `--effect-color color` also works. Nearby shapes move along with them, so flowers sway together with their white rims. Large shapes that paint the ground do not move. The drawn image is redrawn at a long side of 1280, and the number of swings is rounded to an integer for looping (speed 1 is 8 swings in 12 seconds). Thin stems blur slightly
- **Flowing image (petal group):** `sakura`, `petals`, and `leaves` also accept `--effect-slide direction[,speed]`. The image flows as mirrored tiles, and petals flutter off from their position on the image at the moment they take off. So that the loop connects, the speed (and direction) is rounded to "an integer multiple of two image widths per loop length" (the rounded value is printed in a notice)
- **Sand:** With `sand`, while the image flows, the photo crumbles into sand from one point (`--effect-at X,Y`; default is the center of the image), its edge glows orange, and the drawn image appears underneath (drawing with `--style sketch` reveals a line drawing). `sand-away` leaves a dark ground. The image flow is set with `--effect-slide direction[,speed]` (direction in degrees: 0 right, 90 up, 180 left, 270 down; speed as a fraction of the image width per second, 0 to 0.5; default `180,0.09`; `none` for no flow), and the image is tiled with mirrored copies up, down, left, and right. Sand grains fly in the direction of the flow (can be changed with `--effect-wind`). The amount is the number of grains. Drawn at a long side of 1280
- **Wildfire:** With `wildfire`, the photo catches fire at one point (`--effect-at X,Y`; default is the bottom center at 0.5 across and 0.9 down) and the fire spreads irregularly through uneven flammability, wind, and spot fires. Ahead of the front it scorches, the front burns raising tongues of flame, behind it turns to char, and the char crumbles in patches to reveal the drawn image underneath. Smoke and embers rise too. `wildfire-away` leaves a burnt-field ground
  - **Showing a video underneath:** Writing with `--effect-alpha` (`.mov`) makes the burnt-out areas transparent. Put any video underneath in an editing app and it appears from the wildfire's trail. Use **normal** blending (the photo is included, so do not use additive). With transparency, `wildfire` and `wildfire-away` produce the same video. ProRes is large: about 470MB for 15 seconds at 1280×966
  - Flow: the photo stays as is for `hold` seconds (default 1.5) until it catches fire → the fire spreads → in the last few seconds (default 4 seconds; determined by the lengths of burning, char, crumbling, and smoke) it settles on what is underneath. If you lengthen the values so that the spreading time falls below 3 seconds, it is an error, and the required length is printed in a notice
  - **Showing another image underneath:** `--effect-under image`. Instead of the drawn image (`wildfire`) or the burnt field (`wildfire-away`), that image appears from the burnt trail. The image is cropped from the center to the photo's aspect ratio and resized to match. It cannot be used with `--effect-alpha` (with transparency nothing underneath is included, so place it in an editing app)
  - **Burning in succession:** Writing `--effect-under` any number of times burns stage by stage: photo → 1st image → 2nd image … (up to 8 images). After the previous stage has burned out and its smoke has cleared, the next stage's image is shown for `hold` seconds and then catches fire. The last image is left at the end (`--effect-fire-last burn` burns the last image too, revealing the drawn image or the burnt field). Per-stage values are listed in stage order separated by commas, like the finished-form text of the parts box (missing stages use the last value): `--effect-fire-spread 25,15`, `--effect-fire-hold 1.5,3`. Write `--effect-at` once per stage for the ignition points (if omitted, cycles through bottom center → bottom left → bottom right). The upper limit when fitting the length is 180 seconds. To start burning the next stage before the previous one has burned out, use `--effect-fire-overlap seconds` (how much earlier the next fire starts; comma-separated per stage boundary. The next stage's fire shows through the burnt-out parts of the previous stage, and the flames, smoke, and embers fade in over `--effect-fire-fadein seconds`. Default 0, no overlap)
  - **Flame color and motion:** Color set `--effect-fire-palette natural|blue|green|purple|white|rainbow` (comma-separated per stage; `natural` uses the `--effect-color` color, and `--effect-color` can also be listed per stage with commas). Core and end colors are `--effect-fire-core-color` and `--effect-fire-deep-color` (per stage; `auto` takes them from the set). `--effect-fire-cool` makes slower-burning areas cool to red, and `--effect-fire-tint` shifts the flames toward the colors of the image appearing underneath (not used with the burnt field or transparency). Motion: `--effect-fire-rise` (how fast the tongues flow), `tongue-width`, `tongue-len`, `smoke-life`, `spark-life`, flicker `flicker` (default 0.15; 0 for none), gust `gust`, `gust-period`. Example: `--effect-fire-palette natural,blue --effect-fire-gust 0.5`
  - **Effects on the surroundings:** Reflected glow `--effect-fire-glow` (lights the unburned image with the flame color), light bloom `bloom`, heat haze `haze` (`haze-len`, `haze-speed`), reach radius `reach`, flash at ignition `ignite` (`ignite-len`, `ignite-radius`; also small for spot fires) and screen shake `ignite-shake` (default 0), ash `ash` (`ash-life`, `ash-color`, `ash-size`, `ash-rise`). Each is off at 0. Usable with transparency too (the heat haze does not distort what is underneath the transparent areas)
  - **Burn styles:** `--effect-fire-style paper` gives the look of burning paper (a wide brown scorch ahead of the front, a thin glowing edge advancing, and what is underneath appearing right behind the scorched edge; no spot fires, small flames, more ash). The style only switches the defaults of `--effect-fire-*` values you did not write to the paper set; values you write take precedence (`--effect-fire-style paper --effect-fire-flame 0.8`, etc.). Scorch strength and color are `--effect-fire-scorch` and `--effect-fire-scorch-color`
  - **Video layers:** Videos (`.mp4`, `.mov`, `.m4v`) can be used for the input and for `--effect-under` (they can be mixed with images). A video on the burning side keeps playing while it burns, and a video underneath plays from where it appears. The drawn image (SVG) comes from the input video's frame at `--effect-video-start` seconds. Layer 0 is the input and layer k is the k-th `--effect-under`; per-layer values are comma-separated: start time `--effect-video-start`, when to start playing `--effect-video-from start|reveal` (default `reveal` starts once it becomes visible), what to do when it runs out `--effect-video-end loop|hold`. Audio is `--effect-video-audio none|follow|layer number` (default `none`; `follow` moves the audio from layer to layer as the burning passes on. Volume `--effect-video-volume`, `--effect-video-audio-fade-in`, `fade-out`, `curve`, `xfade`. Not usable with transparency). Example: `kasane top.mp4 out.svg -q draft --effect fire.mp4 --effect-type wildfire --effect-under bottom.mp4 --effect-fire-spread 15 --effect-video-audio follow`
  - **Inserting sounds and the cue list:** No sound by default. Insert your own sound files with `--effect-fire-se type=file[@scale],…` (same syntax as the parts box's `--parts-se`; scale 0 to 2). `ignite` (a stage's fire), `spot` (spot fires), `peak` (the moment of most burning), and `end` (end of a stage; the end of the last stage is the end of the video, so it does not play) play once, and `burn` repeats throughout the burning with its loudness following the burning area (`--effect-fire-se-follow 0` for constant). Values: `--effect-fire-se-volume`, `se-follow`, `se-xfade`, `se-fade-in`, `se-fade-out`. With video layer audio, the two are mixed. Not usable with transparency. Example: `--effect-fire-se burn=fire_loop.wav,ignite=match.wav@0.8`. `--effect-fire-cues on` writes `{video name}.cues.txt` (times of fires, spot fires, the moment of most burning, and stage ends; same format as the parts box cue list) (can be written with transparency too)
  - **Burn speed:** `--effect-fire-spread seconds` (3 to 55) sets how long the fire takes to spread. The longer it is, the slower it burns. If `--effect-len` is not given, the length is fitted to "until ignition + spreading + ending" (e.g. `--effect-fire-spread 25` gives 30.5 seconds). If `--effect-fire-spread` is not given, the spreading time is determined from the length (9.5 seconds for the default 15 seconds)
  - Wind: the fire spreads faster downwind of `--effect-wind degrees` (default 90 = up), and flames, smoke, and embers lean. Its strength is `--effect-fire-bias`. The flame color is `--effect-color` (default `ff8c28`; the core shifts brighter components toward white). The amount of embers is `--effect-amount` and `--effect-fire-sparks`
  - All values can be changed with `--effect-fire-*` (same form as the parts box's `--parts-hype-*`; the list, ranges, and defaults are at the end of `kasane --help`): `spread` (spreading time), `hold` (until ignition), `fuel` (unevenness; 0 for round), `patch` (size of the unevenness), `bias` (wind strength), `spots` (number of spot fires), `rough` (jaggedness of the front), `heat` (scorch), `burn` (burning duration), `char` (char duration), `fade` (crumbling duration), `flame` (flame height; 0 for none), `smoke` (amount of smoke; 0 for none), `sparks` (embers; 0 for none), `char-color` (char color), `smoke-color` (smoke color), `ground` (ground color for `wildfire-away`)
  - Drawn at a long side of 1280 (the photo from its original resolution; the drawn image is redrawn by scaling up the shapes). 15 seconds at 1280×966 takes about 6 seconds including drawing (Apple M4)
- **Color:** `--effect-color rrggbb,…`. For the scatter family, shapes whose fill color (SVG `fill`) is within a difference of 48. The fill color of a semi-transparent shape leans brighter or deeper than how the photo looks. If not given, the colors of confetti and butterflies are taken from the photo (up to 6 vivid colors, most frequent first)
- **Wind direction:** `--effect-wind degrees` (0 right, 90 up, 180 left, 270 down). The default depends on the type (sakura 180, snow 200, rain 250, shooting star 210, etc.). Giving it to a type that does not use wind is not an error; a notice says it is "not used" (the same goes for amount)
- **Amount:** `--effect-amount multiplier` (0.1 to 5; default 1). For `sakura`, `petals`, and `leaves`, `--effect-count number` (1 to 10000) sets the average number of petals or leaves on screen at the same time (it generates, counts, and adjusts the multiplier until it matches; the notice shows "average X at a time"). **Length:** `--effect-len seconds` (10 to 60; default 15; 24 for `blackhole-move`, and for wildfire it fits the burning time). `--seed` changes how things scatter (it also changes the drawn shapes slightly)
- **Darkening the background:** `--effect-dim fraction` (0 to 1; default 0). The light family stands out in dark areas, so add about `--effect-dim 0.5` for bright photos. Snow and rain are also hard to see on bright photos
- **Lightning:** The whole frame brightens for an instant. For people sensitive to light, flashes are limited to 3 in any 1 second
- **Size:** Written at a size whose long side (including margins) is up to 1920. If the input is larger than the drawing size (long side 800), the background is made from the original resolution (passing the original image directly gives a sharper result). If you change the frame ratio with `--aspect 9:16` or similar, the margins are filled with a blurred image, and falling things also appear in the margins
- The background is the photo before the style's preprocessing (even with a style, the background stays the photo; the seed colors are the colors after the style). Even for types that do not use shapes, the SVG is drawn (drawing fast with `-q draft` gives the same video)
- Usable only when drawing a single image (cannot be used with `--layers` or `--morph`). Can be given together with `--movie`, `--quiz`, and `--parts`
- **Exporting with transparency:** `--effect-alpha` (`--effect` must be `.mov`). Writes only the effect, without the photo, as ProRes 4444 with alpha. By layering it with photo or person layers in an editing app, you can put the sky behind a person, snow in front and behind, and so on. Usable with the scatter, fall, and light families, and with sand and wildfire (not usable with the sway family or the tornado and black hole types of the collapse family, since they move the photo itself)
  - **Sand (`sand`, `sand-away`):** The photo is included, and the crumbled parts become transparent (only the crumbling photo, sand grains, and the glowing edge). What appears underneath (the drawn image, the dark ground) is not included, so place any image or video underneath in an editing app. To place the drawn image, make it a PNG and place it at the position and size given in the notice. When the image flows, what is underneath does not flow, so to get the same image as without transparency, use `--effect-slide none`
  - **Wildfire (`wildfire`, `wildfire-away`):** Unburned photo, scorch, flames, and char are opaque, burnt-out areas are transparent, and areas mid-crumble and smoke are semi-transparent. What is underneath is not included. Use normal blending. The glow of the embers (additive) looks slightly darker over burnt-out areas than without transparency
  - The frame size and image placement are the same as without transparency, and the notice shows "image at top-left (x, y), width×height". The `--aspect` margins are also transparent (the blurred image is not included)
  - Blending: semi-transparent types (scatter family, fall family, moon, rainbow, butterflies) are blended with **normal**. Types that only add light (`embers`, `fireflies`, `aurora`, `meteor`, `meteor-shower`, `lightning`, `sparkle`, `stars`, `sun`) give the same brightness as without transparency when blended with **additive** (with normal blending, the light looks weak over bright photos)
  - `--effect-dim` is included as a black semi-transparent film (it only takes effect with normal blending)
  - The alpha is straight (colors not multiplied by alpha). If edges blow out white or turn dark, choose straight in the editing app's footage settings
  - ProRes is large: about 105MB for snow at 15 seconds in portrait 1016×1804. The time it takes is about the same as without transparency
- Generation takes about 5 seconds for 15 seconds at 1016×766, and about 11 seconds for 60 seconds in portrait 1016×1804 (`-q low`). The collapse family takes about 30 seconds including drawing, even with 44,391 shapes (`-q normal`)

## Transparent images and early stopping

- **Draw only the subject (make the background transparent):** If you pass the subject's area (a polygon or a black-and-white image) to `--region`, nothing is drawn outside the area and it becomes transparent. You can make the black-and-white image of the area with `scripts/cutout.py` (for a plain, nearly single-color background, the tool alone is enough; for a background such as sky and a cityscape, combine it with a polygon that roughly encloses the subject. Usage is in the comment at the top of the tool)
- **Make the ground transparent:** Adding `--no-paper` to `sketch`, `pencil`, `blueprint`, or `chalk` makes the paper color (white, blue, dark green) transparent and leaves only the lines (an SVG `<mask>`. Browsers and sips can render it)
- **Images with transparent areas** (PNG logos, icons, cut-out photos): only the opaque areas (α ≥ 128) are drawn, and the transparent areas stay transparent in the SVG. When shrinking, only the opaque pixels are averaged, so the outlines do not turn black. Semi-transparent areas (shadows, etc.) are treated as opaque where they are more than half opaque. In videos, transparent areas are shown as white. `--morph` ignores transparency. `scripts/quality.sh` compares only the opaque areas of the input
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

The keys are `n` (number of shapes), `region`, `holes`, `fill`, `grow` (in pixels of the original image), `depth` (parallax strength 0 to 1), and `shape` (shape type; can differ per layer). Names are alphanumerics, `_`, and `-`, starting with a letter.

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

| Option | Range | Default | Meaning |
|---|---|---|---|
| `--digit-order` | `free`, `pi`, `random`, a digit sequence | `free` | Constraint on the order of digits placed (`free` also searches for the digit. `random` builds a random sequence from the allowed characters (determined by `--seed`). A digit sequence is repeated. Anything other than `free` searches only one shape per round, so it is slower) |
| `--digit-font` | PostScript name | `HiraginoSans-W8` | Font to take glyphs from |
| `--digit-min` | 0.5 to 100 | 4 | Lower bound on half the glyph height (in evaluation pixels). Raising it makes digits easier to read |
| `--digit-curve` | 1 to 32 | 6 | Number of segments a glyph curve is split into |
| `--digit-tilt` | 0 to 180 degrees | 180 | Allowed tilt range for glyphs (±. 180 is free. Use 30 or so to tell 6 from 9) |

- The default (semi-transparent, 45000 shapes) comes close to the original, but the digits overlap and cannot be read. To show the digits, use `-a 1` (opaque), `-n 1500 to 3000`, and `--digit-min 5 to 7`
- The SVG writes each glyph only once in `<defs>` and places it with `<use>`
- In the parts box video (`--parts`), digit shapes fly in as well. Instead of text for the ratio and count, the meter (`--parts-hype`) lines up as many digits as have arrived, packed from the right, and they disappear from the left when they overflow (with `--digit-order pi`, 3.14159…. `--parts-hype-meter-digits off` gives the text for the ratio and count). For pi, the Feynman point (999999 at decimal places 762 to 767) is red; only there the whole video slows down to show one digit at a time, stops for 1 second, and then scrolls slowly until it is cut off at the left edge (this is pi's default script `pi-feynman`. You can write freely what to emphasize in a staging script; see "Staging script" below. The values are `--parts-hype-meter-digits-mark`, `-mark-color`, `-mark-step`, `-mark-hold`, and `-mark-scroll`. With `--parts-hype-meter-digits-mark-slow meter`, the video is not slowed; only the meter's sequence is delayed and later catches up at the speed of `--parts-hype-meter-digits-catch`)
- In the stream UI without a box (`--parts-ui stream`), the digit sequence flows in from the right and turns into digit shapes at the left edge, which fall into place (see the parts box video section)

#### Staging script (`--parts-script`) and digit sequence files

You can write the staging of the parts box video (the meter of the box UI, and the stream UI) as a script text tied to the content of the src (the source of the sequence of characters to place). kasane does not know whether the src is pi, e, or lyrics; the script looks only at the content and positions of the sequence. The Feynman point of pi is also a single line of the built-in script `pi-feynman` (`find=999999 color=auto slow=auto hold=auto ease=auto scroll=auto`).

```text
# e.script (1 line = where + what. From a # at the start of a word to the end of the line is a comment)
find=999      color=ffd60a slow=0.4 ease=6   # make 999 in the sequence (every match) yellow and slow
find=777      color=34c759 slow=0.3
n=101-110     color=#ff2d55                 # shapes 101 to 110 (color only)
every=100     color=ffffff                  # every 100th
```

```sh
scripts/digits.sh e 2600 > e.txt     # digits of e into an src file (pi, e, phi, sqrt2, ln2)
kasane in.png out.svg --shape digit -a 1 -n 600 --digit-min 5 --digit-tilt 30 \
  --digit-order-file e.txt --digit-order-file-as digits --digit-order-point on \
  --parts out.mp4 --parts-ui stream --parts-script e.script
```

| Where | Meaning |
|---|---|
| `find=value` | Searches left to right, without overlap, in the concatenated labels of the sequence elements (a single character, a whole kaomoji), and takes every match aligned to element boundaries. Cannot be used when the order is `free` |
| `n=a-b`, `n=a`, `n=a-` | Positions in the sequence (shape numbers in placement order. 1-based, both ends inclusive. `a-` runs to the end) |
| `every=k` | Every k-th |

| What | Meaning | Applies to UI |
|---|---|---|
| `color=rrggbb\|auto` | Character color | stream, box (meter) |
| `slow=seconds\|auto` | Sets the interval for showing one character to these seconds (only slows down) | stream, box |
| `hold=seconds\|auto` | How long to stop once all are shown | box |
| `ease=characters\|auto` | Number of characters for easing into and out of the slowdown | stream |
| `scroll=seconds\|auto` | Interval per character for scrolling away after the stop | box |

- `auto` is the value of that UI's mark option (stream UI: `--parts-stream-mark-color`, `-mark-step`, `-mark-ease`; box UI: `--parts-hype-meter-digits-mark-color`, `-mark-step`, `-mark-hold`, `-mark-scroll`). Keys not written have no effect. An effect the UI does not have is skipped silently with `auto`, or with a notice if a number is written
- For values that apply to the same character, the later line wins, key by key
- `--parts-script` can be given any number of times, and the lines are joined in the order given. It is resolved in this order: a built-in name (`pi-feynman`), `none` (no script), then a file path (for a file with the same name, use `./none`)
- If `--parts-script` is not given and the mark options are `auto`, the src's default script is read (currently only pi → `pi-feynman`). Writing a range in a mark option serves as a shortcut for a script line (the first range gets color and timing effects, from the second on only color). `off` means no marks. Positions in the mark options are decimal places (the Feynman point is 762-767), while `n=` in a script is the sequence position (763-768)
- Cannot be used with the shooting UI (`--parts-ui shot`). `t=`, `cue=`, `speed`, `zoom`, `shake`, `flash`, `text`, and `se` cannot be used (they are reserved for a future version)
- Digit sequence files: `--digit-order-file name.txt --digit-order-file-as digits` reads a file containing only 0 to 9 and whitespace as a digit sequence (the same as a digit sequence for `--digit-order`; the box UI meter can also use it). `scripts/digits.sh name digit_count` computes the digits of an irrational number with `bc` and writes out only the digits (it computes extra and cuts. Leading 0 is dropped)
- `--digit-order-point auto|on|off`: whether to write a decimal point after the first character in the meter and the flowing sequence (`auto` is on only with `--digit-order pi`). With `on`, e also flows as `2.718…`
- Cannot be used together with `--layers`, `--morph`, `--effect`, or styles with edge lines or grids (`stainedglass`, `pixelart`)

#### Drawing with any characters or text (character shapes, `--digit-order-text`)

Instead of digits, any characters can be searched for and layered, the same as with pi (character shapes). `--digit-chars` sets the character set, and `--digit-order random` places them in random order. `--digit-order-text` and `--digit-order-file` place characters in the order of a text (a cheering message, lyrics, etc.) (text order; the character set is taken from the text). If the text is shorter than the number of shapes, the rest is filled with shapes (`--digit-order-fill`). A file of any format can be read as characters (`--digit-order-file-as`. Reading an image or executable with `bytes` gives a "binary-looking" character sequence).

```sh
kasane in.png out.svg --shape digit --digit-chars "ニサ京エカ水日月空鳥心東森" --digit-order random -n 1500 --parts out.mp4 --parts-ui stream
kasane in.png out.svg --shape digit --digit-order-text "がんばれ！いつも応援してるよ。" -n 1500 --parts out.mp4 --parts-ui stream
kasane in.png out.svg --shape digit --digit-order-file lyrics.lrc -n 3000 --digit-tilt 30 --digit-min 8
kasane in.png out.svg --shape digit --digit-order-file photo.jpg --digit-order-file-as bytes -n 1500   # the bytes of an image file as characters
kasane in.png out.svg --shape digit --digit-order-text "がんばれ！" --digit-order-fill ellipse,rect,triangle -n 1500
kasane in.png out.svg --shape digit --digit-order-text "がんばれ！" --digit-order-fill kaomoji -n 1500 --parts out.mp4 --parts-ui stream
```

| Option | Range | Default | Meaning |
|---|---|---|---|
| `--digit-order-text` | text | empty (not used) | Place characters in the order of this text. Spaces and line breaks are skipped |
| `--digit-order-file` | file | empty (not used) | File with the text for text order (any format. How it is read is below) |
| `--digit-order-file-as` | `text`, `lossy`, `bytes`, `hex` | `text` | `text` reads the whole file as UTF-8 text (an error if it cannot be read. For timestamped lyrics (LRC), lines without a time tag are not read, lines are sorted by time, and in-line times `<min:sec.xx>` are removed). `lossy` skips bytes that cannot be read as UTF-8. `bytes` makes 1 byte 1 character (Windows-1252. The start of a PNG is `‰PNG`). `hex` makes 1 byte 2 hexadecimal characters (`89504E47…`). `lossy`, `bytes`, and `hex` read only until the placeable characters reach the number of shapes |
| `--digit-order-file-max` | 1 to 4096 MiB | 16 | Upper limit for reading the file (`lossy`, `bytes`, and `hex` stop here; `text` is an error if it exceeds it) |
| `--digit-order-fill` | same syntax as `--shape`, `repeat`, `kaomoji` | `ellipse` | Shapes that fill the rest when the text is shorter than the number of shapes. Listing them like `ellipse,rect,triangle` picks one at random for each shape. `repeat` repeats the text from the start. `kaomoji` fills with kaomoji (below) |
| `--digit-order-fill-kaomoji` | kaomoji separated by spaces | empty (the 20 built-in ones) | List of kaomoji used for filling. Kaomoji containing spaces cannot be written |
| `--digit-order-fill-kaomoji-whole` | 0 or more | 40 | How many of the first kaomoji fill shapes make a whole kaomoji into a single shape (a large shape). After that, the kaomoji's characters are placed one by one |

- Characters are placed at their position within the glyph box (they can be read as text in the stream UI band). Full-width and half-width characters may be mixed
- The text is cut where the placeable characters reach the number of shapes. Characters not in the font (emoji, etc.) and characters without outlines are skipped, and their kinds and count are reported. If the text has more than 255 distinct characters, it is cut just before the 256th distinct character. `--digit-chars` allows up to 64 characters
- When filling with shapes, the characters of the text are placed as the first large shapes and end up under the later shapes, so they are barely visible in the finished image. In the parts box video, the characters are visible in the band and while flying. Characters are searched one shape per round, and fill shapes `--batch` at a time
- When filling with kaomoji, kaomoji are chosen at random from the list (determined by `--seed`). Kaomoji containing characters the font cannot place are excluded. Whole kaomoji are wide, so their size is searched so that the width balances with a single character, and they also flow as long horizontal items in the stream UI band. Color emoji (😀, etc.) have no outlines in the font, so they cannot be used
- The order of the placed characters can be read back from the SVG (with `hex`, it is the file's leading bytes themselves). Do not pass files containing secrets
- Character size is determined by the search, so the first characters are as large as the screen and can face any direction. To make them readable, use `--digit-tilt 30` and raise `--digit-min`. Characters in the stream UI band flow with the color and orientation they will be placed with (for white, upright text, use `--parts-stream-look text`)
- Text order cannot be used together with `--digit-order`, `--digit-set`, `--digit-chars`, `--digit-grid`, or embedding text (`--digit-message`), and `random` and text order cannot be used with `--video`. `random` cannot be used with the grid. Characters are not lined up in the parts box meter
- The SVG does not contain the text itself, only the number of characters (to recreate it, you need the text file)

#### Treating a line, a chunk, or an image as one part (`--digit-order-unit`)

You can choose what counts as one part when splitting a text-order src. If you write one kaomoji per line, each kaomoji becomes a single shape as a whole. The shape (silhouette) of an image whose path is on a line can also be a part.

```sh
# 1 line = 1 part (a kaomoji or "I love you" becomes one shape as a whole; spaces stay empty)
kasane in.png out.svg --shape digit --digit-order-file kao.txt --digit-order-unit line --digit-order-fill repeat -n 1500
# Use image shapes as parts (one path per line, relative to the src file)
kasane in.png out.svg --shape digit --digit-order-file icons.txt --digit-order-unit image --digit-order-fill repeat -n 1500
# Choose per line with a prefix symbol (no symbol: one character at a time; = whole; @ image; \ do not read the next character as a symbol)
kasane in.png out.svg --shape digit --digit-order-file mix.txt --digit-order-unit mixed --digit-order-fill repeat -n 1500 --parts out.mp4 --parts-ui stream
```

Example of `mix.txt` (zsh expands a `=` at the start of a word, so quote the text when you write it directly in `--digit-order-text`):

```text
きみに届け
=(・∀・)
@icons/heart.png
\=は等号
```

| Option | Range | Default | Meaning |
|---|---|---|---|
| `--digit-order-unit` | `char`, `line`, `word`, `image`, `mixed` | `char` | `char` takes one character at a time (the default). `line` turns one line (without leading and trailing spaces) into one glyph as a whole. `word` takes each space-separated chunk as a whole. `image` treats each line as the path of one image. `mixed` chooses by the prefix symbol of each line |
| `--digit-order-unit-max` | 1 to 64 | 16 | Maximum number of placed characters in one chunk (spaces are not counted; a longer chunk is cut from the start and a notice is printed; `line`, `word`, `mixed`) |
| `--digit-order-prefix-whole`, `-image`, `-escape` | 1 character | `=`, `@`, `\` | Prefix symbols for `mixed` lines. `\` is removed only when the next character is a symbol character (`\(^o^)/` stays as-is) |
| `--digit-image-threshold` | 0 to 1 | 0.5 | Threshold for the image shape. For an image with transparency, the shape is where opacity is at or above this value; for an image without it, the shape is where brightness is darker than this value |
| `--digit-image-invert` | `off`, `on` | `off` | Take the shape from the other side of the threshold |
| `--digit-image-size` | 16 to 1024 | 128 | Size used to build the shape (pixels on the long side; small images are not enlarged) |
| `--digit-image-simplify` | 0 to 8 | 1 | Outline simplification (pixels) |

- Single characters, chunks, and images are listed in one table in the order they first appear in the src (up to 255 kinds; beyond that, the list is cut before the 256th part). The same chunk or the same image counts as one kind however many times it appears
- A chunk is the shape of its characters laid out horizontally by their advance widths. Because it is wide, its size is searched so that its width balances. An image shape has the height of its bounding box matched to the height of the glyph frame
- Images can be BMP, PNG, JPEG, or any other format the OS can read (Apple OSes only). The shape is filled with one color; the image's colors are not used. An image that cannot be read or whose shape is empty is an error with the line number
- When the unit is not `char`, only `--digit-order-file-as text` is allowed, and `--digit-order-fill kaomoji` cannot be used. `image` does not use a font, so `--digit-font` and `--digit-curve` cannot be given
- In the script (`--parts-script`), `find=` matches the sequence of placed characters for a chunk (without spaces; `find=Iloveyou`) and the written path for an image (`find=icons/heart.png`)
- The SVG records only the number of parts (`digit-order-text=Nparts`) and the splitting settings; it does not record the text or image paths
- `examples/icons/` (`flower.png`, `heart.png`, `ring.png`) are black-and-white icons drawn for this README

#### Digit grid and 0/1 screen (`--digit-grid`, `--style binary`)

Digits are laid out in a grid, one character per cell (no search). Each character's color matches the image, and which character to place is decided by the pick method. `--style binary` is a preset for a "bit screen" of only 0 and 1 (black background, 96 columns). Up close it is a sequence of 0s and 1s; from a distance it is the picture.

```sh
kasane in.jpg out.svg --style binary
kasane in.jpg out.svg --style binary --digit-grid 48 --digit-grid-pick ordered
kasane in.jpg out.svg --shape digit --digit-grid 64 --digit-order pi -a 1 -s 1200   # pi runs from the top left
```

| Option | Range | Default | Meaning |
|---|---|---|---|
| `--digit-set` | characters 0 to 9 | `0123456789` | Digits that may be placed (free search also picks from these) |
| `--digit-grid` | 0, 2 to 512 | 0 | Number of columns in the digit grid (0 means not used) |
| `--digit-grid-gap` | 0 to 2 | 0.15 | Gap between characters (as a fraction of the character box) |
| `--digit-grid-pick` | `auto`, `diffuse`, `ordered`, `ink`, `delta` | `auto` | How characters are picked. Cells that differ more from the background get characters with more ink (0 has more ink than 1). `diffuse` is error-diffusion dithering (0s and 1s mix); `ordered` is ordered (table) dithering (a regular pattern; characters change less often in videos); `ink` uses equal steps (clumps of the same character); `delta` picks the best-matching character (with free colors it leans toward inky characters; meant for limiting colors with `--palette`). `auto` is `diffuse` for a single image and `ordered` with `--video` |
| `--digit-grid-norm` | `rank`, `abs` | `rank` | How the difference from the background is normalized (`rank` uses the rank within the frame, so the ratio of 0s to 1s does not depend on the image's brightness) |
| `--digit-grid-min` | 1 to 512 | 8 | Lower limit of columns for the coarse steps with `--video` |
| `--digit-grid-hold` | 0 to 1 | 0.1 | How strongly the previous frame's characters are kept with `--video` (cells whose difference from the background changes little keep their character; 1 keeps the first character) |

- Character size is set by the number of columns and the evaluation size (`-s`). If the characters of the finest grid are smaller than `--digit-min`, it is an error, and the `-s` that would be enough is printed
- If there is an order constraint (`--digit-order`) or a text to embed (below), those characters are placed in cell order (from the top row, left to right within a row), and only the colors are matched
- Cannot be combined with `-n`, `-k`, `--batch`, `--pow`, `--seed`, `--digit-tilt`, `--movie`, `--quiz`, `-e`, `--region`, or `--holes`. Can be used with `--video` (the columns are divided by 2 along the granularity, so the grid gets twice as fine at each step)
- Can also be used with the parts box video (`--parts`). In the stream UI (`--parts-ui stream`) and the shooting UI, columns of 0/1 flow by and the characters drop in one at a time in cell order (from the top row), filling the screen as if it were being printed. When a text is embedded, the flowing columns are the text's bits. The box UI splits into boxes by area. Cells are limited to 6000, so give the number of columns (for example `--style binary --digit-grid 48 --parts out.mp4 --parts-ui stream`; if it is over the limit, the largest number of columns that fits for that image is printed). For images with transparency, characters in transparent cells also fly as parts

#### Character grid and line AA (`--digit-chars`, `--style aa`, `--digit-text`)

In the digit grid, you can place any characters you like instead of digits. Characters are placed at their position within the font's glyph frame, so `＿` lines up at the bottom, `ー` in the middle, and `⌒` at the top. `--style aa` is the "line AA" preset: it turns the image into line art, then picks, from line characters, the character that matches the lines in each cell. With `--digit-text`, the grid can be written out as text, line by line.

```sh
kasane in.png out.svg --style aa --digit-text out.txt
kasane in.png out.svg --style aa --digit-chars "　／＼｜＿ー（）ノ丶ヽ〉〈⌒くし" --digit-grid 80
kasane in.jpg out.svg --style binary --digit-text bits.txt      # text of 0s and 1s
```

| Option | Range | Default | Meaning |
|---|---|---|---|
| `--digit-chars` | 1 to 64 characters | empty (not used) | Characters placed instead of digits. In a grid, half-width and full-width spaces are a "place nothing" candidate (line AA includes them). Without a grid, these are character shapes (the section above) |
| `--digit-text` | file | empty (not written) | Write the grid's characters as text, line by line (UTF-8, LF. Space characters and invisible characters whose color equals the background become spaces; if the characters are full-width, full-width spaces) |

- Line AA suits images with clear outlines (illustrations, screens, logos). In photos with lots of fine patterns, the lines scatter
- In a grid, all characters must have the same advance width (a monospaced font, or only full-width characters). Otherwise it is an error. You can change the font with `--digit-font`
- In a grid, cannot be combined with `--digit-order`, `--digit-set`, or embedding text (`--digit-message`). The `auto` pick method is `delta` (best-matching character), and with `--video` characters are kept based on the remaining difference between the previous character and the new one (`--digit-grid-hold`)
- Cells where nothing is placed produce no shape. The parts box video (`--parts`) checks the 6000 limit against the number of placed characters. Characters are not shown in the parts box meter
- Viewed in a monospaced font, the text lines up in the same rows and columns as the image (the aspect ratio depends on the line height of the viewer). With `--video`, the grid of the last frame is written (for example `kasane in.mp4 out.svg --video out.mp4 --style aa --digit-text out.txt`; if the granularity of the last frame is 0, the text is empty)
- `kasane --digit-read` does not read character-grid SVGs

#### Embedding text and lyrics in 0/1 (`--digit-message`, `--digit-read`)

Text is turned into UTF-8 bits (most significant bit first, with a 0 byte as separator) and embedded in the sequence of 0s and 1s. The picture comes out through color, so it is not broken. `kasane --digit-read image.svg` reads the text back. This is not a hiding mechanism; anyone can read it.

```sh
kasane in.jpg out.svg --style binary --digit-message "かさねは重ね"
kasane --digit-read out.svg                    # → かさねは重ね
kasane mv.mp4 out.svg --video out.mp4 --style binary --digit-message-file lyrics.lrc
```

- Use `--digit-message TEXT` or `--digit-message-file FILE` (UTF-8). If the text does not fit in the cells, as much as fits is embedded from the start and a notice is printed (reading back gives "partial")
- If the file is timed lyrics (LRC `[min:sec.xx]line`), with `--video` the line for each frame's time is embedded, and when the line changes, the characters in the cells all switch at once. Lines with only a time tag, and the time before the first line, show a screen of 0s. `--digit-message-offset SECONDS` corrects the offset between the lyrics and the audio (a positive value makes lines appear earlier). For a single image, all lines are joined and embedded (they almost never fit)
- The text is not written in the SVG's `<metadata>` (only the number of bytes). The SVG from `--video` is the last frame, so the text of that frame can be read

## Tools (`scripts/`)

Scripts that help with the work. macOS only. Usage is in the comment at the top of each script.

- `work.sh`: make a working image (fix orientation, long side up to 800)
- `render.sh`: render an SVG to PNG
- `outline.sh`: overlay polygons on the image to check them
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

## License

You may use kasane under either of the following, at your option (`MIT OR Apache-2.0`).

- MIT License ([LICENSE-MIT](LICENSE-MIT))
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))

The conditions of these licenses do not extend to files that kasane writes (SVG, HTML, videos). The kasane templates included in the output (HTML, CSS, JavaScript) may be used freely without any notice. Checking the rights to the source image, fonts (character-shape SVGs contain glyph outlines, and videos contain rendered text), and music or sound effects is up to the user.

### What users must do

This section is a summary of the license conditions. The exact conditions are those in the texts of [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE) (if they differ, the license texts take precedence).

There is no requirement to state that you used kasane. You need to include something only when you distribute kasane itself (all or part of the source, or binaries) to others.

| Use | Requirement |
|---|---|
| Running kasane on your own machine | None |
| Publishing or selling SVG, HTML, or videos made with kasane | None (as far as kasane's license is concerned; rights to the source image, fonts, and music are separate) |
| Distributing kasane's source or binaries (as-is, modified, or built into your own software or app) | Include the text of the chosen license (for MIT, also the copyright line; see below) |

What to include when distributing:

- **If you choose MIT:** the copyright line and the permission notice. Including [LICENSE-MIT](LICENSE-MIT) as is is enough
- **If you choose Apache-2.0:** include the license text ([LICENSE-APACHE](LICENSE-APACHE)). In any modified files, state prominently that you changed them. When distributing source, do not remove the copyright, patent, trademark, and attribution notices in the original source. kasane has no `NOTICE` file, so no copy of a `NOTICE` is needed

In either case, you do not need to show the name on screen or in credits. For an app, it is enough to include it in the license screen or in the accompanying documents.

### Sample image

`examples/in_00.jpg` is an image from the theme "千代かみ御見本" (Chiyogami design samples) of the NDL Image Bank of the National Diet Library, Japan. Its copyright protection period has expired. The SVGs and videos in `examples/` were drawn from this image with kasane.

Source: National Diet Library "NDL Image Bank" (https://www.ndl.go.jp/imagebank)

### Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for how to contribute (keeping the English README in sync, and rules for code and materials).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
