# A column cursor

As a reader who wants to copy part of a line with the keyboard
I want a cursor that stands on one character of the cursor line
so that there is a place for a selection to start.

## Refinement

* `view.column` turns the column cursor on and off (omitted
  `enabled`: toggles) and returns `{enabled}` and, when on, `line`,
  `col`, `offset`. Turned on, it stands on the first character drawn
  of the cursor line. Turned off, a selection is cleared as by
  `sel.clear`.
* `view.cursor` gains `col` (from 1, in characters of the source
  line): it places the column cursor and turns it on; with the column
  on its result has `col` and `offset`. A place that is not drawn
  (markup, a folded part) is the nearest drawn one.
* The cursor is kept as a source offset: the start of a unit the
  layout draws. `codeless-layout`'s position map gains a public way
  to walk the units of a layout line (their cells and source
  offsets); it is the only change to layout, and it adds a reader,
  not a mapping.
* Moving the cursor line (`j`, `k`, `view.goto`, a jump, scrolling
  that moves the cursor) keeps the display column the cursor had when
  it was last placed or moved sideways (sticky), and takes the unit
  at that column on the new row, or the nearest one left of it, or
  the first one. On a wrapped source line the cursor line is still a
  source line: the cursor may be on any of its rows.
* Painted by the client: the cells of the cursor's unit are drawn
  reversed over whatever style they have (theme entry `cursor`,
  `reverse`); on a search mark or in a selection the cursor still
  shows. Nothing is painted with the column off.
* A line with nothing drawn (an empty line, a rule, a frame row) has
  no column: `col` is 1, `offset` the line's start, and nothing is
  painted beyond the cursor line's own marking.
* No key is bound here; the mode and its keys are `cursor-select`.
* Split roles (layout's source mapping).

As built:

* `PositionMap::units(line)` yields the units of a layout line that
  have a source, in column order, as `LineUnit { col, width, offset }`.
  A prefix (list marker, quote bar, hanging indent), a gutter, padding
  and a table's separators are not among them; the frame rows of a code
  block and a thematic break are, since their cells map to the fence
  and to the dashes.
* The state is one field, `DocView::column`: the source offset the
  cursor was last placed at, `None` while off (`codeless-tui`,
  `column.rs`). Where the cursor stands is read, not stored: the place
  of the cursor's layout line at the display column of that offset, or
  the nearest left of it, or the first. So no motion had to change, a
  line the cursor was put on finds it again, and another width keeps
  the character. Another document or revision turns the column off.
* A place is a unit at least one cell wide on a line that is not
  markup only (`mouse::markup_only`: frame rows, a table's rule) and
  not all rule (a thematic break). The gutter of a numbered code block
  has the class `rule` too, so "all" matters.
* `view.cursor col` looks for the character on the layout lines of the
  source line only; of two drawn characters as near, the one after the
  markup is taken. `col` without `line` is a column of the cursor's
  line.
* With the column on, `line` in both results is the source line of the
  cursor's character (a layout line may join several). On a line with
  nothing drawn it is the first source line that starts in the layout
  line's source range, so a table's rule is the delimiter line, where
  `view.cursor` with the column off says the header's.
* Painting: the theme overlay `cursor` (reverse) over the unit's cells,
  after the search marks and the selection. On a cell that is reversed
  already the cell stays reversed and its bold and underline are
  flipped, bold because a terminal may draw no underline.
* Limits: the cursor is not drawn in the record view, nor in a pane
  (the directory pane has a column of its own that is not painted);
  the view does not scroll sideways to show a cursor outside the
  window of `view.hscroll` (a cursor inside it is drawn in place).

## Acceptance criteria

- [x] `view.column enabled=true` returns `enabled`, `line`, `col`,
      `offset` of the first drawn character of the cursor line;
      omitted it toggles; `enabled=false` clears a selection.
- [x] `view.cursor col=N` places the cursor on the unit that shows
      the source character N of the line and turns the column on; on
      `**bold**` a `col` on a `*` is the `b` or the place before the
      markup, whichever is nearer.
- [x] `view.render` shows exactly the cells of the cursor's unit
      reversed: one cell for a narrow character, two for a wide one,
      the whole cluster for a combining sequence; in a code block
      with line numbers and in a table cell.
- [x] Moving the cursor line down and up over lines of different
      lengths returns to the column it started from (sticky), on
      wrapped lines too; the cursor is never on a gutter, a frame, a
      separator or past the end of the text.
- [x] With the column off, `view.render` and `view.cursor` are what
      they were before this story.
- [x] Property test: for any document, width and sequence of
      `view.cursor`, `view.column` and line motions, the cursor's
      offset is the start of a unit drawn on the cursor line (or the
      line's start when nothing is drawn), and `col` and `offset`
      agree with `doc.text`.

## Execution notes

* **Crates:** codeless-layout (a unit iterator on the position map),
  codeless-tui (`view.rs`, the cursor's state and painting),
  codeless-theme (entry `cursor`).
* **Commands:** view.column (new), view.cursor (gains `col`).
* **Depends on:** tui/milestone-5.
* **Model:** sonnet.
