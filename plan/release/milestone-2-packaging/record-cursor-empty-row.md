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

- [ ] `view.column enabled=true` in the record of a row whose values
      are all empty fails with that error; nothing is painted; the
      cursor stays off. The same for `sel.start` and for `v` in the
      vi profile.
- [ ] A row step or scroll onto such a row with the column cursor on
      turns it off and clears any selection.
- [ ] record-selection's property includes rows whose values are all
      empty.

## Execution notes

* **Files:** `crates/codeless-tui/src/record.rs`, `column.rs`,
  `selection.rs`; tests in `crates/codeless-tui/tests/record_cursor.rs`
  and `record_selection_property.rs`.
* **Depends on:** record-selection.
