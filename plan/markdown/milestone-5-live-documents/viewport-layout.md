# Laying out only what is near the view

As a reader
I want a 50 MB log or a 100 000-line source file to show its first
screen at once and scroll without a pause
so that opening a large file costs what the screen costs, not what
the file costs.

Split from large-files on 2026-10-15, when markdown 5 was adjusted
against the code. The first half (large-files, now the compact layout)
makes every laid-out line cheap; this half stops laying out lines
nobody is looking at.

Split again on 2026-10-15, when the red tests were written (see
"Decided" and "Split" below): this file is the window, the height pass
and the pager motions and jumps; `viewport-layout-cursor.md` is the
column cursor, the selection, the mouse, the hints, the TOC and the
record view on the window.

## Refinement

* *What is there.* `codeless_layout::layout_blocks(document, width,
  options, glyphs, previous, &[BlockId])` lays out a chosen set of
  top-level blocks and reuses the lines of the others from a previous
  layout: the incremental layout `docs/architecture.md` promises
  ("Layout is incremental by block") exists in the pure crate. The
  view never uses it: `show_document!` (`codeless-tui/src/view.rs`)
  makes a closure that calls `layout(&whole, …)`, and `DocView.top`
  and `DocView.cursor` are indices into `layout.lines`, which about
  fifty places in `view.rs`, `motion.rs`, `mouse.rs`, `column.rs`,
  `column_motion.rs`, `selection.rs`, `search_marks.rs`, `tokens.rs`
  and `dir_pane.rs` read.
* *The window.* `DocView` keeps a layout of a **window** of
  consecutive top-level blocks, `first_block..last_block`, chosen so
  that its lines cover at least two screens above the top line and
  three below. `layout.lines` is the window's lines; `top` and
  `cursor` stay indices into it, so the fifty readers are unchanged
  as long as what they look at is in the window, which every motion
  guarantees before it reads: a motion that would leave the window
  slides it (lays out the blocks needed, drops the blocks that are
  more than two screens away, through `layout_blocks` with the old
  layout as `previous`, so nothing in the window is laid out twice),
  then moves. A `line` block is one top-level block per source line,
  so the window of a source file is a few hundred lines, whatever the
  file.
* *What needs the whole document.* `G`, `50%`, `view.goto
  target=line`, `nav.goto`, a search hit, a mark, `nav.back`: they
  name a source line or offset; the block that holds it is found by
  binary search over the top-level blocks' source ranges
  (`Document.blocks`, in order), the window is laid out around it,
  and the view shows it. The percent in the status line and
  `view.info` come from the source line over the line count
  (`percent_of_line` exists), not from layout lines. `last_top` (the
  last top the view may scroll to) is computed when the window holds
  the last block, else the window slides first. The TOC, the hints
  and the link focus (`view.goto target=link`) work on the window:
  a link outside it is reached by sliding to its block first (the
  links come from the document, not the layout). Search marks are
  drawn for the window's lines; `tokens.rs` already asks for the
  viewport's source lines.
* *The small document* is one window: a document whose blocks all fit
  in the window behaves exactly as today, and every existing TUI test
  must pass unchanged. That is the regression net.
* *What is not changed.* `codeless render` still lays out the whole
  document (it prints it all). `codeless-layout` is not changed unless
  `layout_blocks` needs a cheaper "reuse" path for the sliding window;
  if it does, that is a pure change under the same API. The core and
  the document model are untouched: this is view state, which belongs
  to the client ("the core never assumes rows and columns").
* *Risk.* This is at the 8-point ceiling. If, during execution, the
  fifty readers turn out to need a second indexing scheme (a global
  line number per layout line), stop and split: the window with the
  pager motions and jumps first, the column cursor, selection and
  mouse hit-testing second; never grind through.

## Decided (Andreas, 2026-10-15): option A

The test writer found what the refinement missed: `view.info`'s `top`
("the first line of the document's layout on screen, counted from 0"),
`view.scroll`'s result (`top`, the same number) and `view.cursor`'s
`index` count **layout lines over the whole document**, and
`last_top`, `scrolled` and the block and heading motions (`stepped`
over `block_starts`/`heading_starts`) count them too. A view that lays
out a window cannot know them unless it knows every block's height.
(`percent` was never at risk: `DocView::percent` is
`percent_of_line(cursor source line, source lines)` already.)

**Option A: a cheap whole-document height pass.** The client measures
the height of every top-level block at the current width and options,
without runs, position map or styling; `top` and the rest stay exact
and no contract changes. The window does the expensive layout. Option
B, `top` by source line, was a contract change (P59). The Risk note's
case has come: the story splits in two, each at most 8 points.

