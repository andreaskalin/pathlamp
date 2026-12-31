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

* **Crates:** pathlamp-tui (record.rs).
* **Commands:** view.record (result gains two fields; record in
  `docs/command-signatures.md` by the orchestrator).
* **Depends on:** tui/milestone-6 record-view-ui.
* **Model:** haiku.

## Adjusted (2026-12-31, against the code)

* **Read.** `view.record` answers `enabled` and `row` already (`crates/pathlamp-tui/src/record.rs:68`; the header is row 0). Only `rows` is missing. **Seen:** `{"enabled": true, "row": 1}`. The contract row in `docs/command-signatures.md:270` still says that it returns nothing.
* **The first line of the view is a poor place.** A record is drawn from its first line and cannot be scrolled (record-view-scroll is in 0.7), so an extra line hides a field on a low screen, and it moves every line that clicks, the column cursor and selection count from (`value_places` l. 207).
* **The status line has room:** `draw` (`crates/pathlamp-tui/src/status.rs:95`) has a list of short words left of the position (`cursor`, `reading…`). `row 3/12` fits there and moves nothing.

Acceptance criteria (replace):

- [ ] With the record view on the third body row of a table with twelve, the status line says `row 3/12`; on the header, `header`.
- [ ] `j` and `k` (`view.record_step`) change it at once.
- [ ] `view.record` answers `rows`, the number of body rows, beside `row`; both null outside a table.
- [ ] On a narrow terminal the word goes before the path or a message is cut, as the others do.
- [ ] Nested tables count their own rows.

* **Crates:** pathlamp-tui. **Contract:** `rows` in the row of `view.record`, by the orchestrator. **Split roles:** no. **Points:** 1. **Model:** sonnet (was haiku: nested tables and the order of the words need some care).
