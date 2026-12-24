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

- [ ] Scrolled sideways, a table in a list, a nested list, a quote and an
      alert shows its container's prefix and its whole first column with its
      bar, and the other columns scroll beside it.
- [ ] A table outside a container is as before; the sideways scroll reaches
      the table's end in both.
- [ ] The rows of a code frame in a task item start at one column.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui. **Split roles** (P100). After
  table-bars-ambiguous-wide.
* **Points:** 2. **Model:** sonnet.
