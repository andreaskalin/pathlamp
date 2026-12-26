# A CSV file of some megabytes opens at once

As a reader of data files
I want an ordinary CSV file of 5 MB to open as fast as other text
so that the viewer does not stand still and take gigabytes.

## Refinement

* **Found 2026-12-26** after csv-missing-fields; older, 0.2.0 has it. An ordinary file: 8 columns, some
  50 bytes a record, 5 MB, about 100,000 records. Release build, 120x40, against the same text as
  `.txt`:

  | | `.txt` | `.csv` |
  |---|---|---|
  | `doc.open` | 0.11 s, 57 MB | 0.60 s, 326 MB |
  | First drawing | 0.12 s, 92 MB | **6.7 s, 1.6 GB** |
  | A line down, the bottom, after that | under 0.02 s | under 0.02 s |

  `pathlamp render` of 1 MB takes 2.0 s and 508 MB, of 5 MB 8.0 s and 2.5 GB. In proportion to the
  file, but some 3 kB for each cell, and the main loop stands still: a hard rule.
* A table is one block and is laid out whole, all its rows, at the first drawing. Source and text
  files are laid out a window at a time, in pieces (`crates/pathlamp-layout/src/pieces.rs`).
* **To look at when it is adjusted:** rows of a table as pieces, with the widths of the columns from
  the parser (`widths` is there) and the heights measured apart; what a cell costs in the model and
  in the layout (spans, runs, the map back to the source); a large markdown table and the formatted
  JSON lines have the same shape; what `render` writes may go out a piece at a time.
* From the review of table-padding-cost (2026-12-26): a CSV file whose first record is one cell of a
  third of the file and very many short fields still costs more than its size: 128, 256 and 512 kB
  take 1.5, 5.7 and 15.3 s of CPU and 0.3, 0.7 and 2.0 GB (before that story: 8.6 s for 128 kB). By
  reading, it is the wide cell's lines times the columns, about the size to the power 1.5.
* 8 points or more: split at the adjustment.

## Acceptance criteria

- [ ] The first drawing of the file above takes a time near that of the `.txt`, and at most a frame
      for each turn of the main loop, by a budget test in times a reference.
- [ ] Its memory is in the hundreds of megabytes at most, with the number set at the adjustment.
- [ ] Tables are drawn as before: exact rows, the frozen column, sideways scrolling, search marks,
      selection, the record view, wrapping.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui, perhaps pathlamp-source. **Split roles** (P100). After
  table-padding-cost.
* **Points:** 8. **Model:** opus.
