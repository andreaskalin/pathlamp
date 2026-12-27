# A CSV file of some megabytes opens at once

As a reader of data files
I want an ordinary CSV file of 5 MB to open as fast as other text
so that the viewer does not stand still and take gigabytes.

## Refinement

* **Found 2026-12-26** after csv-missing-fields; older, 0.2.0 has it. An ordinary file: 8 columns, some
  50 bytes a record, 5 MB, about 100,000 records. The first drawing takes 6 to 7 s and 1.6 GB, the same
  text as `.txt` 0.1 s and 92 MB; the main loop stands still meanwhile: a hard rule. A markdown table of
  that size: 4.1 s and 1.8 GB.
* **Split on 2026-12-26** after a design study, in this order: [table-measured-without-layout](table-measured-without-layout.md),
  [table-rows-as-pieces](table-rows-as-pieces.md), this one (the viewer),
  [plain-cell-costs-little](plain-cell-costs-little.md), [wide-cell-beside-many-columns](wide-cell-beside-many-columns.md).
  Reading the file on the main loop is [large-file-parsed-beside-the-loop](large-file-parsed-beside-the-loop.md).
* Formatted JSON lines are not of this shape: each line is a block, and one above `format.max_line` is not
  formatted.
* **Rejected:** estimated heights (they break the exact `top`, P59, and the view jumps); widths from the
  first rows (columns move while one reads); each record a block of its own (changes the model, does not help
  markdown); a worker (still 1.4 GB, and a state "not ready"); only the visible columns (search, selection
  and links need the map).
* **Settled:** nothing is estimated. Total rows, the bottom and the furthest sideways scroll come from the
  measure and the plan; lines are counted only in cells wider than their column. The widths are those of
  the whole table. **One pass over all cells at the first drawing is accepted**, as for a text file: some
  tens of milliseconds for 5 MB. What needs a change in the viewer:
  * `pieces_of_line` in `window.rs` gives all pieces of a block: for a table it is the piece with the line
    (`locate`, `locate_last`, `locate_from`, `locate_by`; so going to a line, anchors, a reload).
  * `seams` says that a piece which is not the first goes on with its source line: not so for rows.
  * `row_step` in `record.rs` stops after the window: steps go by the number of the row. The number of
    columns comes from the header.
  * `cut_pieces` runs before the width of the text is known (`view.rs`).
  * `kept`, for links woven in, compares plans by value.
* **Adjusted 2026-12-27,** after table-rows-as-pieces and further-rows-of-a-record:
  * The viewer uses `pieces_with_tables`; its pieces are for a width and options (`wrap_lines` aside), so they are
    made again after a resize, `view.wrap` of a block and a change of the options, not at a sideways scroll.
    The old `pieces` goes when nobody uses it.
  * The first sideways scroll lays the window out again, not the table: 2 s today.
  * The source line of a record whose cells are all empty is counted from the last record with text in the layout
    (`empty_record` in `line_source.rs`): with a window that record may be outside, and the document's rows
    are asked instead. The window may begin and end inside a record that is wrapped over many rows: what
    `line_source.rs` takes from the lines beside a line (the nearest that draws something, the first and the
    last of the record) holds there too.
  * Rows without any cell (a markdown table that misses many) count as no cells: a piece has at most 512 rows as
    well, so that a window stays small.
  * `docs/architecture.md` has the cut between rows; the orchestrator changes its sentence on the viewer.
* If the adjustment finds more than 5 points: the record view first and alone, tables kept whole in it.

* **Settled after the tests, 2026-12-27:**
  * The 32 bytes for a row are counted from the attaching of a client to the drawn frame. The copy of the document
    that the view takes (`current_document().into_owned()` in `view::follow`) is a story of its own:
    document-shared-with-the-view. So the first drawing is held to half the time of the reading in a release
    build and to all of it in a debug build, which is what `ci` runs.
  * A run of records without text, longer than a piece: several pieces start at one offset, so the piece of a line,
    a step or the column cursor is told by the row and not by the offset.
  * Tables are cut between their rows, so a window never begins inside a wrapped record.

## Acceptance criteria

- [x] A viewer with a window and one with the whole document answer alike over random tables and motions:
      lines, bottom, percent, sideways scroll, search, click, drag, column cursor, selection of rows, record
      steps past the window, `view.wrap`, resize, a reload with rows added above, links woven in.
- [x] The first drawing, the first sideways scroll, the bottom, `view.wrap` and a resize lay out a number of rows bounded by the
      screen, counted, for N rows and 8N.
- [x] The first drawing takes at most half the time of `doc.open` of the same file (9 times it now), for a
      CSV file and a markdown table (budget test).
- [x] The first drawing adds at most 32 bytes for each row, and a constant.
- [x] A line down in a table of 8N rows takes at most 1.5 times that in one of N.
- [x] The frozen first column stays in a window far below the header.

## Execution notes

* **Crates:** pathlamp-tui, a little of pathlamp-layout. **Split roles** (P100). `docs/architecture.md`,
  "Layout": a table is cut between rows; incremental by piece; "horizontal scroll with frozen header" is
  not so today (the header scrolls away) and is corrected.
* **Points:** 5. **Model:** opus.

**As built:** the viewer uses `pieces_with_tables`; a table is laid out by the rows near the screen (`window.rs`). A piece has at most 512
rows. `w`, `b`, `e`, `l` and `h` go over a run of rows without text at once (`over_rows_without_text`): the review found that they slid the
window over all of it, up to 1.4 s a press. The old `pieces` is gone from pathlamp-layout.

**Accepted:** planning the pieces again after a resize or `view.wrap` takes some 70 ms for 100,000 rows (1 to 3 s before). With 100 columns or
more a page down takes over a frame until [plain-cell-costs-little](plain-cell-costs-little.md) is in: the two go into one release. A long run of
cells that hold only characters without a width is still crossed line by line.

**Verified 2026-12-27:** 10 red commits proven. Review with 172,020 random steps in 2,506 documents and 8,626 over the socket: no difference from
`main` in what is shown. A CSV file of 5.5 MB in the release program: opens in 1.8 s (2.8), first sideways scroll 0.01 s (1.4 to 2.0), 980 MB at the
most (1,700); `w` over 200,000 empty records 1 ms (848). Full `ci` with tests-reach-no-real-pane at e2ddfd9d: passed, 12,371 tests.
