# Emphasis and links after a tab list indent have their own bytes

As a reader
I want emphasis, links and the text after them to point at their
source
so that selection, the mouse and hyperlinks hit the right characters.

## Refinement

* Left by markdown 2's `list-escape-unmapped` (2026-10-10). In a
  two-level nested list whose continuation line starts with a tab
  that is the inner item's indent, comrak reports the columns of that
  line shifted by one. That story re-anchors a plain text span by its
  content; spans that are not plain text, and the texts after them on
  the same line, keep the shifted range.
* Examples: in `" * * é\n\tz *z* z"` the emphasis is reported at
  12..15 and is at 11..14; the text ` z` after it is reported at
  15..16, two bytes of text on one byte of source, and is at 14..16.
  In `" * * é\n\tz*z*z*"` the emphasis is at 11..14 (right: 10..13)
  and the last text `z*` at 14..15 (right: 13..15). A text that
  follows a shifted sibling cannot be re-anchored, because the search
  does not look before the previous sibling's end, which is wrong
  too.
* The layout properties can fail on such lines for the same reason
  as before (a text longer than its range); the generator rarely
  makes them.
* A direction, to be checked: the shift is the same for every node
  on the line, so the amount the first re-anchored text moved can be
  applied to the nodes that follow it on that line; a line that
  starts with a non-text span needs its first descendant text as the
  anchor. Verify against comrak's behaviour before building on it:
  its columns after tabs were found inconsistent between inputs.
* Split roles: the red tests include the property "every leaf text
  equals its source slice" without the shapes excluded today.

* **As built (2026-10-10; split roles):** established with about 35
  inputs: on a lazy continuation line that starts with a tab, comrak
  reports every inline node shifted by one and the same number of
  bytes (1, or 2 for `"- é\n  1. b"`), start and end alike. The
  shift of a line is read once from its first node, which starts at
  the first byte after the line's indent (one more for a text that
  starts with an escape), and is taken off every position on that
  line before clamping (`Ctx::line_shifts`, `Ctx::line_shift` in
  `inlines.rs`). No shift is applied when the indent holds no tab,
  on a paragraph's first line, in a table cell, or when the
  difference is not 1 to 3. `anchor_literal` stays as a check.
  **Left:** a line that a multi-line code span runs onto has no line
  break to read a shift from; emphasis or a link after the code span
  on that line keeps comrak's columns. The nesting-depth cap below a
  link (`MAX_SPAN_DEPTH`) has no test.

## Acceptance criteria

- [x] The two examples are named regression tests: each span's range
      holds exactly its source (markers included for emphasis), and
      siblings do not overlap.
- [x] The same with a link, inline code and strong emphasis after
      the tab.
- [x] `tab_literal_props` covers lines with inline markup after a
      tab indent and passes with `PROPTEST_CASES=5000`, as do the
      layout properties.

## Execution notes

* **Crates:** codeless-markdown.
* **Commands:** none.
* **Depends on:** inlines; markdown 2 list-escape-unmapped.
* **Model:** opus (split roles: sonnet for the red tests).
