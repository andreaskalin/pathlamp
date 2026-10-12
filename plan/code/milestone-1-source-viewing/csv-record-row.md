# The record view shows the row under the cursor in a CSV file

As a reader
I want the record view of a delimited file to show the row my cursor
is on
so that `x` in a CSV file shows what I am looking at, not the row
above it.

## Refinement

* Found 2026-10-12, by the tabs story's agent and confirmed by the
  orchestrator in a terminal: in `small.csv` with the cursor on the
  row `cy`, `x` shows the record of `Anna`, the row above; on the
  first data row it shows the header's record.
* The cause: the client finds the row by arithmetic on source lines
  (`crates/codeless-tui/src/view.rs`, `show_document!`: `line -
  (table.start.line + 1)`), which assumes markdown's divider line
  between the header and the rows. A delimited file has no divider,
  a quoted field may hold line breaks, so a record may take several
  lines, and blank lines are no records.
* The row is to come from what is drawn: the record shown is that of
  the table row on the cursor's screen row. Prefer a way with no
  arithmetic on source lines at all (the layout knows which row it
  drew on a line); if that needs a new field on a layout line, it is
  an addition to `codeless-layout`'s API, not to the position map.
  If the position map has to change, stop: that is split roles.
* Markdown tables keep their behaviour, the divider row included (it
  shows the header's record).
* `view.record` returns the row; its meaning does not change.

## Acceptance criteria

- [x] In a CSV fixture of a header and three records, `view.record`
      with the cursor on each drawn row reports that row: the header
      0, the records 1, 2 and 3. On the rule drawn under the header
      it reports the header's.
- [x] A record whose quoted field holds a line break is one row: the
      record after it is reported as the next row, not skipped or
      doubled.
- [x] A blank line in the file does not shift the rows after it.
- [x] A record of only empty fields (`,,`) is reported as its own
      row.
- [x] A markdown table's rows, header and divider report what they
      did before (the existing tests pass unchanged).
- [x] Property test: for a generated delimited file (quoted fields
      with line breaks, blank lines, short and long records), going
      down the drawn rows of the table reports the rows 0, 1, 2, …
      in order, each once.
- [x] Stability: nothing but the record shown changes; the table as
      drawn, the cursor and the status line are as before.

## Execution notes

* **Crates:** codeless-tui, perhaps codeless-layout (an addition to
  what a layout line says).
* **Commands:** view.record (existing, not changed).
* **Depends on:** csv-tables, tabs-and-editorconfig (it changed the
  same lines).
* **Model:** sonnet.

## As built (2026-10-12)

* `codeless_layout::Line::row`: the table row a line shows, the header
  0, every line of a wrapped row, the divider the header's; `None`
  elsewhere (`Builder::table_line`, `table.rs`). The client's
  `record_row` takes it; no arithmetic on source lines is left. The
  position map is untouched.
* It also corrects a markdown table whose row wraps: its continuation
  lines gave the wrong record before.
* A table with no columns has no row lines, so `view.record` says
  there is no table there (it showed an empty record before).
* Walked through by the orchestrator in `tmux` (a blank line, a `,`
  record and a quoted line break in the file: every drawn row shows
  its own record). Mutants on the diff: 7, one survivor in older code
  beside the change (which line of a wrapped row covers the row in the
  source), killed by a test.

