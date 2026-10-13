# Every blank row is a row

As a reader selecting rows with `V` and `j`
I want every blank row to be one step of `j` and `k`, and to be marked
when it is inside the selection
so that what I see marked is what I get, line ends included, and the
cursor skips no row.

## Refinement

* Decided by Andreas at the tui 11 demo (2026-10-13; P53): a blank row
  inside a row selection (`V j j`) is marked like the other rows,
  "this is the vim behaviour"; and `j`/`k` in the mode stop on every
  blank row, not on one of two blank rows above a heading: "when we
  show selected blanks it is more predictable if all lines are treated
  the same; there are cases when one wants to select blank lines to
  get a set of linefeeds".
* **Why one of two is skipped today: the mapping, not special-case
  code.** Layout puts blank lines between blocks
  (`crates/codeless-layout/src/spacing.rs`): a blank line has no runs
  and maps to no source; its `source` is an empty range at the start
  of the source line it stands for, the k-th blank of a gap standing
  for the k-th source line after the block above while that line is
  above the block below, else for the block below's start. Above a
  heading there are two: in `text\n\n# Head` the first stands for the
  empty source line 2, the second for line 3, the heading's start. The
  cursor stands on a row with a place or on an empty row
  (`DocView::stands`, `crates/codeless-tui/src/column.rs`), and
  `empty_row` is false for the second blank, since the line it stands
  for is drawn below. So `row` (`move_rows`, `column_motion.rs`) steps
  over it, as over a frame row and a rule (rows-and-cursor, as built).
  Nothing in `codeless-layout` changes: the position map and the
  blank lines' `source` stay as they are; what changes is what the
  view does with a blank row that stands for no line of its own, a
  *spacer* below.
* **Rows to stand on**: every layout line that has a place or has no
  runs at all, a blank line of the layout whether it stands for an
  empty source line or is a spacer. Frame rows and rules are still
  stepped over (`markup_only`, all `rule`), and the cursor is still
  invisible when the pager's motions leave it there: Andreas accepted
  that (a copy takes the code, not the frame). `char`, `word` and
  `word_end` step over blank rows as before.
* **The cursor on a spacer** is drawn as on an empty line, one cell at
  the row's start (`empty_col`); `view.column` and `view.cursor`
  report `col` 1 and the line and offset of the start of the source
  line the spacer stands for, which is what `no_place` gives today.
  So the status line may name the heading's line while the cursor is
  on the blank row above it; a limit, accepted.
* **What a selection over blank rows covers.** A selection is a range
  of the source. By rows, each row contributes the source it shows
  (`DocView::row_source`, `selection.rs`), an empty source line its
  line end (as now), and a spacer nothing: the empty range at the
  offset it stands for. The range runs from the first contribution's
  start to the last's end, terminated as today. So `V` on `text`,
  `j`, `j` in the example selects `text\n\n`, and the second `j` adds
  nothing to the text; a third adds `# Head` with its line end. Either
  end may be a spacer: the cursor's row is known (`DocView::cursor`),
  and the anchor's kind is remembered by the selection (`Selection`
  gains it; its offset alone is the block below's start, which
  `row_around` would take for that block's row). A selection whose
  rows are all spacers is empty: `sel.get` and `sel.yank` are 1002
  (nothing selected), and the mode stays, as after a yank with
  nothing selected.
* **Marking.** A blank row (no runs) between the first and the last
  row of a selection, the ends included, shows one cell marked, where
  the cursor's cell is on an empty line, with the `selection` overlay:
  in either mode, with and without the column cursor. The rows of a
  selection are those that show its range, and, for a selection made
  in the mode, the anchor's and the cursor's row. Frame rows and rules
  inside a selection are marked as they are (their cells show the
  fence and the dashes). The cursor on a cell reversed already shows
  by bold and underline flipped; accepted.
* No change to `codeless-layout`, so no split roles.
* Contract: the `row` target in `docs/command-signatures.md` and the
  `sel.start` row say so (P53).

As built:

* **Rows to stand on** (`DocView::empty_row`, `column.rs`): a layout
  line with no place that is no frame row and no rule, and either has
  no runs at all (every blank line of the layout) or no line below
  shows the source line it stands for (the empty line of a code block
  or a quote, as before). `stands` is unchanged and so is `move_rows`;
  the old "no row to stand on" test (`drawn` below) became
  `DocView::drawn_below`, which only tells a spacer from an empty line.
