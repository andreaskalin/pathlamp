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

- [x] A budget test (`crates/pathlamp-tui/tests/`, the virtual client,
      100 by 30, bounds per build as `format_budget.rs` has them): on
      a one-line file of 16 MiB of printable ASCII, the turn that
      opens it wrapped, the turn that turns wrap off, the turn that
      turns it on again, a page scroll, going to the end (`G`) and
      back to the top are each within the bound. The same for the
      open, the wrap turns and a page scroll on a 16 MiB line with
      text that is not ASCII in every piece. Red before the viewer
      counts pieces. **Split 2026-12-15:** the open and the wrap-off
      turn of the line that is not ASCII are over the bound (layout
      costs, see "As built"); they moved to
      [long-line-non-ascii-cost](long-line-non-ascii-cost.md), and
      their test is ignored until it is done. Bounds 2 s debug /
      400 ms release, for CI runners ("As built").
- [x] The window stays bounded by the screen on that file: the pieces
      laid out are those near the screen, not the line (the check the
      window properties make, `check_window`).
- [x] The window-equivalence properties
      (`crates/pathlamp-tui/src/window_tests/property.rs`) hold on
      documents that have lines of several pieces, alone and between
      short lines, wrapped and not: every motion, `view.info`,
      `view.cursor`, the column cursor and `sel.get` answer as a view
      of the whole document does. So every row still maps to its
      source in a window that starts or ends inside a line.
- [x] `view.goto target=line value=N` lands on the first row of a
      line of several pieces and `G` on its last
      (`goto_end_long_line.rs` holds for such a line); with line
      numbers on, only the first row of the line has the number, also
      when the window starts inside the line.
- [x] What else on the main loop is linear in the line is measured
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

## As built

* **The window counts pieces.** `DocView` keeps the piece table
  (`pieces`, made by `cut_pieces` at the first layout of a document and
  again when a plan starts or stops; `blocks` is its length) and asks it
  through the document shown (`shown`) instead of the two vectors
  `block_lines` and `block_offsets`, which are gone: `block_of_offset`
  is `Pieces::of_offset`, a line's pieces are its block's
  (`pieces_of_line`), `within_source` and `window_offsets` read the
  pieces' starts. The window layout and the measurer take the table and
  call `layout_pieces` and `heights_pieces`. `locate` holds the line's
  first piece, `locate_last` (`G`) its last, `locate_from` the first,
  `locate_holding` the piece of the offset kept inside the line. A
  reweave keeps the height pass only with the same piece table, and
  measures again the pieces of the blocks that changed.
* **Chopped lines.** With wrapping off (or scrolled sideways) a piece is
  one row of up to 16 KiB, about 1 ms to lay out in release (ASCII) and
  2 ms plus 1.5 ms to measure (not ASCII). A window of six screens was
  then 112 pieces, 112 ms for ASCII. Chopped, the window holds at most
  `REACH` (64 KiB) of source beyond the lines it is placed for on either
  side (`reach_back`, `reach_on`, and `measure_lines_within`, so that
  the height pass does not measure past it either).
* **Edges inside a line.** A row of a selection by rows at the edge of
  a layout of pieces (the window, or a piece laid out alone by `aside`)
  reads the rest of its line from the pieces beyond it (`seams`), as the
  whole layout does (`window_tests/long_lines.rs`). A column placed far
  into a long line (`place_column`) holds the piece of its character.
  The gutter needs nothing: the window's first row is never on the
  screen unless the window starts at the document's top (it holds at
  least one piece above the screen's first), so a row is numbered from
  the row before it as before; `goto_end_long_line.rs` checks the
  numbers far into a line and at its end.
* **Tests.** The window properties run on documents with up to three
  lines of 1 to 12 pieces (ASCII; wide characters and combining marks;
  tabs and a control character), with steps that go to a long line and
  place the column far into one; `check_window` bounds a wrapped
  window's source (the screen's short lines and 8 pieces). A new
  property compares the window with this crate's view laid out whole
  (no rows), wrapped and chopped, with line numbers or not, including
  `view.render`: the frozen oracle does not chop a document's lines.
  `check_window` bounds a chopped window too: no more than twice
  `REACH` and 4 pieces of source above the screen and below it.
* **A chopped window kept too long** (found by that check in review, a
  backward search: 150 260 bytes below the screen). A window is placed
  with at most `REACH` beyond the lines asked for, but kept (`held`, a
  screen of rows of slack on either side) while the screen moves inside
  it; chopped, a window placed around a screen of a long line's pieces
  was kept for a screen of the short lines above them, with those
  pieces, up to a screen of rows of 16 KiB, below it. `hold` now also
  places a chopped window anew once it holds more than twice `REACH`
  beyond the pieces of the lines asked for (`DocView::near`; twice, so
  that scrolling a line does not place it anew every time).
  `window_tests/long_lines.rs` has the case: 245 760 bytes below the
  screen without the check, within the bound with it; with `REACH` made
  64 MiB it fails too (475 136 bytes). The property did not tell the
  two apart in 300 cases at the doubled bound, so the unit test is the
  evidence.
