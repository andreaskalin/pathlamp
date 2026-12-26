# A small file with a wide table does not take gigabytes

As a reader of files that others wrote
I want no small file to use up the machine's memory
so that opening a file is always safe.

## Refinement

* **Found 2026-12-26** by the opus review of the merges from inline-places-parser to
  cells-without-leading-pipe; older. A header of many columns and many rows `|x`: every missing
  cell is filled in, so the cost is columns times rows. By `pathlamp render` 0.2.0: 8 kB takes
  2.7 s and 1.0 GB, 17 kB 8.5 s and 3.8 GB.
* comrak 0.55 has a limit of 500,000 filled-in cells that never counts: in its `table.rs`,
  `try_opening_row` gives `adjust_table_counters` an `i` that counts the filled-in cells already
  (from reading the source). comrak 1 has mended it: after comrak-1, the 8 kB file takes 380 MB.
* Most of the memory is ours: `parse` and then the layout. A limit of our own is needed in any
  case; what is shown above it is all the text, as rows of text or a table without the cells
  that are missing. Nothing may be hidden.

## Acceptance criteria

- [x] The cost of parsing and of rendering such a table is in proportion to the file, or bounded,
      with a test that fails with today's code.
- [x] Every character of the file's text is still shown.
- [x] Ordinary tables, also with some short rows, are as before.

## Execution notes

* **Crates:** pathlamp-markdown, perhaps pathlamp-layout. **Split roles** (P100). After comrak-1.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-26)

* The parser (`crates/pathlamp-markdown/src/blocks.rs`) fills rows up unless they miss more than 8
  cells for each byte of the table; above that a row holds its cells up to the last with text. The
  layout draws a row as far as it has cells, and `TableLayout` has the table's `width`, by which a
  short row moves sideways with its header (`moves_sideways` in the viewer).
* 8 kB: 501,930 cells before, 1,598 now; 365 MB of memory, 138 MB, most of it comrak's own; 3 MB of
  output, 25 kB. 64 kB: 145 MB.
* Left: many small tables just under the limit are filled up, in proportion to the file (64 kB: 289
  MB); an ordinary table after a hostile one is cut into a paragraph by comrak's limit.
* Filed: csv-missing-fields, table-padding-cost.

**Verified** 2026-12-26 by the orchestrator: `xtask red` 8 of 8; the full `ci` as above.
