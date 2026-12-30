# The record view marks a changed field

As a reader of a CSV file that an agent has changed
I want the record view to show the change marks
so that I see what changed in the record I am looking at.

## Refinement

* **Found 2026-12-30** by the test writer of record-of-empty-cells: the record view draws no change marks, for any record. `docs/configuration.md` ("Change marks") promises them for a CSV or TSV table and names no exception.
* **To look at first:** whether the marks' column is there with the record view open, and what `Lines` in `crates/pathlamp-tui/src/marks.rs` is given for its rows.
* **Settled:** git knows lines, not fields. A field has the mark of the line it begins on, so in a record on one line, which is most of them, every field has the record's mark: drawn on the record's first row only. In a record of several lines a mark is on the first field that begins on that line, or on the first row when none does.
* Markdown tables the same. Nothing is asked of git that is not asked today.

## Acceptance criteria

- [ ] A changed, an added and an unchanged record on one line: the mark on the first row, or none; going to the next record moves it.
- [ ] A record of three lines with one changed: the mark is where the refinement says, chopped and wrapped.
- [ ] A record next to removed lines has `-`, by the rule of the table.
- [ ] The column's width does not change when the record view opens or closes.

## Execution notes

* **Crates:** pathlamp-tui. After record-of-empty-cells. One implementer, test-first.
* **Points:** 2. **Model:** sonnet.