* **Layout crate:** `layout_window` had no caller left and is removed;
  `heights_range` is private (only `heights` calls it). Their tests in
  `format_heights.rs` and `source_wrap.rs` use `layout_pieces` and
  `heights_pieces`.
* **Measured** (`tests/long_line_budget.rs`, 100 by 30, one line of
  16 MiB, a machine shared with a mutants run; debug / release):

  | turn | ASCII | not ASCII |
  |---|---|---|
  | open (and first frame) | 117 / 47 ms | 638 / 104 ms |
  | wrap off | 260 / 34 ms | 859 / 113 ms |
  | wrap on | 31 / 4 ms | 101 / 14 ms |
  | page scroll | 2 / 0 ms | 2 / 0 ms |
  | `G` | 114 / 7 ms | not asked |
  | back to the top | 9 / 1 ms | not asked |

  Before this story the open was 1.2 s / 4.1 s in release.
* **What else is linear in the line on the main loop**, in the open
  (release, ASCII / not ASCII; debug in brackets): `doc.open` (reading,
  decoding and parsing the file) 25 / 37 ms (61 / 65 ms); the piece
  table (`pathlamp_layout::pieces`) 0.6 / 45 ms (0.7 / 448 ms), which
  for text that is not ASCII walks the graphemes of the whole line and
  counts its characters; showing the document otherwise (the view's
  copy of the text, its line starts, the layout of the first window and
  the first frame) about 20 ms (50 ms). The open of the ASCII line is
  within the budget in both builds.
* **The test's bound** (after review; the precedent is
  search-budget-on-runners: a runner is 2 to 4 times slower than this
  machine in a debug build). The first bound, 400 ms debug / 100 ms
  release as `format_budget.rs` has it, failed once in `cargo xtask ci`
  under a mutants run (wrap off, ASCII, debug: 417 ms; three reruns
  285-291 ms). Measured again, the line as above, debug / release:

  | turn, ASCII | here, quiet | here, loaded | before the story (on `main`) |
  |---|---|---|---|
  | open | 117-142 / 47-52 ms | 129-250 / 87 ms | 9.5 s / 1.5 s |
  | wrap off | 260-289 / 34-37 ms | 284-417 / 59 ms | 9.3 s / 1.3 s |
  | wrap on | 31-35 / 4 ms | 34 / 7 ms | 8.3 s / 1.2 s |
  | page scroll | 2 / 0 ms | 2 / 0 ms | 3 / 0 ms |
  | `G` | 114-131 / 7-8 ms | 139 / 16 ms | 234 / 20 ms |
  | top | 9-10 / 1 ms | 14 / 2 ms | 2 / 0 ms |

  Not ASCII: wrap on 101-178 / 14-22 ms, page scroll 2-4 / 0 ms; open
  638-1031 / 104-177 ms, wrap off 859-1664 / 113-185 ms.
  The bound is now one per build, 2 s debug / 400 ms release: the
  slowest ASCII turn, wrap off, is about 1.2 s / 0.35 s on a runner at
  4 times this machine's loaded time (1.7 and 1.1 times room), and the
  open and the wrap turns before the story were 4 times the bound and
  more in both builds, so they fail it. Page scroll, `G` and top were
  cheap before the story too; they are kept in the test as turns that
  must stay cheap. The open and wrap off of the line that is not ASCII
  pass the bound here but not at 4 times (2.5-6.6 s debug, 0.4-0.7 s
  release): they alone stay in the ignored test; the wrap on and the
  page scroll of that line are in a test that runs.
* **Reported up, not fixed here:** for a 16 MiB line of text that is
  not ASCII, the open and the turn that turns wrapping off break the
  budget, in release too (the ignored test in `long_line_budget.rs`).
  Both are the layout half's costs: the piece table walks every
  grapheme of the line (448 ms in debug), and a chopped piece is
  measured by laying it out and laid out again, about 3.5 ms in release
  and 30 ms in debug, so a screen of 28 chopped rows alone takes 100 ms
  / 800 ms. Fixing them needs the layout to find a cut without walking
  the line from its start and to measure (or lay out) a chopped piece
  more cheaply, which changes `pathlamp-layout` beyond this story; it
  is a decision for Andreas whether that is a bug story of release 2.
* **Known limits** as the design says: `G` and the widest line
  (`view.hscroll`) measure every piece; on a line that is not ASCII that
  takes seconds. Not cut: a markdown paragraph, a line of a code block,
  a line of coloured input, a directory entry, a formatted line.
