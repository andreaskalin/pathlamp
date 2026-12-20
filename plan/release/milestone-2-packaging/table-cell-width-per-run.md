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

## As built (2026-12-20)

* The cause was `Builder::scratch` setting a `follows` field to `" "`,
  put there by b40bf6d8 (markdown/m3) on the premise that a table cell is
  drawn after the padding space and joins it. The renderer draws each
  style run on its own (join-within-run), so the premise was false and a
  cluster such as U+1933 U+11D93 was measured one cell too narrow.
* Only `scratch` ever set `follows`, so the field is removed, with the
  places that read it (`begin_line`, `push`, `cells`). A scratch builder
  now measures from an empty line, as any builder does.
* The unit property in `builder.rs` keeps both the plain and the scratch
  builder and checks the join rule from an empty line.
