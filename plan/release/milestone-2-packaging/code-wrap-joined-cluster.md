# A wrapped line of code is not wider than its width

As a reader of code with combining marks
I want wrapped code to stay within the screen
so that no cell is cut off.

## Refinement

* **Found 2026-12-20** by table-cell-width-per-run, which fixed the same
  fault in the wrapper of paragraphs, lists, quotes and tables; older.
* `wrap` in `crates/pathlamp-layout/src/code.rs` has its own cells and does
  not know how wide one is at the start of a row. A cluster that joined the
  space or tab before it is wider there. A fenced block with
  `a<TAB>ᤳ𑶓bcdefghijklmnopq` (U+1933 U+11D93) gives a row of 5 cells at
  width 4, and of 4 at width 3; widths 5 to 13 were right.

## Acceptance criteria

- [ ] A property: no row of a wrapped code block is wider than its width,
      except one that holds a single grapheme that is, with and without
      line numbers, over tabs, marks and wide characters.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). After
  table-cell-width-per-run: use its way of measuring.
* **Points:** 2. **Model:** sonnet.

## Test writer's notes (2026-12-22)

* `crates/pathlamp-layout/tests/code_wrap_width.rs`, both red on current
  code, measured per style run with `line_width` as the paragraph tests do.
  A row is allowed to be wider only if its drawn text is one grapheme.
* `a_cluster_that_joined_a_tab_does_not_widen_its_row`: the story's
  `a<TAB>ᤳ𑶓bcdefghijklmnopq`, widths 1 to 14, with and without numbers.
  Reproduces: unframed row `ᤳ𑶓bc` is 4 at width 3 and `ᤳ𑶓bcd` 5 at 4;
  numbered (framed) the same rows are 1 wider at widths 9 and 10 (the
  code room is the width less frame and gutter). Other widths hold.
* `no_code_row_is_wider_than_its_width` (property, default cases): code
  from `[a-d space TAB U+301 U+1933 U+11D93 U+4E2D]`, width 1 to 16,
  numbers on or off. Minimal cases found: `中<TAB>𑶓𑶓 ` at width 2
  (row `𑶓𑶓 ` is 3), and `aa<TAB>ᤳᤳ` numbered at width 8. A
  `.proptest-regressions` file is committed beside it.

**Orchestrator, 2026-12-22: the test's premise fixed.** A framed row always
holds the borders, numbered or not (framing depends on the width only), so
its drawn text was never "a single grapheme" and a joined cluster wider than
a room of 2 could not be excused. The exception now looks at the row's code
(`code.block` runs, padding spaces left out). Both tests still fail on the
code as it was.
