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

- [ ] With the record view on, `view.column enabled=true` puts the
      column cursor on the first character of the record's first
      value (its `line`, `col`, `offset` those of that character's
      source), and the virtual client's cell styles show the `cursor`
      overlay on that cell only.
- [ ] In the header's record (from the header line and from the
      divider) the cursor stands on the value cell, never the label.
- [ ] Character, word and line-edge motions (`l h w b e 0 $`) step
      over labels and the separator and stay inside values; line
      motions move over the record's lines with a value place.
- [ ] No motion leaves the record: on its last value character or its
      last line drawn, motions stay put; on its first line `k` stays.
- [ ] A row shown changes while the cursor is on: the cursor stands on
      the new record's first value character. The record view turned
      off: the cursor keeps its character.
- [ ] With the record view off, the column cursor behaves as before
      (the existing tests pass unchanged).
- [ ] The description of `view.column` says what its contract row says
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
