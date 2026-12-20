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

- [x] The helpers measure each style run on its own; the case above is a
      test of its own.
- [x] The tests of `table_graphemes.rs` pass with them, unchanged.
- [x] A property: in a laid-out table every line is as wide as its
      `line_width` says and the rules are in the same column on every
      line, over cells of marks, wide characters and styled spans.
- [x] `anything_lays_out_validly` passes 20 000 cases.
- [x] (Grown 2026-12-20: the fix turned a line one cell too wide into a
      panic.) No wrapped line is wider than its width, except one that
      holds a single grapheme that is; and the record view lays out at
      every width from 1 without a panic, its rule in one column.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100): the red step is the
  helpers and the case; the property is the writer's too.
* **Points:** 6 (3 before it grew). **Model:** sonnet (writer), opus
  (implementer).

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
* With 20 000 cases the property of the record view found two more
  defects, which are part of this story:
  * **A wrapped line wider than its width.** The word wrap fitted a word
    by the widths its units had where they were collected, and placed it
    with the widths they have on the line. In ``**a ****ᤳ𑶓e\u{301}****x y**``
    the adjacent strong spans are one style run, so U+1933 U+11D93 joins
    the space before it and adds one cell; at the start of a line it is
    two. The same text in one span has the space and the cluster as one
    unit, so it wrapped right. Paragraphs, lists and quotes had it too,
    as they share the wrapper. `Wrapper::fits` and `added` (`wrap.rs`)
    now decide by the cells on the line. Only a line that is `stale`, or
    starts inside a cluster, is measured again.
  * The hard wrap had the same fault, reached by coloured input whose
    sequences split a cluster; it uses the same measuring.
  * Both stopped re-measuring at a unit that added as many cells as where
    it was collected; three regional indicators after a dropped tab show
    that it can still have joined another grapheme. They stop at a unit
    that starts a cluster in both places.
  * **The record view panicked** where a label line was wider than its
    column, as a wide grapheme is at widths of 1 to 3. The label column
    is widened to its widest line for every field, so the bar stays in
    one column (module documentation of `table.rs`); the property now has
    the widths 1 to 3.

## Verified (2026-12-20)

Orchestrator: `xtask red`: 6 of 6 red commits red; `ci --affected` passed on
the second run. The first had one failure, in `keys_feed_sequence`: the two
viewers it compares had different project roots, `/` and `/tmp`, so a `.git`
was in `/tmp` for a moment. The same keys passed six times of six; not this
story. Merged and ticked.
