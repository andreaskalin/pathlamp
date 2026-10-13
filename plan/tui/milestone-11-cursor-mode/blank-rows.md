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

## Acceptance criteria

- [ ] In `text\n\n# Head\nmore\n` at a width that wraps nothing,
      `view.goto target=row direction=next` from `text` stops on the
      empty line, then on the spacer, then on `# Head`: four steps
      reach `more`, and `prev` goes the same way back; `view.render`
      shows the cursor's one cell on each of the two blank rows.
- [ ] `V` on `text`, `j`, `j`: `sel.get` is `text\n\n`, and the
      highlight is the cells of `text` and one cell on each of the two
      blank rows; a third `j` adds `# Head` with its line end. `V` on
      the spacer, `k`, `k`: `text\n\n` too; `V` on the spacer, `j`:
      `# Head\n`. `V` on the spacer alone: `sel.get` is 1002 and `y`
      copies nothing and stays in the mode.
- [ ] A selection by characters from a word of one paragraph to a word
      of the next shows one marked cell on the blank row between them,
      and `sel.get` is what it was.
- [ ] A blank row inside a quote and inside a code block, and the
      blank between two items of a loose list, are rows to stand on
      and are marked inside a selection; a frame row and a table's
      rule are stepped over and draw no cursor, as before.
- [ ] `view.column` on a spacer reports `col` 1 and the offset of the
      start of the line it stands for.
- [ ] Stability: the selection and motion tests that do not involve
      blank rows pass untouched (`row_selection.rs`,
      `column_motions*.rs`, `column_scroll.rs`, `mouse_select*.rs`,
      the mouse clicks); of the tests that do,
      `column_rows.rs`'s
      `the_blank_line_the_layout_puts_under_a_heading_is_no_row_to_stand_on`,
      `column_empty_row.rs`'s
      `a_frame_row_a_rule_and_the_layout_s_own_blank_line_draw_no_cursor`
      and the spacer case of `column_scroll_property.rs` are rewritten
      to the new rule and renamed, and no other test changes.
- [ ] Property test: for any document, width and sequence of `row`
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