* **Spacer** (`DocView::spacer`): a line with no runs whose source
  line is drawn below. `column_place`, `view.column` and `view.cursor`
  are as before (`no_place`: col 1, the offset of the start of that
  line), and the cursor is painted by the existing empty-line branch.
* **A selection by rows** (`selection.rs`): `Selection` gained
  `anchor_spacer` and `free_spacer`. `DocView::free` returns the free
  end and whether the cursor is on a spacer (`column` on and
  `spacer(cursor)`), `contribution` is the empty range at the offset
  for a spacer end, else `row_around` as before; `range_of` takes the
  `(offset, spacer)` pair. `selected()` is `None` for a row selection
  whose range is empty, so `sel.get` and `sel.yank` are 1002
  `sel.none` and the mode stays. Nothing else changed in the ranges.
* **Marking** (`selection::paint`): `DocView::selected_rows` gives the
  first and the last layout line of the selection: the first and the
  last line that show the range (`to_cell` of the start, and the last
  shown character walking back from the end), and for a selection
  made in the mode the rows of the anchor, the free end and the
  cursor (`DocView::row_of`, which finds a spacer's or an empty
  line's row by scanning the blank lines for the line they stand
  for). Every `empty_row` between is painted with the selection
  overlay in one cell at `empty_col`, before the other cells, so the
  cursor's overlay lands on top as ever.
* **The criterion said four steps** from `text` to `more` in
  `text\n\n# Head\nmore\n`; the layout also puts a blank row under the
  heading (it stands for `more`), which is a stop by the same rule, so
  it is five: empty line, spacer, `# Head`, the blank under it, `more`.
  The tests say five.
* **Five earlier tests the story did not list** said the old rule and
  follow P53 (orchestrator ruling), in one commit of their own:
  `column_empty_row.rs` `the_cell_of_the_cursor_shows_inside_a_selection_that_spans_the_empty_line`
  and `row_selection.rs` `each_row_down_adds_exactly_one_row_and_each_row_up_takes_one_back`
  expect the empty line's one cell;
  `selection_property.rs` `the_cells_drawn_selected_are_exactly_the_cells_of_the_selected_text`
  has "one cell on each blank row between the first and the last row
  with a selected character" in its model (still an equality);
  `column_cursor_property.rs` and `column_motions_property.rs` expect
  the one cell on a spacer too (the empty-row branch no longer needs
  `start == end`). `column_motions_property.rs` also draws a rule as
  `***` (front matter, as above) and its "`char` comes back" check
  leaves out a cursor on a blank row, a spacer now being reachable by
  `row`. Both ran 2000 cases (`PROPTEST_CASES=2000`) green, as did
  `selection_property.rs`.
* Limits: the cursor on the blank above a heading names the heading's
  line in the status line (as the story accepted); `row_of` scans the
  layout's lines on every paint of a row selection with an end on an
  empty line or a spacer: measured in a release build on 28 000 source
  lines (35 000 layout lines), an end on the last spacer, a draw costs
  about 0.50 ms with the selection against 0.09 ms without, so about
  0.4 ms per scanned end (two ends at most: under a millisecond, left
  as it is); a selection of spacers alone is
  painted not at all (`selected()` is `None`), the cursor's cell
  apart.
* The tests are `tests/blank_rows.rs` and `blank_rows_property.rs`
  (the property of the last criterion), and the three rewritten:
  `column_rows.rs`, `column_empty_row.rs`, `column_scroll_property.rs`
  (the last also draws a rule as `***`: a document that began with
  `---` is front matter).
* **After the merge** (2026-10-13, branch `blank-rows-v`): CI found
  two inputs of `cursor_mode_property.rs` that failed on `main`:
  `- alpha\n\n# alpha\n` with `h`, `2 w`, `k`, `V`, and
  `- alpha\n- alpha\n\n- alpha\n` from line 2 with `h`, `k`, `V`. In
  the first the rows are the item, the empty line 2 (offset 8), the
  spacer that stands for the heading (offset 9) and `# alpha`; `k`
  from the heading stops on the spacer and `V` there selects nothing.
  In the second the blank between the items of the loose list stands
  for line 2, a spacer too. The product follows P53; the model was the
  sixth earlier test that held the old rule: its motions were never
  modelled (it reads the cursor back), but `V` took the source line at
  the cursor's offset, which on a spacer is the line below. It now
  gives each end what its row contributes, nothing on a spacer, and
  wants 1002 from `sel.get` and the mode kept for spacers alone. A
  spacer is told from the screen: a row drawn blank above a drawn row
  whose reported source line is not empty. Both inputs are fixed cases
  (`rows_from_a_spacer_alone_select_nothing`), the first is a seed too.
