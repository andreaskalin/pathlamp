# A table is measured without being laid out

As a reader of data files
I want a table laid out once and not twice at its first drawing
so that a large one opens sooner, and scrolling sideways costs nothing.

## Refinement

* Split from [large-tables-open](large-tables-open.md) on 2026-12-26: the first of five. Its design study
  measured, for a CSV file of 5 MB and 8 columns: first drawing 5.9 s, `view.hscroll` 2.5 s, `view.wrap`
  4.5 s, 1.9 GB. A cell costs 3.3 µs and 1.65 kB in the layout, and 400 bytes in the model.
* `DocView::hold` in `crates/pathlamp-tui/src/window.rs` measures and then lays out. For a table
  `measure` in `crates/pathlamp-layout/src/heights.rs` calls `build_block` and throws the lines away;
  `widest_chopped` does it once more at each sideways scroll.
* **Settled:** `table::lay_out` is taken apart in three:
  * *The measure*, for any width: for each column the widest cell, the longest word, the number of
    cells; the width of the text. One pass, some words for each column, nothing kept for a cell.
  * *The plan* for a width, from the measure: the stage (natural, shrunk, scroll), the widths of the
    columns, the cap, the `TableLayout` entry, the height of the header.
  * *The rows*, a range of them, drawn by the plan: the lines of today.
* Quick ways for printable ASCII, for other text (å, ä, ö) and for cells with emphasis, code or links;
  anything else through `render_cell`. The count of lines in a word wrap does not exist (`HardRows` in
  `wrap.rs` is its model). `widths` from the parser cannot be used: it takes ambiguous characters as
  narrow and knows nothing of tabs and sanitising.
* The rule for a row of more than six lines (`TALL_ROW`) looks at every cell. Two neighbouring lines of a
  greedy wrap are together wider than the column, W, so a cell narrower than 3(W+1) and without a hard
  break is never above six; only the others are counted, up to the first tall one. The bound has a
  property of its own. `scroll_cap` needs numbers of the rows only when the padding is above its bound.

* **Settled after the tests, 2026-12-26:** a table at the top level is measured without layout; one in a list or a
  quote is a part of a larger block, is laid out to be measured as now, and has to be right. The tenth is
  that of today's layout: when plain-cell-costs-little makes the layout quicker, the bound is looked at again.

## Acceptance criteria

- [x] For random tables (ASCII, wide, combining, tabs, control characters, emphasis, links, hard breaks,
      short rows, in lists and quotes), any width, block mode and set of glyphs: `heights` equals what is
      read off `layout` (property).
- [x] `layout` gives the same lines, map and table entries as before.
- [x] To measure a table of 4N rows holds at most 16 bytes for each further row, in all three stages.
- [x] To measure takes at most a tenth of the time of laying the table out, also with å, ä, ö and with
      emphasis in each row (budget test).

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). After csv-breaks-and-quotes, which changes how a
  cell is laid out; `delimited` is set in one constructor for all who lay out a cell.
* **Points:** 5. **Model:** opus.

**As built:** `crates/pathlamp-layout/src/cell.rs` counts a cell's width, longest word and lines from its text; `table.rs` is measure, plan and rows.

**Verified 2026-12-27:** 3 red commits proven; 400 pinned tables unchanged, `heights` against `layout` over 10,000 random tables. A CSV file of 5 MB, release build: first drawing 3.2 s, now 1.7; `view.hscroll` 1.4 s, now 0.02, but for the first one, some 2 s in a viewer of 80 columns: it lays the table out again, unwrapped (large-tables-open); `view.wrap` 2.4 s, now 1.0; peak 2.6 GB, now 1.7. No review of its own: what is drawn is held by the pins. Full `ci` of the batch at b49e7230 (1,131 test programs), with 0.4's fmt-in-parts; the first run had failed on a test of the send key that did not count a pause, which is mended.
