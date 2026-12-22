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

- [x] The divider is as wide as the rows with ambiguous characters wide,
      also for an odd column width; `table_props.rs` takes the case in.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). After
  table-cell-width-per-run.
* **Points:** 1. **Model:** sonnet.

## Test writer's notes (2026-12-22)

* `crates/pathlamp-layout/tests/table_props.rs`: the exclusion and its
  comment are gone; `every_line_of_a_table_is_as_wide_with_its_rules_in_line`
  now also draws `ambiguous_wide` (bool) and lays out with
  `AmbiguousWidth::Wide`. Its shrunk failure is kept in
  `table_props.proptest-regressions` (`|  |` / `|---|` at width 1: row 2
  cells, divider 4).
* New plain tests, both asserting divider width == first row width
  (`line_width` with ambiguous wide) and that the divider holds only
  `─`, `┼` and space:
  `the_divider_of_a_one_cell_column_is_as_wide_as_the_row_with_ambiguous_wide`
  (`| a |`: 6 vs 3) and
  `the_divider_of_an_odd_width_column_is_as_wide_as_the_row_with_ambiguous_wide`
  (`| abc | de |` ...: 22 vs 12).
* How the odd cell is filled is left to the implementer.

## As built (2026-12-22)

* The divider is built by measured width: each column's `w + 2` cells are
  filled with as many `─` as fit (`fill` in `table.rs`), and a cell left
  over, which only happens when a glyph is two cells wide, is a space at
  the column's end. The Ascii and Basic glyph sets and the narrow
  ambiguous width give what they gave before. The junction `┼` and the
  bars `│` are one glyph each, two cells wide in both the rows and the
  divider, so they needed no change.
* The record view has no rules of its own.
* Not fixed here, filed as ambiguous-wide-rules: the heading rule
  (`heading.rs`, `RULE_WIDTH` dashes whatever their width) and the frame
  round a code block (`code.rs`, its `┌ ─ ┐` border and `│` sides) count
  cells as glyphs too, so with ambiguous characters wide they are wider
  than their width. The implementer fixed the heading rule as well,
  without a test; the orchestrator took it out of this story.
