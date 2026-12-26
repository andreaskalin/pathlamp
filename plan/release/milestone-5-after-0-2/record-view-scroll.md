# A record taller than the screen can be scrolled

As a reader looking at a row of many columns in the record view
I want to see every field of the record
so that a field below the screen's last line is never out of reach.

## Refinement

* **Found 2026-12-12** by the plan of record-selection: the record
  view is always drawn from its first line (`crates/pathlamp-tui/src/view.rs`
  around line 1800, `(record, 0, 0)`), so the part of a record
  taller than the document area can never be seen. A line step in the
  record view moves a row (record-row-step), so nothing scrolls it.
* **To settle in the story's plan:** which keys scroll within a tall
  record (page keys? line keys when the record does not fit?) and how
  that sits with record-row-step's line step, without taking a key
  from another binding. A key binding choice goes to Andreas.
* **Points:** 3. **Model:** opus.

## Acceptance criteria

- [ ] A record taller than the area: every field can be brought onto
      the screen by keys, and by the command those keys run.
- [ ] A record that fits behaves as today (record-row-step's tests
      pass unchanged).
- [ ] The column cursor's and a selection's motions that stop at the
      last record line drawn (record-cursor, record-selection) scroll
      the record instead where it has more lines.

## Execution notes

* **Files:** `crates/pathlamp-tui/src/view.rs`, `record.rs`.
* **Depends on:** record-selection.
