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

## Acceptance criteria

- [ ] `view.column enabled=true` returns `enabled`, `line`, `col`,
      `offset` of the first drawn character of the cursor line;
      omitted it toggles; `enabled=false` clears a selection.
- [ ] `view.cursor col=N` places the cursor on the unit that shows
      the source character N of the line and turns the column on; on
      `**bold**` a `col` on a `*` is the `b` or the place before the
      markup, whichever is nearer.
- [ ] `view.render` shows exactly the cells of the cursor's unit
      reversed: one cell for a narrow character, two for a wide one,
      the whole cluster for a combining sequence; in a code block
      with line numbers and in a table cell.
- [ ] Moving the cursor line down and up over lines of different
      lengths returns to the column it started from (sticky), on
      wrapped lines too; the cursor is never on a gutter, a frame, a
      separator or past the end of the text.
- [ ] With the column off, `view.render` and `view.cursor` are what
      they were before this story.
- [ ] Property test: for any document, width and sequence of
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
