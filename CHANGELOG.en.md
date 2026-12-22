# Change log

[日本語](CHANGELOG.md) | English

This is a translation; the Japanese `CHANGELOG.md` is primary.

Versions follow [SemVer](https://semver.org/). The yardstick for compatibility is what the usage (`kasane -h all`, the README, and `docs/`) describes: breaking it raises the major number (2.0.0), adding to it raises the minor number (1.1.0), and fixes and speed-ups raise the patch number (1.0.1). The same version, the same environment, and the same settings give the same result (a new version may change the picture through fixes to the search; such changes are noted here).

## 1.13.1 (2026-12-23)

### Fixed

- **Usage text:** the default of `--effect-len` now covers wildfire (15 seconds × the number of burning stages, or the length fitted to `--effect-fire-spread` if given). The behavior is unchanged

## 1.13.0 (2026-12-23)

### Added

- **Usage by topic:** with a topic name, as in `kasane -h toss` or `kasane -h parts-sound`, kasane prints every option of that feature (ranges, defaults, and descriptions). There are 18 topics

### Changed

- **`kasane -h` is now a short guide:** it shows only the common options and the list of topics by what you want to make (35 lines instead of 650). The former full text is `kasane -h all`

### Fixed

- **Speed of `--grow`:** the time to widen the holes no longer depends on the width (`--grow 300` on the sample picture went from 55 to 0.2 seconds). Drawing without holes is also a little faster at a large `-s`. The picture is unchanged

## 1.12.0 (2026-12-23)

### Added

- **A note about options that have no effect:** `--fill`, `--grow`, `--quiz-from shapes`, `--preview-mode mouse`, and `--parts-pause 0.5` without the option they belong to, and `fill=` and `grow=` in the layer settings without `holes=`, are now reported in one line on standard error (they used to be ignored silently). The picture is unchanged
- **Consistent words:** `--toss-video-audio off` (the same as `none`) and `--effect-video-end stop` (the same as `hold`). The earlier words still work

### Fixed

- **Usage text:** `kasane -h` now lists `--args`, `--ground`, `--ground-*`, `--parts-script`, and `--help`, which were missing

## 1.11.1 (2026-12-23)

### Fixed

- **Speed of the tossing video:** the screen is drawn in horizontal strips, so more threads can work at 4K (a 1.2-second video at the default 4K and 60000 fragments went from 23 to 5 seconds on a 10-core Mac). The video is unchanged
- **Usage text:** `kasane -h` now gives the actual default number of fragments for `--toss`, 60000 (it said 12000)

## 1.11.0 (2026-12-22)

### Added

- **The landed picture clears in the tossing video:** on landing the fragments dissolve into the original picture or video, and they come back before the launch (`--toss-clear`, 0.3 seconds by default; 0 keeps the fragments as before)

### Changed

- **Defaults of the tossing video:** the screen is 4K (long side up to 3840, up to 3840×2160 pixels in all), with 60000 fragments (12000 before) at 1.3 times the size (1 before). For something close to the previous version, use `--toss-long 1920 -n 12000 --toss-size 1 --toss-clear 0`

## 1.10.0 (2026-12-22)

### Added

- **Sound of the videos in the tossing video:** `--toss-video-audio on` adds the sound of the videos used as pictures, which passes to the next one during the flight. The level is `--toss-video-volume`, the fades are `--toss-video-audio-fade-in` and `--toss-video-audio-fade-out` (all per picture), and the curve is `--toss-video-audio-curve`. Without it there is still no sound
- **Screen size of the tossing video:** `--toss-long 240–3840` (3840 is 4K). Unchanged without it

## 1.9.0 (2026-12-22)

### Added

- **Videos in the tossing video:** the input of `--toss` and `--toss-to` can now be videos (`.mp4`, `.mov`, `.m4v`), mixed with photos if you like; each one plays inside the landed picture. The second to start from is `--toss-video-start`, when it starts moving `--toss-video-from land|fly`, what happens when it runs out `--toss-video-end stop|loop`, and the upper limit of the stop `--toss-video-max`. Videos made only from still pictures are unchanged

## 1.8.0 (2026-12-22)

### Added

- **A tossing video:** one set of fragments flies under gravity alone and becomes the next picture each time it lands (`--toss out.mp4 --toss-to picture,picture…`, up to 12 pictures including the input). `--toss-dir` picks the direction of each flight (down, right, left, up, or a hop in place), `--toss-at` sets where each picture appears, and `--toss-side each|two|one` sets how the fragments hold their colors. The values are `--toss-*`

## 1.7.0 (2026-12-22)

### Added

- **A video that paints the layers in order:** with `--layers` and `--movie`, one video that paints layers of pictures with transparency (distant view, near view, person, and so on) from back to front. Per-layer length `paint=`, the gap between layers `--movie-gap`, and the hold length `--movie-hold`
- **Effects per layer:** `effect=` in the layer settings (`sway`, `motion`, and the scatter, fall, and light families) and `effect-*` (`effect-sway`, `effect-motion`, `effect-color`, `effect-region`, `effect-amount`, `effect-wind`, `effect-at`, `effect-start`, `effect-fade`). An effect starts after its layer has been painted and its strength rises as it begins to move
- **Drawing process with transparency:** `--movie out.mov` writes ProRes 4444 that is transparent outside the drawn area. How the ground appears `--movie-base flat|fade`, lengths `--movie-paint`, `--movie-hold`, `--movie-pow`, and the color outside the drawn area `--movie-paper`
- **Transparency for `sway` and `motion`:** `.mov` with `--effect-alpha` (transparent outside the drawn area)

### Changed

- The drawing-process video is made by re-applying the shapes after drawing finishes. The default `.mp4` has the same frames as before
- Keys beginning with `effect` and `paint` in the layer settings are checked even without `--movie` (until now they were "unknown keys")

## 1.6.0 (2026-12-22)

### Added

- **Order in which parts fly:** `--parts-order-pattern` chooses the order in which parts fly in parts box avalanches (including reverse) and in the stream UI, from 19 patterns (spiral, rings from points, petals, waves, scans, paths, tiles, clouds, random, brightness, hue, size, and more). Start points `--parts-order-at` (`--parts-order-at-mode seq` flies in the order of the points), ordered areas `--parts-order-area` (each area can have its own pattern), a pattern per tier, and reversed order. Values are `--parts-order-*`. The finished picture is the same as the SVG, and without these options the video is the same as before
- **Avalanche timing:** the length of one avalanche, the fraction spread by the order, the jitter, and the gap until the next avalanche, with `--parts-avalanche-*` (the defaults are the previous values)

## 1.5.0 (2026-12-22)

### Added

- **Shape of the sculpture's pieces:** `--orbit-piece shard|needle|diamond` turns the shapes of `--orbit` into shards, needles, or diamonds only while the view is sideways. The front and back pictures do not change. Values are `--orbit-piece-*`

## 1.4.0 (2026-12-22)

### Added

- **Sculpture:** A video that lines up the shapes of two pictures in depth, in the order they were stacked, and circles them with a camera (`--orbit out.mp4 --orbit-to image`). The front is the input picture, the side a cloud of fragments, and the back the other picture. Values are `--orbit-*`
- **A picture drawn by a song:** A video in which shapes appear at the onsets of the sound and the picture is complete when the song ends (`--song out.mp4 --song-music music`). Large shapes appear with low sounds and small shapes with high sounds. Values are `--song-*`
- **A breathing still picture:** A video that loops drawings of the same picture that differ only in the random seed (`--breathe out.mp4`). Values are `--breathe-*`

## 1.3.0 (2026-12-22)

### Added

- **Target image per layer:** `input=image` in the layer settings draws only that layer from a different image. If you pass an image with the parts hidden by things in front painted in, no traces of filling are visible when the layers move
- A tool that overlays an SVG of painted-in additions on the original image, `scripts/overlay.sh`

## 1.2.0 (2026-12-14)

### Added

- **When to place the text:** Place the characters of the text order after the fill shapes (`tail`) or spread among them (`spread`) (`--digit-order-text-at`). Size and tilt limits only for the text characters (`--digit-order-text-min`, `-max`, `-tilt`), and whether to place them even when the difference grows (`--digit-order-text-force`)
- **Text block:** After the picture is drawn, lay out the characters of the text in reading order inside a frame, with a light/dark contrast against the picture underneath (`--digit-order-text-at block`, `--digit-order-text-box`, `-size`, `-align`, `-valign`, `-gap`, `-leading`, `-break`, `-color`, `-contrast`, `-pivot`). The text can be read in the finished image
- **Filling the grid with text:** Place the characters of the text order in the character grid (`--digit-grid`) in cell order, repeating with a separator (`--digit-order-sep`). Spaces and newlines in the src become blank cells (`--digit-order-space`). It also works with text order on the `binary` style

### Changed

- Text order can now be used with `--digit-grid` (it used to be an error)
- Characters of the text order are not placed where they cover no paintable pixel
- With search placement and `--digit-order-fill repeat`, the non-space characters of the separator `--digit-order-sep` are placed between repeats (the default separator is a full-width space, so nothing changes by default)

## 1.1.0 (2026-12-14)

### Added

- **Color motion:** An effect that moves shapes of the given colors in a loop with a chosen motion type (`--effect-type motion`, `--effect-motion color,…:move=spin|swing|orbit|turn|pulse|bob:key=value…`). Each set decides the allowed difference `tol` and soft edge `soft`, a rectangle region in the original image `box` (or a `region` file), the tilt `tilt` and direction `axis` of the rotation axis, and the `phase`
- **Checking the selected shapes:** Check the shapes `sway` and `motion` select as an SVG (`--effect-pick name.svg`; the video is not written)

### Changed

- The `region` files of `--effect-sway` sets are also checked for existence before drawing
- A color error in an `--effect-sway` set is reported as an error of the `--effect-sway` set, not of `--effect-color`

## 1.0.0 (2026-12-04)

The first stable version, collecting the changes since 0.50.0.

### Added

- **Character shapes:** Search for and place any characters (`--digit-chars`). Place them in the order of a text (`--digit-order-text`, `--digit-order-file`; files can be read as text, lossy, bytes, hex, or digits). Fill in after the text runs out with shapes or emoticons (`--digit-order-fill`)
- **Splitting the src:** Make a line, a space-separated chunk, or an image into one part (`--digit-order-unit char|line|word|image|mixed`). `mixed` chooses by the mark at the head of each line (`=` whole, `@` image, `\` literal). Image parts become the silhouette of their shape (`--digit-image-*`)
- **Digit grid:** A screen of 0s and 1s and the like laid out in cells (`--digit-grid`, style `binary`), ASCII art that traces outlines with line characters (style `aa`), and writing the placed characters to text (`--digit-text`). Embed a text or timed lyrics (LRC) as bits and read them back from the SVG (`--digit-message`, `--digit-message-file`, `--digit-read`)
- **Parts-box video:** The stream UI (`--parts-ui stream`; no boxes, parts flow in from the right and fit into the picture). Direction scripts (`--parts-script`; write "color this part and slow it down" in terms of the src). A digit row and marks on the completeness meter (`--parts-hype-meter-digits*`)
- **Drawing videos with shapes:** Draw each frame of an input video with shapes and change the shape granularity over time (`--video`, `--video-*`; with audio and digit grids)
- **Starting ground:** Choose the picture before shapes are placed from a color, an image, or a video, and fade the background out in parts-box videos (`--ground`, `--ground-*`)
- **Wildfire:** Flame colors and motion, effects on the surroundings (reflected light, heat haze, ash), a burning-paper style, overlapping stages, videos as lower layers, and burning sounds (`--effect-fire-*`, `--effect-under`, `--effect-video-*`)
- **Black hole:** Be sucked into a spinning black hole, or build up from the hole (`--effect-type blackhole-away|blackhole-build`). A golden-spiral trail around it (`--effect-hole-trail spiral|golden`)
- **Option files:** Insert words where you write them (`--args FILE`)
- **Threads and memory limit for drawing video frames:** `--frame-threads`, `--frame-memory`
- **Printing the version:** `-V`, `--version`

### Changed

- On an error, only a one-line error message and "使い方は kasane -h" (see `kasane -h` for usage) are printed (the full usage is shown with `-h`)
- Files to read and to write are checked before drawing (missing files, folders, names that would overwrite an input, and outputs with the same name are errors)
- Writing the same option twice is an error (except options that may be repeated). Numbers have upper limits (`-n` 1000000, `-s` 8192, `-j` 1024, and so on)
- Parts-box videos (box UI), layer camera videos, and layer animation videos draw their frames in parallel and are faster (the output is the same; parts-box videos are about twice as fast)

### Hidden

- The shooting UI of the parts box (`--parts-ui shot`) and `blackhole-move`, in which the black hole moves and rebuilds the picture, are hidden from the usage. They still work as before if specified, but they are outside the compatibility promise

## 0.x (2026-11-29 to 2026-12-02)

What each version from 0.1.0 to 0.50.0 added is in the annotation of its tag (`v0.1.0` to `v0.50.0`; see `git tag -n1 'v0.*'`). Compatibility between versions before 1.0.0 is not promised.
