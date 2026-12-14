# A very long line does not stall the viewer

As a reader who opens a log or a minified file of several megabytes
on one line
I want the viewer to show its first screen within a frame
so that a long line never freezes the screen for seconds.

## Refinement

* **Found 2026-12-14** by code 6's format-large-job, measuring a
  one-line file opened as written (not formatted), wrapped, debug /
  release: 1 MiB 467 ms / 109 ms, 4 MiB 1.9 s / 0.46 s, 16 MiB 7.9 s /
  1.9 s. Turning wrap on or off costs the same again; a scroll after
  it is 1.7 ms. The numbers are in
  `plan/code/milestone-6-formatted-data/notes.md` ("Measured by
  format-large-job").
* **Why:** a source line is one block, and the layout lays a block
  out whole (`crates/pathlamp-layout`, `build_block`; the viewer's
  window in `crates/pathlamp-tui/src/window.rs` works by block). A
  line of N bytes costs O(N) on the main loop before anything is
  drawn, which breaks the hard rule that no command blocks the main
  loop for longer than a frame.
* The same limit caps formatting: `format.max_line` defaults to
  64 KiB because a formatted line is laid out whole too (code 6,
  format-large-job). A fix here lets that cap rise.
* **Adjust before dispatch** (a strong model, against the code): the
  likely shape is laying out only the rows of a long block that the
  window needs (a block's rows by range, as `layout_window` does for
  blocks), with heights from a cheap count. Split if over 8 points.

## Adjusted (2026-12-14, against the code)

**Split in two** (13 points as one story): the layout half is
[long-line-pieces](long-line-pieces.md) (5 pts, first), and this story
is the viewer half (8 pts, after it). Nothing here is dispatched before
Andreas has answered questions 1 and 2 below.

### What exists

* **The layout lays a block out whole.** `build_block`
  (`crates/pathlamp-layout/src/lib.rs`) makes one `Builder` per
  top-level block; a source line goes through `fallback::lay_out` to
  `source_lines` (`fallback.rs`), which pushes every grapheme of the
  line as an `Item` with its own `String`, and `Builder::end`
  (`builder.rs`) hard-wraps them all. That is the measured cost, about
  110 ns a byte in release and 450 ns in debug, linear since
  layout-ceiling-arm64 (release 2) took the quadratic part out.
* **The viewer's window counts in top-level blocks.**
  `crates/pathlamp-tui/src/window.rs`: `DocView::window` is a range of
  block indices, `hold` asks `layout_window` for a range of blocks,
  the height pass (`Measure`, `measure_to`, `heights_range`) keeps one
  `BlockHeight` per block, and `block_offsets` / `block_lines`
  (`view.rs`, `show_document!`) find the block of an offset or a
  source line. A file of many lines is cheap for that reason: only the
  blocks near the screen are laid out, the heights are measured as a
  prefix on demand (`CHUNK` 64 blocks, `SOURCE` 64 KiB at a time), and
  a printable-ASCII line is measured from its bytes without the
  builder (`heights.rs`, `plain_line`).
* **A one-line file defeats all of it**: one block, so the window is
  the whole file, and the height pass builds it once more when it is
  not printable ASCII.
* **Every row carries a position** (`Line::source`, a `Range` of
  `Pos { offset, line, col }`, `col` in characters from the start of
  the source line). `Builder::pos` counts on from the last position it
  resolved, but the first one of a builder comes from
  `TextStore::offset_to_pos`, which counts characters from the start
  of the line. Laying out a stretch far into a line therefore needs
  the stretch's start column handed in, or each stretch costs a count
  over the line before it.
* **Guarded lines** (`source.long_line_threshold`, default 20 000
  bytes, P49 in `docs/decisions.md`): `pathlamp-source` sets
  `guarded` on the block and the highlighting job skips it. It guards
  the highlighter only; the layout does not read it. Tokens reach the
  layout afterwards (`apply_tokens`, by source range), so a line cut
  for the layout needs nothing from the highlighter.
* `G` on a wrapped long line (`go_to_end`, `last_layout_line`,
  `DocView::locate_last`; release 2, go-to-end-of-long-line) and the
  gutter's line numbers (`crates/pathlamp-tui/src/gutter.rs`: a row
  is numbered when the row before it in the laid-out window shows
  another source line, or there is none) both read the rows of a
  source line from the window, which today always holds the whole
  line.

