# Record view

As a reader
I want to see one table row as a list of field and value pairs
so that a row with many or very wide columns is legible without
scrolling sideways cell by cell.

## Refinement

* One new command, `view.record enabled=true|false`, toggles the
  record view for the table row under the cursor, matching `psql
  \x`'s expanded display (`research/web-and-navigator-ux.md`, B6).
  `markdown/milestone-3`'s `table-record-view` story already produces
  the field/value pairs as a layout result; this story only turns the
  toggle on and off and draws what it returns.
* The toggle applies to the row the cursor is on at the moment it is
  turned on; moving the cursor to a different row while the record
  view is active updates which row is shown, so the reader does not
  need to retoggle for each row.
* Turning the record view off returns to whatever stage the table was
  in before (natural width, shrink-and-wrap, or scroll) — this story
  does not change that stage, only layers a view on top of it.
* Each field's label is the column header; the value keeps its
  original alignment and inline styles, so nothing about the cell's
  content changes, only its layout.
* Out of scope: editing a value (codeless is read-only,
  `docs/architecture.md`, principle 2) and record view for anything
  other than a table row — a source-code line or a directory entry has
  no record view.

## Acceptance criteria

- [ ] `dispatch("view.record", {enabled:true})` with the cursor on a
      row of a wide-table fixture makes `view.render` show that row's
      cells as label/value pairs, one per line, using the column
      headers as labels.
- [ ] Moving the cursor to a different row while record view is
      active changes which row's fields are shown, verified via
      `view.render` before and after a `view.goto` to the next row.
- [ ] `dispatch("view.record", {enabled:false})` restores the table's
      prior on-screen layout (natural, shrink-and-wrap, or scroll),
      identical to a `view.render` taken before the toggle was turned
      on.
- [ ] `view.record` on a cursor position that is not inside a table
      returns error 1002 (nothing to do), not a blank record view.
- [ ] `keys.feed` for the bound record-view key produces the same
      `view.render` output as the equivalent `dispatch("view.record")`
      call.

## Execution notes

* **Crates:** codeless-core (`view.record` handler), codeless-tui (the
  record-view rendering).
* **Commands:** view.record (new).
* **Depends on:** markdown/milestone-3 (table-record-view).
* **Model:** sonnet.