## Split (2026-10-15)

### What each half gets

* **This story, half 1 (8 pts):** the height pass in `codeless-layout`;
  the window in `DocView`; the pager motions (`view.scroll`, block and
  heading motions), the jumps (`view.goto` by line, percent, block and
  heading, `view.cursor line=`, `nav.*`, `mark.jump`, a search hit,
  `follow`), `view.info`, `last_top` and `max_hscroll` on the window
  plus the pass. The four red commits already on the branch are its
  tests.
* **viewport-layout-cursor, half 2 (5 pts):** the column cursor and its
  motions, the selection and yank, mouse hit-testing and drags, the
  hints and the link focus, the TOC and the record view on the window,
  and the removal of half 1's wide-window rule.

### How half 1 merges without breaking half 2's features

Two indexing schemes after all, but the cheap kind: `top` and
`cursor` **stay local** indices into `layout.lines` (the window's
lines), and the view keeps a `base`, the whole-document layout line
the window's first line is, from the height pass. Only the
*reporters* add it (`view.info.top`, `view.scroll`'s `top`,
`view.cursor`'s `index`), and only the *consumers of totals* use the
pass (`last_top`, `scrolled`, `keep_cursor_in_margin`, `stepped`'s
starts, `max_hscroll`). The fifty readers of `layout.lines` are not
touched by half 1.

Half 2's features all read `layout.lines` beyond the screen somewhere:
`column.rs` and `column_motion.rs` scan forward to the next place with
text, `selection.rs` scans the whole layout for the line an offset
stands on, `mouse.rs` clamps a drag to the last layout line, `hints.rs`
and `link.rs` need the focused link's line, `record.rs` lays out the
table under the cursor. So that they keep working, and every existing
TUI test passes unchanged, half 1 has **the wide-window rule**: the
window is *narrow* (two screens above the top line, three below) unless
one of these is in use, and *wide* (every block: today's layout,
`base` 0) while **the column cursor is on, a selection exists, the
record view is on, hints are shown, or a link is focused**. The
directory pane's view is always wide, in both halves (a listing is not
where the cost is; the pane filter rebuilds its document anyway), and
so is the virtual client's area when no width is known. The window is
reconciled in one place (`DocView::reconcile(rows)`, say), at the end
of every dispatched command and event and before every draw; going
from wide to narrow or back rebases `top` and `cursor` by `base`.
Half 2 removes the rule and the window is narrow always.

