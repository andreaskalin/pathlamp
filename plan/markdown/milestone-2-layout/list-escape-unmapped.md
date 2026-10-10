# A control character in a nested list item maps to its source

As a reader
I want every cell the layout draws to point back at its source
so that selection, links and the mouse work on any text, a file with
stray control characters included.

## Refinement

* Bug found by the property test `paragraphs_lay_out_exactly`
  (2026-10-10, random; seen during a CI run of an unrelated branch):
  the markdown `" * * é\n\t\u{1b}*"` at width 1. The assertion at
  `crates/codeless-layout/tests/props.rs:389` fails with left 1,
  right 2: the cell an offset maps back to is on another line than
  the cell it was read from, so `to_cell(to_source(cell))` does not
  land on the same line.
* Proptest seed:
  `cc 6e9faddccf886f18ac06ba13b74879b6aff3fcc9d48a7e47f61fce1ccd192bc8
  # shrinks to md = " * * é\n\t\u{1b}*", w = 1, mask = [false]`.
* The input has a nested list, a tab-indented continuation line, an
  escape character (drawn as a replacement) and a width of one
  column. Find which of these matters: the same input with the
  escape replaced by a letter, with spaces for the tab, and at width
  2 says where the fault is. It may be in layout (wrapping at width
  1 inside two list prefixes, the same area as `unmapped-mark`), or
  in the source range the parser gives the continuation line (the
  same area as markdown 1's `html-block-overlap`: columns after a
  tab).
* Touches layout's source mapping: split roles (execution guide).

## Acceptance criteria

- [ ] The failing input is a committed regression test, a named unit
      test with the input and the width, and the seed is in
      `tests/props.proptest-regressions`.
- [ ] Every cell of that layout maps into the source, and maps back
      to a cell on its own line; every source offset maps to a cell.
- [ ] `paragraphs_lay_out_exactly` and the other layout properties
      pass with `PROPTEST_CASES=5000`.

## Execution notes

* **Crates:** codeless-layout, or codeless-markdown if the range is
  wrong at the source.
* **Commands:** none.
* **Depends on:** layout-core, wrapping, lists.
* **Model:** sonnet (split roles: one agent for the red test, one to
  implement).
