# Selecting follows the rows on screen, and the text stays put

As a reader selecting text with the keyboard or by clicking
I want a line to be the row I see, the cursor to move while the text
stays where it is, and the cursor to be visible wherever it stands
so that selecting does not make the screen jump or take pieces of
rows I did not mean.

## Refinement

* Found by Andreas trying the tui 5 demo and the cursor mode
  (2026-10-11), decided the same day (P48). Paragraphs are drawn with
  their source lines joined, so a source line is an arbitrary piece of
  one or two rows: `V` marked part of a row and then jumped by several
  source lines, a triple click took a fragment, `0` and `$` went to
  places that were not the ends of anything seen. `j` and `k` are the
  pager's scroll, so the text moved under the cursor and a selection's
  start left the screen. On an empty line the cursor vanished.
* **A line, when selecting, is a row as drawn.**
  * `sel.start mode=line` selects whole rows: from the row the anchor
    is drawn on to the row the cursor is drawn on, each in full (what
    is copied is the source those rows show, from the first row's
    first character to the last row's last, with the line end after
    it when the row ends its source line).
  * A triple click selects the row clicked.
  * `view.goto target=line_start|line_end` go to the first and last
    place of the cursor's row; `find` and `till` stay on that row.
* **In the mode the cursor moves and the text stays.**
  * New target `view.goto target=row direction=next|prev count`: the
    column cursor goes to the row drawn below or above, keeping its
    sticky column, over rows of the same source line too; a row with
    nothing drawn is a row to stand on. `j`, `k` (and the arrows that
    `document` binds to the line scroll) are bound to it in `cursor`,
    in all three profiles.
  * Every motion of the column cursor scrolls the view only when the
    cursor would leave it, and then by as little as brings it back
    (the scroll margin of the pager's cursor line does not apply in
    the mode). Entering the mode scrolls nothing.
  * `sel.start` turns the column cursor on if it is off: `V` from the
    document enters the mode with the cursor's row selected. A
    selection made with the mouse outside the mode is as it was
    (context `select`, the pager's keys).
* **The cursor is always visible**: on a row with nothing drawn (an
  empty line; not a frame row or a rule, which `row` steps over) one
  cell at the row's start is drawn as the cursor.
* Stability is part of the behaviour and is tested as such: see the
  criteria on what does not move.
* The orchestrator walks through the result in a real terminal
  (`tmux`) before the story is ticked: select three rows with `V j j`,
  select words across two rows, on `docs/architecture.md` at 80x24.
* Contract rows are written (`docs/command-signatures.md`: the eight
  targets, `sel.start`).

As built:

* **Rows to stand on** (`DocView::stands`, `column.rs`): a layout line
  with a place, or an empty line (`DocView::empty_row`): no place, no
  frame row, no rule, and no line below draws the source line it
  stands for. So the blank row the layout puts above a heading or
  between two blocks the source has nothing between is no row to stand
  on: `row` steps over it, as over a frame row, a table's rule and a
  thematic break. An empty line of a code block and of a quote is one.
* **`view.goto target=row`** (`DocView::move_rows`,
  `column_motion.rs`) moves the cursor line to the next or previous
  such row, `count` times or as far as there are, and leaves the
  offset the cursor was last put at, so the sticky column is kept over
  short rows and empty lines. `line_start`, `line_end`, `find` and
  `till` walk the places of the cursor's row only (`Walk::row_edge`,
  `Walk::along`); the bound by `Source::line_around` is gone.
* **Scrolling only at the edge**: the motions of the column cursor and
  `view.cursor` with a `col` (so a click in the mode) call
  `DocView::reveal_cursor(rows, 0)`: with no margin it leaves the top
  alone while the cursor's row is in the view and else brings that row
  to the nearest edge. Entering the mode calls nothing that scrolls.
  The pager's motions are as they were, with the column on too:
  `view.scroll`, `view.goto` with the old targets and `view.cursor`
  with only a `line` keep the scroll margin, and the column cursor
  follows the cursor line at its sticky column. They may leave the
  cursor line on a frame row or a rule, where no cell is drawn.