So after half 1: a reader of a 100 000-line file scrolls, jumps and
searches on a window; turning the column cursor on or dragging a
selection in such a file costs one whole layout (today's cost, once)
until half 2; everything on a document that fits in one window is as
today. The threshold alternative (window only above a size) was not
taken: the oracle property requires the window to be bounded by the
screen for every document of 1 to 2 000 blocks, and a small document
being one window is the regression net anyway.

### The height pass

A pure function in `codeless-layout` (not a contract: the crate's
API grows by one function under the same `Layout` types; nothing in
`docs/architecture.md`'s shapes changes), with `layout`'s arguments,
that walks the document as `layout` does but keeps no runs, units or
styles. Per top-level block it reports: its **height** in layout
lines; the index of its **first line with text** (`None` when every
line is blank, as `motion.rs::starts_by` skips blank lines; a `line`
block of an empty source line is one); the lines with text where a
**heading starts**, at any depth (what `heading_starts` finds); and
its **widest line** in cells (for `max_hscroll`). It must agree with
the full layout exactly (criterion 6); the property with the existing
layout generators is the net, and `layout`'s own tests show the
`Debug` text unchanged.

It is measured **as a prefix, on demand**: `top`, `base` and the block
starts above the window need the heights of the blocks above it, which
is nothing at the top of the file; `last_top`, `G` and `max_hscroll`
need them all, and pay once per width and options. Measured once and
kept; a `view.wrap` of one block re-measures that block (the function
takes a set of blocks and a previous result as `layout_blocks` does), a
resize or a new revision all. The red first-frame test counts blocks
*laid out* through the probe on the layout closure; the pass is not
layout. "As built" reports the pass's wall clock on the 100 000-line
fixture and on the 5.9 MB `.rs` file (release), beside the first
frame's.

### The window's layout

`layout_blocks` as it is lays out the chosen blocks and reuses *every
other* top-level block from `previous`, so it gives a whole-document
layout. The window needs a layout of `first..last` only, reusing the
overlap with the previous window and dropping the rest: a pure addition
to `codeless-layout` beside `layout_blocks` (a range and an optional
previous layout with its range), or `layout_blocks` taught that a block
absent from `previous` and not asked for has no lines. Either is "a
pure change under the same API" as the refinement allows. The window's
`PositionMap` covers the window's lines; `to_cell` of an offset outside
answers `None`, which its callers (`search_marks.rs`, `tokens.rs`)
already handle, and `tables` and `code_blocks` hold the window's.

### Placement

The window is placed by the top line: `show_line(line, top_line,
rows)` finds `top_line`'s block (binary search over the top-level
blocks' source ranges) and lays out around it, then puts the cursor
on `line`'s layout line, which the window holds since `line` is within
`rows` of the top. A motion computes its target in whole-document
lines (`scrolled`, `stepped` over the pass's starts), slides the window
to hold it, and sets `top` local. The window is laid out so that
scrolling a screen at a time lays nothing out twice (red commit
`4051f75` checks after every step: a block in the window is never laid
out again while it stays there, and the blocks laid out in total are at
most the bound plus two per source line scrolled over).

### The branch

`codeless-wt/viewport-layout` is cut at `9c7dfb0`, before
reload-in-the-viewer merged; it is rebased onto `main` before the
implementer starts (its diff against `main` shows `reload.rs` removed
only because of that). The oracle under `src/window_tests/oracle/`
stays the copy of `9c7dfb0` it is: it is today's view for motions and
jumps, which reload-in-the-viewer did not change. The implementer
never edits it, nor `window_tests/*.rs`. **The oracle is removed after
half 2 is verified** (orchestrator's ruling: it stays only while it
guards the change), together with the property tests that drive it;
`first_frame.rs`, `jumps.rs` and `scrolling.rs` stay.

## Acceptance criteria

Each names the red commit on the branch that is its test; criteria 6
and 7 have none yet and get theirs from the test-writer role before
the implementer starts (split roles).

- [x] Opening a generated 100 000-line `text` fixture lays out at
      most the window's blocks (a counting layout closure in the test:
      the number of blocks laid out for the first frame is bounded by
      a constant times the screen height, not by the file) and the
      first frame is shown within a wall-clock ceiling in the test.
      *Red: `0aa51e7`, `first_frame.rs`: at most 10 blocks per screen
      row, within 20 s; the window starts at 0; `DocView::probe` and
      `DocView::window()` are its seams.*
- [x] `G`, `50 %`, `120 G`, `view.goto target=line value=99999`,
      `search.start` for a pattern on the last line, `mark.jump` to a
      mark far away and `nav.back` all land on the right source line,
      shown with its text and line number, and the frame after each
      shows a window that holds it. *Red: `8ffe3b5`, `jumps.rs` (also
      `nav.goto`).*
- [x] Scrolling by line, half page and page from the top to the
      bottom of the 100 000-line fixture and back never lays a block
      out twice while it stays in the window, and the number of blocks
      laid out in total is bounded by a constant times the lines
      scrolled over. *Red: `4051f75`, `scrolling.rs`.*
- [x] Every existing TUI test and snapshot passes unchanged: a
      document that fits in one window behaves as before, and the
      column cursor, selections, mouse clicks, hints, the TOC and the
      record view behave as before on every document, by the
      wide-window rule. *No red commit: the suite is the test
      (`cargo xtask ci`).*
- [x] Property test: for any document of 1 to 2 000 `line` blocks and
      any sequence of motions and jumps, the source line under the
      cursor after each step equals what the whole-document layout of
      today gives (the old path kept in the test as the oracle), and
      the cursor line is always inside the window. *Red: `b00cd56`,
      `property.rs`: the outcome, the cursor's and the top line's
      source line agree with the oracle after each of `view.scroll`,
      `view.goto` (line, percent, block), `view.cursor`,
      `search.start`, `mark.set`/`mark.jump`, `nav.back`/`nav.forward`;
      the window holds the cursor's block, is within the bound and is
      exactly what the layout holds.*
- [x] Property test (`codeless-layout`): for any document the existing
      layout generators make, at any width from 1 to 200 and any block
      modes, the height pass's height, first line with text, heading
      starts and widest line of every top-level block equal what the
      full `layout` gives (`block_starts`/`heading_starts` of
      `motion.rs` over it, line widths over it). *Red: to write.*
- [x] `view.info`'s `top` and `percent`, `view.scroll`'s result and
      `view.cursor`'s `index` are the whole document's numbers: in the
      oracle property they agree with the oracle's after every step,
      and on the 100 000-line fixture after `G`, `view.info.top` is the
      whole layout's line count less the document rows. *Red: to
      write, in `property.rs` and `jumps.rs`.*

## Execution notes

* **Crates:** codeless-layout (the height pass, new file beside
  `lib.rs`; the window's layout beside `layout_blocks`; nothing in
  the existing public types), codeless-tui (`view.rs`: the window,
  `base`, the heights, `reconcile`, the wide-window rule, `lay_out`,
  `last_top`, `settle`, `reveal_cursor`, `show_line`, `position`,
  `window()` and `probe` made real, `follow`; `motion.rs`: `scrolled`,
  `stepped`, `result`, `keep_cursor_in_margin` and the goto targets on
  whole-document numbers, `first_layout_line`'s callers after a slide;
  `cursor.rs`: `index`; `hscroll.rs` if `max_hscroll` moves). Tests:
  `crates/codeless-tui/src/window_tests/` (given) and
  `crates/codeless-layout/tests/heights.rs` (to write).
* **Commands:** none; `view.scroll`, `view.goto`, `view.cursor`,
  `view.info`, `view.render` serve it.
* **Depends on:** large-files (done). Before viewport-layout-cursor
  and ansi-input (which touch `codeless-layout` too).
* **Model:** opus.
* **Points:** 8 (the window, the pass, the motions; was the whole
  story's 8 before the split).
* **Split roles:** yes: layout's source mapping is what the window
  slides under. The four red commits are written; the test-writer role
  adds criteria 6 and 7's before the implementer starts, and the
  implementer changes nothing under `window_tests/` nor the new
  `heights.rs`.

## As built (2026-10-15, half 1)

* **The height pass** (`codeless-layout/src/heights.rs`).
  `heights_range(document, width, options, glyphs, blocks)` measures a
  range of top-level blocks; `heights` and `heights_blocks` are built
  on it. A `line` block laid out as its source text whose source is
  printable ASCII is one line of one cell per byte, read off the bytes
  (a source line never wraps): the common case of a large file. Every
  other block is built by the block builder, as `layout` builds it,
  and only its counts and widths are kept (`summarise`); the runs,
  units and map go with the builder. `widest` is measured with
  `codeless_text::width_of` and the layout's width options.
* **The window's layout** (`codeless-layout/src/lib.rs`).
  `layout_window(document, width, options, glyphs, blocks, previous)`
  lays out a range of top-level blocks, reusing the blocks of
  `previous` (a layout and its range); `layout_blocks` and it share one
  `assemble`, and `build_block` is the per-block builder the pass uses
  too. `layout_blocks`' output is unchanged.
* **The window** (`codeless-tui/src/window.rs`). `DocView` gained
  `window` (the blocks held), `base` (the whole document's line of the
  window's first), `windowed`, `rows`, `text_width`, the measure (a
  prefix of `BlockHeight`s with their global starts) and two closures
  made by `show_document!` (the window layout, which tells the probe
  of the blocks it lays out and not of those it reuses, and the pass).
  `top` and `cursor` stay local; the motions and reports count global
  lines (`global_top`, `global_cursor`), and every move ends in
  `place(top, cursor)`, which slides the window if the screen and the
  cursor are not within one screen of its edges (`SLACK`), placing it
  anew over two screens above and three below (`ABOVE`, `BELOW`), as
  far as the document goes. A source line is found by binary search
  over the blocks' start lines (`block_lines`), with its neighbours
  held (`locate`, `locate_from`); a global line by binary search over
  the measured starts. Totals use `lines_upto(n)`: the exact count, or
  some count above `n`, which is what every clamp needs, so the pass
  measures only to where a clamp could bind; `G`, `bottom`, block and
  heading motion past the last start and `max_hscroll` measure it all.
  Block and heading motion walk the measured blocks' `first_text` and
  `heading_starts`.
* **Window size.** On the 80x24 client of the tests (22 rows) the first
  window is blocks 0..88; a window holds at most about six screens of
  lines plus the blocks cut at its edges, well inside the tests' bound
  of 10 per row (240).
* **The wide-window rule.** `DocView::wants_wide`: no rows (the
  directory pane's view, the area before a client attaches), the column
  cursor, a selection, the record view, hints or a focused link.
  `ViewState::reconcile` runs at the end of `FrontEnd::dispatched` and
  at the start of `present`; `column_on`, `place_column` and
  `selection::shown` widen at once, because they read the layout
  beyond the screen within the command itself. Widening lays out the
  whole document (one `layout`, the probe told of every block);
  narrowing reuses the whole layout's lines for the window, laying out
  nothing.
* **`max_hscroll`** is a method now, measured as the layout measures:
  `codeless_layout::line_width` (each run's `width_of` with the
  layout's width options, the pass's own measure) over the whole
  layout's lines, or the pass's `widest` over every block in a window,
  so the clamp is the same either way. Against ratatui's width, which
  it used before, it differs where the ambiguous-width option is wide
  (as ruled) and for a grapheme ratatui counts wider than two cells
  (U+17D8, three to ratatui, two to `width_of`); no existing test
  changed. `settle`,
  `show_line`, `relayout_in_place` and `reweave` ask for it only while
  the view is scrolled sideways, so an unscrolled view never measures
  the whole document for it.
* **Tests added**: `window.rs`'s
  `a_window_of_markdown_moves_as_the_whole_document`: on
  `docs/architecture.md` and `idea-review.md` at three sizes, a view
  with a window and one forced whole answer the same to every scroll,
  block and heading motion, line, percent, bottom and top jump,
  `view.cursor` and `view.hscroll`, and agree on `view.info` and
  `view.cursor` after each (the window properties only use text
  documents). After review: a reweave whose document lays a block
  above the window out taller keeps the source line; a focused link
  screens away survives a reweave; `view.hscroll` reaches as far in a
  window as whole.
* **Reweave** (after review). It compares the whole document's layout
  lines before and after, as it did before windows (a window measures
  them all with the pass), and puts the view back by source line when
  they differ; a focused link widens the view before the focus is
  looked for. Whether weaving can change a height at all: `weave`
  (`codeless-nav`) cuts only as-written text spans, at word edges, and
  keeps their text, so the graphemes and their widths stay; the one
  way found is a link that starts with a combining mark after a space,
  which splits a grapheme and changes what wraps. The comparison does
  not rely on that.
* **Measured** (release, `codeless serve --headless --size 100x30`,
  `ctl doc.open` + `view.render`, then `view.goto target=bottom` +
  `view.render`; "before" built from `922eadb`, the red commits):

  | file | first frame before | after | `G` before | after | peak RSS before | after |
  |---|---|---|---|---|---|---|
  | 100 000-line `.txt` (the test fixture) | 5.34 s | 5.00 s | 6 ms | 9 ms | 275 MB | 195 MB |
  | 5.9 MB `.rs`, 70 000 lines | 0.46 s | 0.11 s | 22 ms | 25 ms | 368 MB | 313 MB |

  The pass alone (`heights` at width 92, release): 2.5 ms on the
  100 000-line fixture and 1.7 ms on the `.rs` file, against 0.30 s and
  0.34 s for the whole layout and 0.3–0.4 ms for the first window of
  88 blocks. On a 9 160-line markdown file (`docs/architecture.md`
  twenty times) the pass takes 91 ms, about the whole layout's 87 ms:
  markdown goes through the builder.
* **Limits.**
  * **Criterion 1's wall clock fails in a debug build, and not because
    of the layout.** `first_frame.rs` takes 30.0 s against its 20 s; of
    that, `crate::toc::refresh` in `Viewing::open` takes 29.9 s: it
    asks `doc.outline`, which parses the whole 100 000-line text file
    as markdown (`codeless-core`, "any other file is read as markdown").
    Release: 5.3 s of the 5.0–5.3 s first frame above. The window's
    part is about 0.1 s in debug. That code is outside this story
    (`codeless-core` is hands-off, the TOC is not the window's); it
    also blocks the main loop for longer than a frame. The block-count
    half of the criterion holds.
  * **For markdown the pass runs the block builder**, so it is cheap
    only for text and source documents (the printable-ASCII source
    line has a path of its own), and the probe does not see it: the
    probe counts what the window layout lays out, not what the pass
    builds to measure. A markdown block costs the pass what laying it
    out costs. A markdown
    document pays the pass as a prefix (nothing at the top, all of it
    for `G` or a sideways scroll).
  * Turning the column cursor on, starting a selection, showing hints,
    focusing a link or the record view on a large file costs one whole
    layout, as before this story, until half 2.
  * The window keeps the blocks on either side of a located line's
    block; a top-level block of no lines next to the line is assumed
    away (no generator makes one).

## Merged (2026-10-17)

After text-outline (P62) removed the markdown parse of a `text`
document from `doc.outline`, `first_frame.rs` meets its 20 s in a debug
build. Rebased on `main`: red check 7 of 7, `cargo fmt --check`, clippy
and `cargo xtask ci` pass. Merged.