### What is stale in the story

* "a block's rows by range, with heights from a cheap count": rows by
  range need the cells before the range (a hard wrap, a tab stop and
  a wide character all depend on what came before in the line), so a
  row range is not cheap to find for a line that is not printable
  ASCII. The design below cuts by **bytes** instead, which needs no
  count.
* "A fix here lets that cap rise" (`format.max_line`, 64 KiB): not by
  itself. A formatted line is laid out by `format.rs` from the plan's
  rows, another path; see question 4.
* The numbers are whole turns (open, parse, layout, draw), not the
  layout alone. The story measures first what is left once the layout
  is out of the way.

### Design

**A long line is laid out in pieces, and the viewer's window counts
pieces, not blocks.** A file of one 16 MiB line then costs what a file
of a thousand 16 KiB lines costs today, with the machinery that
already exists.

The layout half ([long-line-pieces](long-line-pieces.md)) gives:
`PIECE_BYTES` (16 KiB), `Pieces` (the piece table of a document: one
piece per top-level block, several for a source or text `line` block
longer than `PIECE_BYTES` that is laid out as its source text; each
piece has its block, its byte range, its source line and its start
column), `layout_pieces` and `heights_pieces` (as `layout_window` and
`heights_range`, by piece), and `layout` itself laying a long line out
as its pieces one after another.

This story, in `crates/pathlamp-tui`:

* `show_document!` (`view.rs`) makes the `Pieces` table where it makes
  `block_offsets` and `block_lines` today, and those two become the
  pieces' offsets and source lines; `DocView::blocks` becomes the
  number of pieces. The `window_layout` and `measurer` closures call
  `layout_pieces` and `heights_pieces`. Where `view.format` switches
  the plan on or off the table is made again (a formatted line is not
  cut).
* `window.rs`: `window`, `Measure`, `hold`, `hold_blocks`, `aside`,
  `block_at`, `block_of_offset`, `within_source`, `window_offsets`
  and `holds_offset` count pieces. Mostly a change of unit; the
  places that are not:
  * `block_of_line` returns the last piece of a source line. `locate`
    (first row of a line) must hold the line's **first** piece,
    `locate_last` its **last**; `locate_from` and `locate_holding`
    the piece of the offset.
  * `kept` / `keep` (a reweave) compare blocks: map the changed
    blocks to their pieces.
  * `step_starts` (next block, next heading) reads `first_text`,
    which the layout half reports only for the first piece of a
    block, so a block step does not stop inside a line.
  * `widest_chopped` and `max_hscroll` are unchanged in kind.
* `gutter.rs`: a window that starts in the middle of a line must not
  number its first row. The piece table knows whether the window's
  first piece starts its block.
* `motion.rs` (`first_layout_line`, `last_layout_line`), `column.rs`,
  `selection.rs`, `cursor.rs`, `mouse.rs`: every place that walks the
  window's rows "while they show the same source line" now can meet
  the window's edge inside the line. The window-equivalence
  properties (`crates/pathlamp-tui/src/window_tests/property.rs`:
  motions, `view.info` and `view.cursor`, the column cursor and
  `sel.get`) find these when they run on documents with lines of
  several pieces; that is the test that drives this part.
* If `layout_window` and `heights_range` (by block) have no caller
  left, they are removed (no dead code).

