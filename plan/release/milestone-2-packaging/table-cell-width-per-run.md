# A table cell is padded for the width it is drawn at

As a reader of a table with combining marks
I want the column rules to stay in line
so that such a row does not stick out by a cell.

## Refinement

* **Found 2026-12-20** by ci-failures-2026-12-20, through the random case
  ``"a`\u{1b164}`\u{9cb}"`` at width 5 of the property
  `anything_lays_out_validly` (GitHub run 50602164190, `linux-musl`).
* The helpers `cells` and `width` of the layout tests
  (`crates/pathlamp-layout/tests/common/mod.rs`) measured a line as one
  string. The renderer draws each style run on its own, and since
  join-within-run the layout measures so; `line_width` in
  `crates/pathlamp-layout/src/lib.rs` does too. The case above is the
  helpers' mistake only.
* With helpers that measure per run, three tests of
  `tests/table_graphemes.rs` fail, and they are right: a cell with the
  cluster U+1933 U+11D93 is padded for one cell less than it is drawn at,
  so the row is 11 cells wide under a header of 10, and the rule after it
  is out of line. The old helpers joined the cluster to the space before
  it and hid that.
* Where: the cell's width comes from its units (`cell_lines`, `Row` in
  `crates/pathlamp-layout/src/table.rs`).

## Acceptance criteria

- [ ] The helpers measure each style run on its own; the case above is a
      test of its own.
- [ ] The tests of `table_graphemes.rs` pass with them, unchanged.
- [ ] A property: in a laid-out table every line is as wide as its
      `line_width` says and the rules are in the same column on every
      line, over cells of marks, wide characters and styled spans.
- [ ] `anything_lays_out_validly` passes 20 000 cases.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100): the red step is the
  helpers and the case; the property is the writer's too.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
