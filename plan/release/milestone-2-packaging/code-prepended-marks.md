# Code rows, padding and label are measured as drawn after a prepended mark

As a reader of code with unusual marks
I want the frame of a code block to stay straight
so that no cell is cut off and no border moves.

## Refinement

* **Found 2026-12-23** by the opus review of 2026-12-22's merges; older, and
  in the default (narrow) width too.
* **A tab after two prepended marks.** Code `U+0600 U+0600 TAB`, tab width
  5, layout width 6: rows of 6, 5, 7 and 6 cells. The 7: `wrap` in
  `crates/pathlamp-layout/src/code.rs` decides whether to split a tab by
  the width it had where it joined the mark, not its width at the start of
  a row. The 5: the padding on the right joins the last mark.
* **A label that starts with a spacing mark**: a fence whose language is
  U+09CB U+09CB, at width 8, has a top border one cell short.
* The property of code-wrap-joined-cluster (`tests/code_wrap_width.rs`) has
  no prepended mark among its characters.

## Acceptance criteria

- [ ] That property holds with prepended marks (U+0600) added, and at
      several tab widths.
- [ ] A property: every row of a framed block, borders included, has the
      same width, over the same characters in the code and in the label;
      the exception for a single grapheme wider than the room stays.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
