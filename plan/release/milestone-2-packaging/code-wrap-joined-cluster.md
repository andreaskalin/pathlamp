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
