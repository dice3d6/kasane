# Digit and character shapes

[日本語](glyphs.md) | English. The Japanese version is primary; if the two differ, the Japanese one is correct.

[Back to README](../README.en.md)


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

## Staging script (`--parts-script`) and digit sequence files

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
- `t=`, `cue=`, `speed`, `zoom`, `shake`, `flash`, `text`, and `se` cannot be used (they are reserved for a future version)
- Digit sequence files: `--digit-order-file name.txt --digit-order-file-as digits` reads a file containing only 0 to 9 and whitespace as a digit sequence (the same as a digit sequence for `--digit-order`; the box UI meter can also use it). `scripts/digits.sh name digit_count` computes the digits of an irrational number with `bc` and writes out only the digits (it computes extra and cuts. Leading 0 is dropped)
- `--digit-order-point auto|on|off`: whether to write a decimal point after the first character in the meter and the flowing sequence (`auto` is on only with `--digit-order pi`). With `on`, e also flows as `2.718…`
- Cannot be used together with `--layers`, `--morph`, `--effect`, or styles with edge lines or grids (`stainedglass`, `pixelart`)

## Drawing with any characters or text (character shapes, `--digit-order-text`)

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
- When filling with shapes, the characters of the text are placed as the first large shapes and end up under the later shapes, so they are barely visible in the finished image. In the parts box video, the characters are visible in the band and while flying. Characters are searched one shape per round, and fill shapes `--batch` at a time. To make the text readable in the finished image, use the text block (`--digit-order-text-at block`, next section)
- When filling with kaomoji, kaomoji are chosen at random from the list (determined by `--seed`). Kaomoji containing characters the font cannot place are excluded. Whole kaomoji are wide, so their size is searched so that the width balances with a single character, and they also flow as long horizontal items in the stream UI band. Color emoji (😀, etc.) have no outlines in the font, so they cannot be used
- The order of the placed characters can be read back from the SVG (with `hex`, it is the file's leading bytes themselves). Do not pass files containing secrets
- Character size is determined by the search, so the first characters are as large as the screen and can face any direction. To make them readable, use `--digit-tilt 30` and raise `--digit-min`. Characters in the stream UI band flow with the color and orientation they will be placed with (for white, upright text, use `--parts-stream-look text`)
- Text order cannot be used together with `--digit-order`, `--digit-set`, `--digit-chars`, or embedding text (`--digit-message`), and `random` and text order cannot be used with `--video`. `random` cannot be used with the grid. Characters are not lined up in the parts box meter. Together with `--digit-grid`, the text fills the grid (see "Filling the grid with text" below)
- The SVG does not contain the text itself, only the number of characters (to recreate it, you need the text file)

## When to place the text, and the text block (`--digit-order-text-at`)

You can choose where, among the fill shapes (when `--digit-order-fill` is a shape), the characters of the text are placed. `tail` and `spread` make a parts box video where "the text flies in after the picture is done" or "the text is mixed in along the way". The characters are searched, so in the finished image they take the color of the picture underneath and blend in. `block` (the text block) places the characters after the picture is drawn, without searching: they are laid out in reading order inside a frame, with a light/dark contrast against the picture underneath. The text can be read in the finished image.

```sh
kasane in.png out.svg --shape digit --digit-order-text "Go for it!" -n 1500 --digit-order-text-at tail --digit-order-text-min 14 --digit-order-text-max 20 --digit-order-text-tilt 15
kasane in.png out.svg --shape digit --digit-order-file msg.txt -n 1500 --digit-order-text-at block
kasane in.png out.svg --shape digit --digit-order-text "Go for it!" -n 1500 --digit-order-text-at block --digit-order-text-box 0.1,0.05,0.9,0.3 --digit-order-text-color ffffff -a 1
```

| Option | Range | Default | Meaning |
|---|---|---|---|
| `--digit-order-text-at` | `head`, `tail`, `spread`, `block` | `head` | When to place the characters. `head` from the start (as before), `tail` in the last rounds after the fill shapes, `spread` spread evenly among the fill shapes, `block` laid out in a frame after the fill shapes |
| `--digit-order-text-force` | `auto`, `on`, `off` | `auto` | Whether to place the characters even when the difference grows (`auto` is on for `tail` and `spread`, off for `head`). With off, `tail` and `spread` drop characters that cannot be placed in their round and report how many |
| `--digit-order-text-min` | 0.5 to 100 | same as `--digit-min` | Lower limit of half the character height (evaluation pixels). For `tail` and `spread`, this nearly decides the character size |
| `--digit-order-text-max` | 0.5 to 1000 | no limit | Upper limit of half the character height (stops the first characters from filling the screen) |
| `--digit-order-text-tilt` | 0 to 180 | same as `--digit-tilt` | How far the characters may tilt (± degrees. Not with `block`) |

Options only for the text block (`block`):

| Option | Range | Default | Meaning |
|---|---|---|---|
| `--digit-order-text-box` | four values 0 to 1 | `0.05,0.7,0.95,0.95` | The frame (left,top,right,bottom as fractions of the image width and height) |
| `--digit-order-text-size` | 0.5 to 1000 | largest that fits | Half the character height (evaluation pixels. Not together with `-min` or `-max`. Without it, the largest size between `-min` and `-max` at which all characters fit) |
| `--digit-order-text-align` | `left`, `center`, `right` | `center` | Alignment within a line |
| `--digit-order-text-valign` | `top`, `middle`, `bottom` | `middle` | Vertical alignment of the lines |
| `--digit-order-text-gap` | 0 to 2 | 0.05 | Space between characters (fraction of the character height) |
| `--digit-order-text-leading` | 0 to 3 | 0.25 | Space between lines (fraction of the character height) |
| `--digit-order-text-break` | `keep`, `flow` | `keep` | Whether a newline in the src starts a new line (`flow` treats it as one space) |
| `--digit-order-text-color` | `contrast`, `fit`, `rrggbb` | `contrast` | Character color. `contrast` contrasts with the picture underneath, `fit` matches the picture, `rrggbb` is that color |
| `--digit-order-text-contrast` | 0 to 1 | 0.6 | With `contrast`, how far the visible color moves to the opposite of the light/dark underneath |
| `--digit-order-text-pivot` | 0 to 255 | 128 | With `contrast`, the brightness that separates light from dark (0.299R + 0.587G + 0.114B) |
| `--digit-order-space` | `auto`, `skip`, `keep` | `auto` | Spaces and newlines in the src (`auto` is `keep` for the block and the grid). `keep` leaves one space for each run, `skip` closes them up |

- `tail`, `spread`, and `block` can only be used when `--digit-order-fill` is a shape (`repeat` and `kaomoji` are errors). Each character's turn is decided by the round number, and it is not delayed when fill shapes are discarded for overlapping. Even when the stop condition stops early, the remaining characters are placed
- Characters are only placed where they cover paintable pixels (not transparent, not outside `--region`)
- `contrast` decides the direction from the mean brightness of the current picture under the character, and makes the visible color darker (on light areas) or lighter (on dark areas) by the `-contrast` fraction. Characters are layered with opacity `-a`, so the written color is strengthened to match (fractions beyond what `-a` allows are capped at black or white). The direction is decided per character, so near the `-pivot` brightness, neighboring characters may flip direction. For a clear result, use `-a 1` or an `rrggbb` color
- `block` only works with `--digit-order-unit char` and `--digit-order-file-as text` or `lossy`. Lines wrap one character at a time (word boundaries are not considered), and spaces at the start of a line are not placed. Characters that do not fit in the frame, and those after a character wider than the frame, are not placed and are reported. It is an error if the characters to place are as many as the shapes or more (no shapes would be left to draw the picture)
- In the parts box video, the stream UI (`--parts-ui stream`) and the shooting UI carry the parts in placement order, so with `tail` and `block` the characters fly in after the picture is done (with `block`, into the block's positions). The box UI sorts shapes into boxes by size, so the characters are carried in the same box as shapes of similar size and may appear before the picture is done. `find=` in the script matches the characters in placement order
- The SVG metadata records the values of the options that were given

## Treating a line, a chunk, or an image as one part (`--digit-order-unit`)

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

## Digit grid and 0/1 screen (`--digit-grid`, `--style binary`)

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
- Can also be used with the parts box video (`--parts`). In the stream UI (`--parts-ui stream`), columns of 0/1 flow by and the characters drop in one at a time in cell order (from the top row), filling the screen as if it were being printed. When a text is embedded, the flowing columns are the text's bits. The box UI splits into boxes by area. Cells are limited to 6000, so give the number of columns (for example `--style binary --digit-grid 48 --parts out.mp4 --parts-ui stream`; if it is over the limit, the largest number of columns that fits for that image is printed). For images with transparency, characters in transparent cells also fly as parts

## Character grid and line AA (`--digit-chars`, `--style aa`, `--digit-text`)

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

## Filling the grid with text (`--digit-grid` with text order)

Places the characters of a text (a cheer message, lyrics) in the character grid in cell order (from the top row, left to right within a row). The color of each cell matches the picture, so up close you read the text, and from afar you see the picture (a typographic portrait). If the text is shorter than the number of cells, it repeats from the start with a separator in between.

```sh
kasane in.png out.svg --shape digit --digit-grid 64 -a 1 --digit-order-file lyrics.txt --digit-text out.txt
kasane in.png out.svg --shape digit --digit-grid 48 -a 1 --digit-order-text "Go for it! We are always with you." --digit-order-sep " ♪ "
kasane in.jpg out.svg --style binary --digit-order-text "HELLO WORLD"     # text on the binary style (grid 96, Menlo-Bold)
```

| Option | Range | Default | Meaning |
|---|---|---|---|
| `--digit-order-sep` | characters | one full-width space | String placed between repeats (spaces are blank cells, other characters are placed. Empty means nothing in between). With search placement and `--digit-order-fill repeat`, the non-space characters are placed between repeats too |
| `--digit-order-space` | `auto`, `skip`, `keep` | `auto` (`keep` for the grid) | Whether each run of spaces and newlines in the src becomes one blank cell (`keep`) or is closed up (`skip`) |

- Full-width and half-width characters may be mixed. The cell size is set by the widest character, and narrower characters are centered in the cell
- Only `--digit-order-unit char`. `--digit-order-fill` can only be `repeat` (the default here). `--digit-grid-pick`, `--digit-grid-norm`, and the placement options (`--digit-order-text-at` and so on) cannot be used
- The text is cut at the number of cells. Up to 255 kinds of characters (the blank cell's character counts as one kind)
- `--digit-text` writes the grid as text (blank cells are spaces). The parts box video (`--parts`) allows up to 6000 placed characters. Cannot be used with `--video`
- Adding text order to the `binary` style makes a grid filled with text (Japanese characters are not in the `Menlo-Bold` font, so change `--digit-font`). The `aa` style fixes its set of characters, so it cannot be used with text order

## Embedding text and lyrics in 0/1 (`--digit-message`, `--digit-read`)

Text is turned into UTF-8 bits (most significant bit first, with a 0 byte as separator) and embedded in the sequence of 0s and 1s. The picture comes out through color, so it is not broken. `kasane --digit-read image.svg` reads the text back. This is not a hiding mechanism; anyone can read it.

```sh
kasane in.jpg out.svg --style binary --digit-message "かさねは重ね"
kasane --digit-read out.svg                    # → かさねは重ね
kasane mv.mp4 out.svg --video out.mp4 --style binary --digit-message-file lyrics.lrc
```

- Use `--digit-message TEXT` or `--digit-message-file FILE` (UTF-8). If the text does not fit in the cells, as much as fits is embedded from the start and a notice is printed (reading back gives "partial")
- If the file is timed lyrics (LRC `[min:sec.xx]line`), with `--video` the line for each frame's time is embedded, and when the line changes, the characters in the cells all switch at once. Lines with only a time tag, and the time before the first line, show a screen of 0s. `--digit-message-offset SECONDS` corrects the offset between the lyrics and the audio (a positive value makes lines appear earlier). For a single image, all lines are joined and embedded (they almost never fit)
- The text is not written in the SVG's `<metadata>` (only the number of bytes). The SVG from `--video` is the last frame, so the text of that frame can be read
