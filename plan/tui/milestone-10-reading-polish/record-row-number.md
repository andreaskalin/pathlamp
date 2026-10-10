# The record view says which row it shows

As a reader
I want the record view to tell me which row I am looking at
so that I know where I am in the table when I leave it.

## Refinement

* Asked for by Andreas on the tui 6 demo (2026-10-10).
* The record view (`view.record`, `x`) shows one row transposed. It
  gains a first line, "row N of M", counting body rows from 1; the
  header row is not counted.
* The line is not part of the document: it maps to no source
  position.

## Acceptance criteria

- [ ] `view.record` on the third body row of a twelve-row table
      shows "row 3 of 12" above the fields (`view.render`).
- [ ] `view.record`'s result carries `row` and `rows`.
- [ ] The line is not selectable: it maps to no source position.

## Execution notes

* **Crates:** codeless-tui (record.rs).
* **Commands:** view.record (result gains two fields; record in
  `docs/command-signatures.md` by the orchestrator).
* **Depends on:** tui/milestone-6 record-view-ui.
* **Model:** haiku.