**Measure first.** With the layout half merged, time the turn that
opens the 16 MiB file and see what else is linear in the line on the
main loop (reading and decoding the file, `pathlamp-source::parse`,
the weave of implicit links, the piece table's one pass). Anything
outside the layout and the window that breaks the budget is reported
up as its own bug story, not fixed here.

**Known limits, to say in "As built", not to fix here:**

* Going to the end (`G`) measures every piece. A printable-ASCII line
  is measured from its bytes (fast); a line that is not goes through
  the builder piece by piece, as a file of many such lines does
  today, so `G` on 16 MiB of non-ASCII text on one line still takes
  seconds. The same holds for the widest line (`view.hscroll`).
* Not cut: a markdown paragraph or a line of a code block of that
  size, a line of coloured input (`text` spans, P58), a directory
  entry, a formatted line (question 4).

### Open questions (for Andreas; nothing is decided here)

1. **What a cut looks like when the line wraps.** Background: the
   layout can only start a piece cheaply if it does not need to know
   how many cells came before it in the line. So each piece wraps on
   its own: where one piece ends and the next starts (every 16 KiB of
   a line longer than 16 KiB) the row may end early, a short row in
   the middle of the line, and a tab after a cut counts its stop from
   the cut, not from the start of the line. Lines up to 16 KiB look
   exactly as today. `pathlamp render` shows the same rows as the
   viewer. *Recommended default:* accept the short row; nothing is
   lost and every character still maps to its place in the file. The
   alternative (carrying the cell count from piece to piece) makes
   the layout of a piece depend on all the pieces before it, which is
   the cost this story removes.
2. **A long line with wrapping off** (`-S`, `view.wrap` false, or
   scrolled sideways with `view.hscroll`). Background: today the line
   is one row, millions of cells wide, and building that row is the
   same cost as wrapping it. *Recommended default:* a line longer
   than 16 KiB shows as one row per piece, each up to 16 KiB wide and
   scrolled sideways as any row; nothing is lost. The alternative is
   to show only the first piece with a mark that the rest is hidden
   until wrapping is turned on, which needs a new run class (a
   contract change) and hides text.
3. **The piece size** is a constant in the layout (16 KiB: about 2 ms
   a piece in release, 7 ms in debug, and a window of six screens of
   100 by 30 needs two). *Recommended default:* no option for it.
4. **Raising `format.max_line`** (64 KiB, code 6): a formatted line
   is laid out from the plan's rows (`crates/pathlamp-layout/src/
   format.rs`), which these two stories do not cut. The same piece
   table can carry it (a piece is a run of the plan's rows), as a
   third story, about 5 points, after these two. It is **not filed**:
   *recommended default:* file it in code 6 (formatted data) once
   these two are merged, and keep the cap at 64 KiB until then.

* **Decided 2026-12-14 (P98):** seams accepted when a long line wraps;
  with wrapping off, one row per piece. Questions 3 and 4 as
  recommended.

## Acceptance criteria

- [ ] A budget test (`crates/pathlamp-tui/tests/`, the virtual client,
      100 by 30, bounds per build as `format_budget.rs` has them): on
      a one-line file of 16 MiB of printable ASCII, the turn that
      opens it wrapped, the turn that turns wrap off, the turn that
      turns it on again, a page scroll, going to the end (`G`) and
      back to the top are each within the bound. The same for the
      open, the wrap turns and a page scroll on a 16 MiB line with
      text that is not ASCII in every piece. Red before the viewer
      counts pieces.
- [ ] The window stays bounded by the screen on that file: the pieces
      laid out are those near the screen, not the line (the check the
      window properties make, `check_window`).
- [ ] The window-equivalence properties
      (`crates/pathlamp-tui/src/window_tests/property.rs`) hold on
      documents that have lines of several pieces, alone and between
      short lines, wrapped and not: every motion, `view.info`,
      `view.cursor`, the column cursor and `sel.get` answer as a view
      of the whole document does. So every row still maps to its
      source in a window that starts or ends inside a line.
- [ ] `view.goto target=line value=N` lands on the first row of a
      line of several pieces and `G` on its last
      (`goto_end_long_line.rs` holds for such a line); with line
      numbers on, only the first row of the line has the number, also
      when the window starts inside the line.
- [ ] What else on the main loop is linear in the line is measured
      and written in "As built"; what breaks the budget outside the
      layout and the window is reported up, not fixed here.

## Execution notes

* **Depends on:** [long-line-pieces](long-line-pieces.md), and on
  questions 1 and 2 above.
* **Crates:** pathlamp-tui.
* **Files:** `crates/pathlamp-tui/src/window.rs`, `view.rs`
  (`show_document!`, `DocView`), `gutter.rs`, `motion.rs`; as the
  properties find them `column.rs`, `selection.rs`, `cursor.rs`,
  `mouse.rs`; `window_tests/` (property, oracle, mutants); a new
  budget test under `crates/pathlamp-tui/tests/`. Docs: the module
  documentation of `window.rs`.
* **Points:** 8 (5 before the adjustment, for both halves). If the
  column cursor or the selection needs more than making the
  properties pass, stop and split that part off.
* **Split roles:** no. The layout's source mapping is the other
  half's; this one is driven by the existing window-equivalence
  properties and a budget test, with `red:` commits as usual.
* **Model:** opus.
