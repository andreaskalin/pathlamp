# A change mark and a match in a long record are where they are seen

As a reader of a CSV file with long fields
I want the mark of a change on the row that changed, and the cursor on a match I can see
so that a long record is read like any other text.

## Refinement

* **Found 2026-12-27** by the implementer of further-rows-of-a-record; both older.
* A git change mark in a record of several source lines is on the record's first row, whichever line changed
  (`crates/pathlamp-tui/src/marks.rs`). Settled: on the row that shows the start of the changed line, as each
  line of a text has its own.
* With two fields beside each other, each longer than the screen, `v` after a search can put the column cursor
  on a match below the screen (row 76 of a screen of 12): the text between two pieces of the left field has its
  rows further down (`mark_span` in `column.rs`). Settled: only a match that is drawn on the screen counts.

## Acceptance criteria

- [ ] A changed, an added and a deleted line in a quoted field mark the rows that show them, also after a wrap and a
      resize; `n` over the changes goes there.
- [ ] `v` and `view.column` after a search start on a match on the screen or on the row's first character.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After further-rows-of-a-record.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
