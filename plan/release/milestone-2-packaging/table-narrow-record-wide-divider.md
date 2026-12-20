# The record view survives a very narrow screen, and the divider fits

As a reader of tables with wide characters
I want the record view and the divider to be right at every width
so that a narrow pane does not end the program.

## Refinement

* **Found 2026-12-20** by the test writer of table-cell-width-per-run;
  both older.
* **Record view, a panic:** `lay_out_record` in
  `crates/pathlamp-layout/src/table.rs` pads a label with
  `" ".repeat(label_width - l.width)`. The label column is at most half
  the width, so at a width of 1 to 3 it is 1 cell and a wide character in
  the header is 2: the subtraction overflows. Smallest case:
  `layout_record` on `| 界 |` with its divider, row 0, width 1.
* **Divider:** with East Asian Ambiguous characters taken as wide and the
  Unicode glyphs, each `─` is 2 cells but the divider is made of `w + 2`
  of them, so it is twice as wide as the row. Smallest case: `| a |`: row
  3 cells, divider 6.
* `table_props.rs` leaves both cases out, and says so.

## Acceptance criteria

- [ ] The record view lays out at every width from 1, without a panic, for
      the cells `table_props.rs` makes.
- [ ] The divider is as wide as the rows with ambiguous characters wide;
      `table_props.rs` takes both cases in.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). After
  table-cell-width-per-run.
* **Points:** 2. **Model:** sonnet.