* **A product bug found on the way** (`selection.rs`): the free end
  followed the cursor once its offset differed from the one parked
  when the selection was made, and a spacer has the offset of the line
  it stands for. `V` on the blank under a heading and `j` onto column
  1 of the line below (`text\n\n# Head\nmore\n`, the blank under
  `# Head`, then `more`) left the free end on the spacer: `sel.get`
  was 1002 where it is `more\n`. `Selection::parked` is now the offset
  and whether the cursor was on a spacer (`DocView::end`). The test is
  `blank_rows.rs`
  `from_the_spacer_down_onto_the_first_character_of_the_line_it_stands_for_is_that_line`,
  with its `red:` commit. No property found it: in their documents a
  spacer is above a heading or a list item, whose first character
  drawn is past the offset the spacer reports.
* Not decided by P53 and left as it is: `v` (by characters) on a
  spacer selects the first character of the line it stands for, so on
  the blank above `# Head` it is the `#`.

## Acceptance criteria

- [x] In `text\n\n# Head\nmore\n` at a width that wraps nothing,
      `view.goto target=row direction=next` from `text` stops on the
      empty line, then on the spacer, then on `# Head`, then on the
      blank the layout puts under the heading: five steps reach
      `more`, and `prev` goes the same way back; `view.render`
      shows the cursor's one cell on each of the two blank rows.
- [x] `V` on `text`, `j`, `j`: `sel.get` is `text\n\n`, and the
      highlight is the cells of `text` and one cell on each of the two
      blank rows; a third `j` adds `# Head` with its line end. `V` on
      the spacer, `k`, `k`: `text\n\n` too; `V` on the spacer, `j`:
      `# Head\n`. `V` on the spacer alone: `sel.get` is 1002 and `y`
      copies nothing and stays in the mode.
- [x] A selection by characters from a word of one paragraph to a word
      of the next shows one marked cell on the blank row between them,
      and `sel.get` is what it was.
- [x] A blank row inside a quote and inside a code block, and the
      blank between two items of a loose list, are rows to stand on
      and are marked inside a selection; a frame row and a table's
      rule are stepped over and draw no cursor, as before.
- [x] `view.column` on a spacer reports `col` 1 and the offset of the
      start of the line it stands for.
- [x] Stability: the selection and motion tests that do not involve
      blank rows pass untouched (`row_selection.rs`,
      `column_motions*.rs`, `column_scroll.rs`, `mouse_select*.rs`,
      the mouse clicks); of the tests that do,
      `column_rows.rs`'s
      `the_blank_line_the_layout_puts_under_a_heading_is_no_row_to_stand_on`,
      `column_empty_row.rs`'s
      `a_frame_row_a_rule_and_the_layout_s_own_blank_line_draw_no_cursor`
      and the spacer case of `column_scroll_property.rs` are rewritten
      to the new rule and renamed, and no other test changes.
- [x] Property test: for any document, width and sequence of `row`
      motions, every layout line the cursor lands on has a place or no
      runs, never a frame row or a rule; and for any row selection,
      `sel.get`'s text is the source from the first selected row's
      contribution to the last's, and every blank row between the
      selection's rows shows exactly one marked cell.

## Execution notes

* **Crates:** codeless-tui (`column.rs`: `stands`, `empty_row`,
  `empty_col`, `paint`; `selection.rs`: `Selection`, `range_of`,
  `row_around`, `paint`); `docs/configuration.md` (the row selection
  paragraph).
* **Commands:** view.goto (target `row`), sel.start, sel.get, sel.yank
  (what rows cover); none new.
* **Depends on:** rows-and-cursor, cursor-select.
* **Model:** sonnet.
* **Verified by the orchestrator** (2026-10-13): red check 2 of 2,
  `cargo xtask ci`, mutants on the diff 75 (54 caught, 21 not viable),
  and a walk through in `tmux` (`V j j j j` over two paragraphs to the
  blank above a heading: each blank row has its one cell, the cursor
  shows on the spacer). The criterion said four steps; five is right
  and is what it says now. Ruled: the five earlier tests that held the
  old rule follow P53; from a blank row `char` does not come back to
  it.
