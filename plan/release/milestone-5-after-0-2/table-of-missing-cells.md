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
  (from reading the source). Look first whether a newer comrak has mended it.
* Most of the memory is ours: `parse` and then the layout. A limit of our own is needed in any
  case; what is shown above it is all the text, as rows of text or a table without the cells
  that are missing. Nothing may be hidden.
* A report to comrak is written for Andreas to send, not sent.

## Acceptance criteria

- [ ] The cost of parsing and of rendering such a table is in proportion to the file, or bounded,
      with a test that fails with today's code.
- [ ] Every character of the file's text is still shown.
- [ ] Ordinary tables, also with some short rows, are as before.

## Execution notes

* **Crates:** pathlamp-markdown, perhaps pathlamp-layout. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