* **The cursor on an empty line** (`column::paint`) is one cell: in the
  first column of a row that draws nothing; else where the nearest
  line of the same block that has a place starts its text (a code
  block's lines, after the frame and the gutter); else after the bars
  the row starts with (a quote's). Its `col` is 1 and its offset the
  start of its source line, as before.
* **A row's source** (`DocView::row_source`, `selection.rs`), for
  `sel.start mode=line` and the triple click: from the row's first
  place to the end of its last character; out to the start of the
  source line when no row above shows that line, and to the end of the
  line's text when no row below does. So a row that is all of its
  source line is that line with its markup (`# Head`, `- item`,
  `| a | b |`), and a row of a wrapped or joined paragraph is what it
  shows: the white space it was wrapped at is not in it, and the line
  end of a source line joined inside it is.
* **`sel.start mode=line`** covers from the row that shows the anchor
  to the row that shows the cursor, whichever comes first, and adds
  the line terminator when the last row ends its source line (the last
  line of a text without a final line end has none). An end no row
  shows (an empty line, a fence given to `sel.extend`) stands for its
  source line, so an empty line selected is its line end. The
  highlight is the cells that show the range, as before: an empty line
  inside a selection has no cell of its own.
* **`sel.start` turns the column cursor on**, on the first place of
  the cursor line (not on a search mark: the selection is the area's
  and the marks are the active view's), and anchors there. With a
  selection the mouse made outside the mode it puts the cursor at that
  selection's free end, keeps the range and sets the mode. A selection
  with the column off now only comes from `sel.set`; the `select`
  context and the pager's motions on it are as they were.
* **Triple click** (`mouse::click_range` count 3) is `row_source` of
  the row clicked, without the line terminator, in the mode and
  outside it.
* **Keys**: `j`, `k`, `down`, `up` in `cursor` of the three profiles,
  `ctrl-n`/`ctrl-p` in emacs and `ctrl-e`/`ctrl-y` in less (the chords
  `document` binds to the line scroll); labels `row down`, `row up` in
  the Move group. less's `enter`, `e` and `y` stay the mode's own
  (copy, end of word, copy).
* Limits left: a line scrolled sideways does not scroll to a cursor
  outside the columns shown (as in the earlier stories). In a table
  whose cells wrap, a row's range runs from its first to its last
  character in source order and so covers cells drawn on its other
  rows. `char`, `word` and `word_end` still step over empty lines.
* The tests are `tests/column_rows.rs`, `column_scroll.rs`,
  `column_scroll_property.rs`, `column_empty_row.rs`,
  `row_selection.rs`, and the triple clicks in `mouse_click_select.rs`
  and `mouse_click_range.rs`.

## Acceptance criteria

- [x] `V` on a row of a joined paragraph selects exactly that row
      (`sel.get`'s text is what the row shows, by `doc.text`); each
      `j` adds exactly one row and each `k` takes one back; the
      highlight covers whole rows and nothing else.
- [x] While rows are added with `j` from the middle of the screen, the
      screen row the selection started on does not change
      (`view.info`'s top is constant) until the cursor would pass the
      last row of the view; then the view moves by one row per `j`.
- [x] A triple click selects the row clicked, in a joined paragraph,
      a wrapped code line and a table row.
- [x] `0` and `$` in the mode go to the first and last character of
      the cursor's row; `f`/`t` do not leave the row.
- [x] `view.goto target=row` keeps the sticky column over rows of
      different lengths and over an empty line, where the cursor is
      drawn as one cell; with the column off it is 1002
      `view.no_column`.
- [x] `h l w b e` at the edges of the view scroll by what brings the
      cursor back and no more; entering the mode with `v` or `V`
      leaves `view.info`'s top as it was.
- [x] Outside the mode `j`, `k` and a mouse selection behave as
      before (the pager's tests pass untouched).
- [x] Property test: for any document, width and sequence of the
      mode's motions, the cursor's cell is inside the view after every
      step, and the view's top changes only on a step whose cursor
      would otherwise have been outside it.

## Execution notes

* **Crates:** codeless-tui (`column.rs`, `column_motion.rs`,
  `selection.rs`, `mouse.rs` for the triple click, the view's
  scrolling); codeless-keymap (profiles and labels for `row`).
* **Commands:** view.goto (target `row`; `line_start`, `line_end`,
  `find`, `till` by the row), sel.start (rows; turns the column on).
* **Depends on:** cursor-placement, click-select.
* **Model:** opus.
