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

- [x] With ambiguous characters wide, no row of a table in a stage other
      than `Scroll` is wider than its width, where the columns' floors fit
      (property).
- [x] The frozen first column ends where its bar ends, at both widths.
- [x] No row of the record view is wider than its width, except by a
      single grapheme that is.
- [x] The rows of a list item, and of a code frame in it, start at one
      column.
- [x] With ambiguous characters narrow nothing changes.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 4 (3 before the list's indent). **Model:** sonnet.

## Test writer's notes (2026-12-24)

All in `crates/pathlamp-layout/tests/`; no existing test was changed.

* `table_bars_ambiguous_wide.rs` (red): no line of a table that does not
  scroll is wider than the width (alone, in a quote, in a list item,
  wrap forced or not); the floors and the natural width at their
  boundary; the frozen width is the end of the first bar on every line,
  so a sideways scroll keeps the whole bar; the record view.
* The record property starts at width 6 (label, two-cell bar with its
  spaces, value: a cell each). At 6 to 8 the label column must give way
  (`width - 5`, or a single wide grapheme), not only the value.
* `list_hang_ambiguous_wide.rs` (red): the indent of every line of an
  item is as wide as its marker, the rows of a block start at one column
  and a frame's lines are equally wide, for nested lists of every marker
  kind. A task item starts with a paragraph there (see below).
* Guards, passing before: `narrow_layouts_pinned.rs` with
  `narrow_layouts_pinned.txt` (narrow layouts as drawn before the story)
  and the record's bar in one column with ambiguous wide.
* The red tests were seen to pass with a throwaway fix in `table.rs` and
  `list.rs`, not committed.
* Seen, not tested, the same at both widths, so outside "narrow is
  unchanged":
  * the frozen width of a scrolled table in a quote or a list item does
    not count the container's prefix (a code block's `frozen_width`
    does);
  * a task item whose first block is not a paragraph draws that block's
    first row after the checkbox and its other rows before it (a code
    frame's top border is shifted);
  * the narrow record view is wider than widths 5 and 6 with a long
    header (pinned as it is).

## Settled by the orchestrator (2026-12-24)

* The record view holds its width from 6 cells on, as the tests have it: with
  a wide bar the label column gives way. Only then: narrow is unchanged.

**Verified (orchestrator, 2026-12-24):** `xtask red` 2 of 2; full `xtask ci`
passed. The acceptance tests are unchanged by the implementer; the diff was
read by the orchestrator. Narrow layouts are pinned and unchanged.
