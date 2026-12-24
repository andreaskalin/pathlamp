# A wide table in a list or a quote keeps its whole first column when scrolled

As a reader of a wide table in a list item
I want its first column to stay when I scroll sideways
so that I know which row I read.

## Refinement

* **Found 2026-12-24** by the test writer of table-bars-ambiguous-wide; older,
  from reading the code: `first_column_width` in
  `crates/pathlamp-layout/src/table.rs` is the first column with its bar,
  without what the list or the quote puts before the table, while
  `frozen_width` in `crates/pathlamp-tui/src/view.rs` takes that many cells of
  the whole row. So the first column is cut by the width of the indent. A code
  block's `frozen_width` has the prefix in it.
* Look at the same time: a task item whose first block is a code frame may
  have its top border shifted by the box (from reading `list.rs`).

## Acceptance criteria

- [x] Scrolled sideways, a table in a list, a nested list, a quote and an
      alert shows its container's prefix and its whole first column with its
      bar, and the other columns scroll beside it.
- [x] A table outside a container is as before; the sideways scroll reaches
      the table's end in both.
- [x] The rows of a code frame in a task item start at one column.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui. **Split roles** (P100). After
  table-bars-ambiguous-wide.
* **Points:** 2. **Model:** sonnet.

## Test writer's notes (2026-12-24)

All in `crates/pathlamp-tui/tests/frozen_in_container.rs`; no existing
test was changed.

* The fault was seen on screen first: at an offset the first column of a
  table in a list item loses its padding and bar, and the top border of a
  code frame that is a task item's first block is two cells right of its
  other rows (``- [x]`` with the fence on the next line; with the fence on
  the same line it is inline text).
* Tables (red): in eight containers, at several offsets, the four rows are
  the prefix and then the same table alone on a screen as much narrower.
  A click and the column cursor at the end of the first column, and a
  search mark in it, stay there.
* Code in a task item (red): the frame's rows start and end at one column;
  with code line numbers and scrolled, the frame and gutter stay and the
  code moves beside them.
* Guards: a table outside a container, the scroll's end in every
  container, a click and a mark right of the first column.
* **`first_column_width`.** The tests are on the screen only, so either
  the layout or the view may add the prefix. `FrozenRegion` documents it
  as "the cells at the start of every line of the table that stay in
  place", which includes the prefix, as a code block's `frozen_width`
  does; if the layout is corrected, its comment should say so.
* The red tests were seen to pass with a throwaway fix in `table.rs` and
  `list.rs`, not committed.
* Seen, not tested: a task item whose first block is a table or a quote
  has the same shifted first row as a code frame; a scrolled code block
  without line numbers in a container scrolls the prefix and the frame
  away with the code. No search or cursor motion scrolls sideways, and no
  table header is kept when scrolling down.

## Settled by the orchestrator (2026-12-24)

* The layout gives the number: `first_column_width` holds the container's
  prefix, as its documentation says and a code block's `frozen_width` does.
* In a task item whose first block is a table or a quote the rows start at one
  column too: the same fault, corrected in the same place.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed; full `xtask ci`
passed. The orchestrator corrected one guard (its offset hid the text it
looked for once the column was whole), and found by reading the diff that a
task item starting with a heading, a list, a rule or nothing lost its
checkbox: red test, then the fix.
