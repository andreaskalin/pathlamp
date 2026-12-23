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

- [x] That property holds with prepended marks (U+0600) added, and at
      several tab widths.
- [x] A property: every row of a framed block, borders included, has the
      same width, over the same characters in the code and in the label;
      the exception for a single grapheme wider than the room stays.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

* `crates/pathlamp-layout/tests/code_wrap_width.rs` (first criterion): the
  property now has U+0600, tab widths 1 to 8 and both ambiguous widths;
  `a_tab_after_prepended_marks_does_not_widen_its_row` is the story's case
  (a row of 7 at width 6). Minimal random case: code
  `U+0600 space U+0600 U+0600 TAB`, width 2, tab width 7 (unframed, a row
  of 3 spaces).
* The exception there is tightened: a grapheme is at most two cells, so it
  is wider than the room only at width 1. Before, a framed row whose code
  was one short cluster was excused at any width.
* `crates/pathlamp-layout/tests/code_frame_rows.rs` (second criterion):
  all rows of a framed block are equally wide; both ambiguous widths,
  wrapped and scrolled. No framed row is excused, for the reason above.
  Fixed cases: the story's label (top border 7, the rest 8) and its code
  (rows 6, 5, 7, 6). Minimal random case: language `U+11D93 U+09CB`,
  empty code, width 6 (top border 5).
* Both files passed 200 000 random cases against a throwaway fix outside
  the worktree, so no failure from another cause was seen and no generator
  is narrowed.

## As built (2026-12-23)

* All in `crates/pathlamp-layout/src/code.rs`. `wrap` splits a tab by its
  spaces, its width at the start of a row, not by the cells it added where
  it was collected.
* `padding` gives the padding on the right of a code row and after the
  label: a space a cell, and one more where the first joins a prepended
  mark and adds nothing. Only the seam is looked at, once a row.
* `label_run` cuts and counts the label as drawn, after its leading space.
* `added` and the work per cell are untouched. A 2 MiB fence of
  55-character lines, release, medians of three runs of nine layouts each:
  376 to 383 ms before, 373 to 385 ms after.
* Left as it was: a scrolled frame grows to the longest line measured
  without the padding space before it, so where that line starts with two
  spacing marks the frame is a cell wider than it needs. Its rows are
  equally wide.

**Verified (orchestrator, 2026-12-23):** `xtask red` 5 of 5; `xtask ci
--affected` 512 of 512 test binaries. The diff was read by the
orchestrator; no separate review (one file of pure layout).
