# A table's divider fits with ambiguous characters taken as wide

As a reader whose terminal draws ambiguous characters two cells wide
I want a table's divider to be as wide as its rows
so that it does not wrap or stick out.

## Refinement

* **Found 2026-12-20** by the test writer of table-cell-width-per-run;
  older. (The record view's panic at widths of 1 to 3, filed with it, went
  into that story.)
* With `AmbiguousWidth::Wide` and the Unicode glyphs each `─` is 2 cells,
  but the divider is made of `w + 2` of them, so it is twice as wide as the
  row. Smallest case: `| a |`: row 3 cells, divider 6.
* No option sets `AmbiguousWidth::Wide` today, so no reader sees it yet.
* `table_props.rs` leaves the case out, and says so.

## Acceptance criteria

- [ ] The divider is as wide as the rows with ambiguous characters wide,
      also for an odd column width; `table_props.rs` takes the case in.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). After
  table-cell-width-per-run.
* **Points:** 1. **Model:** sonnet.
