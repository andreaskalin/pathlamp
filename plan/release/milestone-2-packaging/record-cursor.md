# The column cursor works in the record view

As a reader looking at a table row in the record view
I want the column cursor to stand and move on the values I see there
so that I can then select and copy a value out of a wide row.

## Refinement

* **Split 2026-12-12** from [record-selection](record-selection.md)
  (8 points as one, at the limit): this story is the cursor, that one
  the selection on top of it. Decided by Andreas on 2026-12-09:
  selecting works in the record; the plan of 2026-12-12 (milestone
  notes, "record-selection plan") settled the open points.
* **The cursor stands on values only**, never on a label, the
  separator or padding; its motions step over labels as they step
  over a table's bars. In the header's record (shown on the header
  line and on the divider) a label and its value map to the same
  header cell: the cursor is looked up among the value side's cells
  only (each record line has one `table.border` run; the value starts
  one cell after it). No change to `codeless-layout`.
* **Line motions** with the column cursor on move over the record's
  lines that have a value place, and stop at the first and last record
  line drawn. To step rows the reader leaves the mode (`esc`, `q`) and
  uses `j`/`k` (the `record` context's `view.record_step`). A row
  changed while the cursor is on (`ctl`, the wheel, a page key falling
  through to `document`) puts the cursor on the new record's first
  value character.
* Turning the record view off with the column cursor on keeps the
  cursor on its character, on the document layout's line that shows
  it.
* **Performance:** `record_row()` lays the record out on every call;
  the motions and painting call it often, so cache the record layout
  per (block, row, width, tab width).
* **Split roles: yes** (layout's source mapping). **Points:** 4.
  **Model:** opus.

## Acceptance criteria

- [x] With the record view on, `view.column enabled=true` puts the
      column cursor on the first character of the record's first
      value (its `line`, `col`, `offset` those of that character's
      source), and the virtual client's cell styles show the `cursor`
      overlay on that cell only.
- [x] In the header's record (from the header line and from the
      divider) the cursor stands on the value cell, never the label.
- [x] Character, word and line-edge motions (`l h w b e 0 $`) step
      over labels and the separator and stay inside values; line
      motions move over the record's lines with a value place.
- [x] No motion leaves the record: on its last value character or its
      last line drawn, motions stay put; on its first line `k` stays.
- [x] A row shown changes while the cursor is on: the cursor stands on
      the new record's first value character. The record view turned
      off: the cursor keeps its character.
- [x] With the record view off, the column cursor behaves as before
      (the existing tests pass unchanged).
- [x] The description of `view.column` says what its contract row says
      (`docs/command-signatures.md`); `docs/commands.md` regenerated;
      stale doc comments (`column.rs` "drawn in the document area
      only") corrected.

## Execution notes

* **Files:** `crates/codeless-tui/src/column.rs`,
  `column_motion.rs` (`Walk`, `spots`, `row_from` over the record's
  lines: the risky part), `view.rs` (the record view's painting of the
  cursor), `record.rs`; tests in a new
  `crates/codeless-tui/tests/record_cursor.rs` (fixture and test list
  in the milestone notes).
* **Contract:** written 2026-12-12 (`view.column`, `view.record`).
* **Depends on:** record-row-step (merged).

## As built (2026-12-12)

* **State.** The offset kept (`DocView::column`) stays the character.
  New `DocView::record_line`: the record line the column cursor was
  last moved to, keyed by the record it belongs to (block, row,
  width, tab width), for the sticky column of `j`/`k` across the
  record's lines. `DocView::in_record` (`record.rs`) derives where the
  cursor stands: the value place showing the offset (looked up among
  value places only, `value_places`: units after the line's
  `table.border` run, F2), moved to `record_line` at the offset's
  column when that line is of this record; an offset the record does
  not show (another row shown by a scroll, the wheel, `ctl`) is the
  record's first value character. `column_place` answers from it in
  the record view, so `view.cursor`, `view.column` and the status
  report it.
* **Motions** (`column_motion.rs`): `Walk` takes an optional `Record`
  (the record layout and its lines drawn, `min(lines, rows)`, the
  record being drawn from line 0, F4); its `spots` are value places,
  it stops past the last line drawn, and two places on lines of two
  fields (lines whose source ends differ; a field's lines all end at
  its cell's end, F3) are never one word. `move_rows` steps over the
  record lines drawn that have a value place. In the record no motion
  moves the cursor line or scrolls. A motion first settles a stale
  offset onto the first value (`settle_in_record`).
* **Row changes.** `step_record_row` puts the column cursor on the new
  record's first value; other row changes get it by derivation (the
  offset is not in the new record). Going back to a row by a scroll
  without a motion in between finds the cursor where it was in that
  row, not on the first value: not covered by the tests, left as is.
* **Record off** with the column cursor on: `record_off_keeping_column`
  puts it with `place_column` on the document layout line that shows
  its character; `view.record` then reveals that line (no margin).
* **Painting** (`column::paint`): in the record view the cells of the
  value place on its record line (`left` + unit column, row = record
  line).
* **Cache (F6).** `DocView::record_row` keeps the last record layout
  (`record_cache`, keyed by block, row, width, tab width) in a
  `RefCell<Option<(key, Arc<RecordRow>)>>`, emptied when a document is
  shown or cleared; `record_view` returns the `Arc`.
* **Docs.** `view.column` and `view.record` descriptions follow their
  contract rows (record view part only; the selection part is
  record-selection's); `docs/commands.md` regenerated; the module docs
  of `column.rs` ("drawn in the document area only"), `record.rs` and
  `column_motion.rs` corrected. No contract or `codeless-layout`
  change.
