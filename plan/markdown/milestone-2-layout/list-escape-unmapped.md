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

* **As built (2026-10-10; split roles):** the fault was in
  `codeless-markdown`, not in layout. comrak's start column after a
  tab that a list indent consumed is not a byte column (and is not
  consistent between inputs), so a text span started one byte late
  and layout put a two-byte text on a one-byte range. A plain text
  span is now the occurrence of its text in its own line nearest to
  comrak's start (`Ctx::anchor_literal` in `inlines.rs`), bounded by
  the previous sibling's end and the parent's end; a span longer
  than its text (a decoded entity) keeps comrak's range. One given
  assertion was wrong (it asked a list marker's cells for a source)
  and was removed by the orchestrator. **Not covered:** emphasis,
  links and the texts after them on such a line (markdown 1,
  tab-shift-spans), and a lone `>` on a lazy quote line (markdown 1,
  lazy-quote-empty-span).

## Acceptance criteria

- [x] The failing input is a committed regression test, a named unit
      test with the input and the width, and the seed is in
      `tests/props.proptest-regressions`.
- [x] Every cell of that layout maps into the source, and maps back
      to a cell on its own line; every source offset maps to a cell.
- [x] `paragraphs_lay_out_exactly` and the other layout properties
      pass with `PROPTEST_CASES=5000`.

## Execution notes

* **Crates:** codeless-layout, or codeless-markdown if the range is
  wrong at the source.
* **Commands:** none.
* **Depends on:** layout-core, wrapping, lists.
* **Model:** sonnet (split roles: one agent for the red test, one to
  implement).
