# A change mark in a long record is on the row that changed

As a reader of a CSV file with long fields
I want the mark of a change on the row that changed
so that I see it where it is.

## Refinement

* **Found 2026-12-27** by the implementer of further-rows-of-a-record; older.
* A git change mark in a record of several source lines is on the record's first row, whichever line changed
  (`crates/pathlamp-tui/src/marks.rs`). Settled: on the row that shows the start of the changed line, as each
  line of a text has its own; the place is asked of `line_source.rs`.

* **Also here:** `view.record_step count=0` moves the cursor, from record 1000 to 1002 at the top of the screen: it
  falls through to a scroll by lines. Settled: it does nothing.

* **Settled 2026-12-29 (orchestrator):** a table has no change marks at all today (`marked_kind` in
  `crates/pathlamp-core/src/commands/git_marks.rs`; the test `a_table_file_gets_no_job`). The question of git 2
  (question 10) was about markdown only, and `docs/configuration.md` promises marks for every open file of the work tree:
  a table gets them, as source and text do. Going to the next change does not exist for marks; `view.goto target=line` is
  tested instead.

## Acceptance criteria

- [x] A changed, an added and a deleted line in a quoted field mark the rows that show them, also after a wrap and a
      resize; going to the next change goes there.
- [x] `view.record_step count=0` leaves the cursor and the screen.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core. One implementer, test-first, and a fresh reviewer (P129). After further-rows-of-a-record.
* **Points:** 1. **Model:** sonnet.

## Verified

Merged 2026-12-29 (732364e9d). Red proven: 070da473, b8576517, dccb6df5. The mark of a line of a record is on the row that shows its start (`Lines::starting_on`); tables get change marks; `view.record_step count=0` does nothing. Fresh review with 32,461 random marks: every line on one row, but for an empty line between records (record-of-empty-cells). Full `ci`: 14,240 passed, 0 failed.
