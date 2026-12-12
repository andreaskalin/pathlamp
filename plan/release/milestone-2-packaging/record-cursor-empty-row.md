# The column cursor never stands outside a record with no values

As a reader looking at a table row whose cells are all empty, in the
record view
I want the column cursor and a selection never to stand on text of
another row
so that what I select or copy is always of the row I see.

## Refinement

* **Found 2026-12-12** by the test writer of record-selection: in a
  body row whose values are all empty, `view.column enabled=true` in
  the record view puts the cursor on offset 7, the header row's `|`
  (line 3), so `v v` then selects `|`, outside the row. A gap in
  [record-cursor](record-cursor.md) (merged): its rule "the first
  character of the record's first value" has no character to name.
  record-selection's property leaves such rows out.
* **Default chosen by the orchestrator** (Andreas may change it): in a
  record with no value character the column cursor cannot be turned
  on: `view.column enabled=true` and `sel.start` fail with an error
  that says the row has no value to stand on, and the cursor stays
  off. If it is on when such a row is shown (a row step, a scroll), it
  is turned off, as `view.column enabled=false` does. The contract row
  of `view.column` gains that sentence before dispatch.
* **Points:** 2. **Model:** opus.

## Acceptance criteria

- [x] `view.column enabled=true` in the record of a row whose values
      are all empty fails with that error; nothing is painted; the
      cursor stays off. The same for `sel.start` and for `v` in the
      vi profile.
- [x] A row step or scroll onto such a row with the column cursor on
      turns it off and clears any selection.
- [x] record-selection's property includes rows whose values are all
      empty.

## Execution notes

* **Files:** `crates/codeless-tui/src/record.rs`, `column.rs`,
  `selection.rs`; tests in `crates/codeless-tui/tests/record_cursor.rs`
  and `record_selection_property.rs`.
* **Depends on:** record-selection.

## As built

* `DocView::record_without_value` (`record.rs`) says whether the record
  shown has no value place. `DocView::column_on` (`column.rs`) now
  returns a `Result`: in such a record it fails with 1002
  `view.no_value` ("the row has no value for the column cursor to stand
  on") before anything moves, so `view.column` (on or flipped) and
  `sel.start` (which turns the cursor on through it) fail and the cursor
  stays off. `v` in the vi profile is `view.column enabled=true` in the
  `record` context, so the key reports the same error in `dispatched`.
* `record::leave_changed`, run after every command, turns the column
  cursor off and clears the selection (`leave_cursor_mode`) while such
  a record is shown: this covers a row step, a scroll, and any other way
  the cursor could be put there (`view.cursor col=`, the mouse).
* The descriptions of `view.column` and `sel.start` name the error;
  `docs/commands.md` regenerated.
* Tests: five in `tests/record_cursor.rs` (view.column, sel.start in
  both modes, `v`, a row step from either side, a half-page scroll);
  `tests/record_selection_property.rs` no longer filters out rows whose
  values are all empty, and for them checks that `v` fails with 1002 and
  nothing is selected or painted (a drag selects nothing there).
