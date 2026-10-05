# Record view

As a reader
I want to see any table row transposed into field and value pairs
so that I can read a wide row's every field without scanning across
the screen.

## Refinement

* Cascade stage 4: one row shown as field/value pairs, one field per
  line, in the spirit of `psql`'s `\x` mode — treat that comparison
  as inspiration for the shape, not a verified specification, since
  the research notes could not confirm `\x`'s exact behaviour.
* This is a distinct rendering mode for a single, client-selected row
  (for example, the row under the cursor), not an automatic cascade
  stage chosen by width: `codeless-layout` exposes a function that
  renders one table row this way, given the table block and a row
  index.
* Field labels are the column headers; field values keep their
  cell's inline styling, reusing the same `Run` machinery as
  `table-natural`.
* A field whose value is too long for `width` wraps like an ordinary
  paragraph, reusing the `wrapping` story, and is never truncated.

## Acceptance criteria

- [x] Rendering a table's second row in record view produces one
      line per column, each starting with that column's header as a
      label.
- [x] A record-view field's value keeps inline styling from the
      source cell (a bold cell value stays bold).
- [x] A record-view field whose value is longer than the width wraps
      onto continuation lines instead of being truncated.
- [x] Record view for a table with N columns produces exactly N field
      lines, plus any wrapped continuations.

## Execution notes

* **Crates:** codeless-layout.
* **Commands:** none.
* **Depends on:** table-natural.
* **Model:** sonnet.
