# Formulas become bitmaps, off the main loop

As a reader of a document with many formulas
I want them drawn in the background, the ones I see first
so that the document opens at once and keys are answered meanwhile.

## Refinement

* Split from mathematics on 2026-12-27. `pathlamp-draw` turns an SVG into a PNG with `resvg` 0.51, all
  its features off; the store of drawings in the core (`draw.rs`) makes and keeps them.
* **Measured** (release build): a formula takes 0.4 to 1.7 ms from SVG to PNG and gives 0.7 to 4 kB; 200
  different ones took 218 ms on one thread; a bitmap of 1480 × 3341 pixels 93 ms and 46 MB.
* **Limits:** a bitmap of 4096 pixels a side, checked before memory is taken; letters of 8 to 64 pixels, whatever
  cell the terminal claims (it may say 65535 pixels); a formula wider than its room is made smaller, to
  half its size at the least; below that `too_narrow`, and the source stays.
* **Decided by the orchestrator, 2026-12-27:**
  * **Many formulas to a job:** those on the screen in one, the rest in jobs of up to 50 ms. One job each
    would be a thread each, and some 50 layouts of a document of 200 while the reader reads.
  * An em is 0.94 of the cell's height, 16 pixels in a cell of 17: it looked right in kitty beside Liberation
    Mono at 11 points. A constant; Andreas judges it in mathematics.
  * **A panic of mathra is not told at the end.** The panic hook keeps every panic of another thread
    and prints it when the viewer ends. A panic that is expected and caught is left out: `lifecycle::caught_panics` does that
    since parser-panic-is-caught, and takes one function, so the binary gives it one that asks both `is_parsing` and `is_drawing`.
  * **What the client says and is given** (2026-12-27). It tells the session once what pictures are for: the size of a cell in pixels and the ink, or that there are none (the
    default, and all that `render` ever has). `Session::drawings` then has the size of each formula whose bitmap is there, and starts what is missing, as with diagrams. A second call gives
    the bitmap of a `DrawnId`: the PNG, shared, with its size in cells. It replaces `Session::set_pictures`, which the tests of room-for-pictures may go on using until mathematics.
* **Settled when the tests were read, 2026-12-27:** a job ends after 50 ms, but not before it has drawn 25 formulas, else a slow machine has twenty layouts for 200 of them; what is on the
  screen is one job with nothing else in it. `all_drawings` (`render`) never has pictures, whatever a client asked for. A panic of `resvg` is caught as one of mathra is.
* **After the review, 2026-12-27.** 55 kB of dense matrices gave 239 MB of pictures and 65 s of drawing, so the limit in bytes comes here, not in images-in-the-terminal: 32 MB for a document
  (2,000 usual formulas take 3 MB). What is on the screen is always drawn. A dropped picture keeps its size, or the text would move. A job of formulas that are not on the screen ends after 500 ms
  however few it has drawn (since then: after 2 MB of pictures however few, or 2 s).
* A colour name that is not one of CSS is drawn in the ink; `usvg` would paint it black. The names of `dvips` (`NavyBlue`) are left out for now: such a letter can be read, in the text's colour.
* `deny.toml` needs a `skip` for `miniz_oxide` 0.8, which `png` brings beside our 0.9.
* **Contract** (the orchestrator, before the tests), `docs/architecture.md`:
  * `pathlamp-draw`: "… ; such an SVG, the size of a cell, a colour and the columns there are → a PNG padded to whole cells."
  * No text ends the program: "So it is with a formula: `pathlamp_draw::is_drawing` is true while a library draws it."

Traps:

* `Size { width, glyphs }` is the key of an answer in the store. With the width in it every step of a
  resize draws every formula again. A formula's key is its scale, which is 1 for all that fit,
  the size of the cell and the colour.
* `cannot_be_drawn` knows `Invalid` and `Unsupported` only. A formula that is `TooLarge` is so at every
  width; without it a search holds a place for a drawing that never comes.
* A block's text is the key of its `Text` in the store. For a formula that is `tex`, and a diagram may have the same.
* `KEPT` is 8 answers for each block with a text: nothing for formulas. images-in-the-terminal needs a limit in
  bytes.
* resvg 0.51 moved the two ways to open other files from `Options` to `Resolvers::image_href`, a
  new argument. Replace both: by default one of them reads files.
* `all_drawings` serves `pathlamp render`, which shows diagrams and never pictures.
* `usvg` refuses an SVG of no width; `pathlamp-draw` must have refused it before.
* `Jobs` starts its threads without a name, and one job has one block in its result: a job of many
  formulas is the client's own, not a `doc.draw` that a command waits for.

## Acceptance criteria

- [ ] The PNG has whole cells a side, its ink is the colour asked for, on nothing, and its size follows the cell's
      height (decoded in the test, for cells of 9 × 17 and 20 × 40).
- [ ] A formula wider than its room fits it; one that would be under half size is `too_narrow`.
- [ ] A bitmap over the limit, and a cell of 65535 pixels, are refused or limited with no memory taken for them.
- [ ] An `<image>` in an SVG, by a path and as data, opens nothing.
- [ ] 200 different formulas: at most 4 threads, those on the screen first, at most ten times that something came,
      and a turn of the loop never waits for them.
- [ ] Fifty widths, one after another, draw a formula that fits them all once.
- [ ] A reload keeps the bitmaps of the formulas that are still there and cancels the others' jobs; closing
      the document cancels all.
- [ ] Another colour or cell size makes new bitmaps, and none of the old is given for it.
- [ ] A formula that makes mathra panic shows its source, and nothing is printed when the viewer ends (PTY).
- [ ] The pictures of a document that is made to have large ones stay within 32 MB beside those on the screen; the size of each that was
      drawn stays known, and one that was dropped comes back when it is on the screen.
- [ ] A colour name nobody knows, `none` and `transparent` leave the formula in the ink.
- [ ] The build with `--no-default-features` has no `resvg`.

## Execution notes

* **Crates:** pathlamp-draw, pathlamp-core (`draw.rs`, `jobs`), pathlamp (`caught_panics`).
* **Depends on:** formula-svg, room-for-pictures.
* **Commands:** none new.
* **Points:** 4.
* **Split roles** (P100).
* **Model:** opus.
