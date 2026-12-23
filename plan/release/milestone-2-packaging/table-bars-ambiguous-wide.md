# A table measures its bars where ambiguous characters are wide

As a reader whose terminal draws ambiguous characters two cells wide
I want a table to fit the screen and freeze its whole first column
so that rows are not cut off and the columns stay in line.

## Refinement

* **Found 2026-12-23** by the opus review of 2026-12-22's merges; older, left by
  table-wide-divider and ambiguous-wide-rules. No option sets this width
  yet, so no reader sees it today.
* **Fitting** (`crates/pathlamp-layout/src/table.rs`): the room for the
  columns takes each `│` as one cell. `| ab | cd |` over `| e | f |` at
  width 9 gives rows of 10, reported as `Natural`.
* **The frozen column**: `first_column_width` adds one cell for the bar, so
  it is one short in every scrolled table of more than one column.
* **The record view** has the same count (`label_width + 3`; from reading,
  not shown with a probe).

* **A list's hanging indent** (review of 2026-12-23's layout merges; older):
  `width` in `crates/pathlamp-layout/src/list.rs` counts the marker's
  characters, not its cells. `- text text text` at width 8: the first row's
  text starts at column 3, the next rows' at column 2, and a code frame in a
  bullet item has its top border one column to the right of its other rows.

## Acceptance criteria

- [ ] With ambiguous characters wide, no row of a table in a stage other
      than `Scroll` is wider than its width, where the columns' floors fit
      (property).
- [ ] The frozen first column ends where its bar ends, at both widths.
- [ ] No row of the record view is wider than its width, except by a
      single grapheme that is.
- [ ] The rows of a list item, and of a code frame in it, start at one
      column.
- [ ] With ambiguous characters narrow nothing changes.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 4 (3 before the list's indent). **Model:** sonnet.
