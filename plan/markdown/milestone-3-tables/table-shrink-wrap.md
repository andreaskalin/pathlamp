# Shrink and wrap

As a reader
I want a table wider than the screen to shrink its columns
proportionally and wrap cell text, down to a floor per column
so that a table too wide to fit still shows every cell's full text.

## Refinement

* Cascade stage 2: when natural widths do not fit, shrink columns
  proportionally to their natural widths and wrap each cell's
  content within its shrunk column, reusing the `wrapping` story's
  greedy word wrap per cell.
* Column floor: about 8 cells, or the longest unbreakable token in
  that column if longer, capped — per the milestone's design notes.
  Study termimad's `TblFit` (MIT) as the reference for the
  proportional-shrink shape; this is a study, not a port, so no
  attribution comment is needed here.
* Regression case to guard against (glow issue 941): a column with a
  short natural width next to a column holding one very long
  unbreakable token must not collapse below its own floor just
  because of that sibling — each column's floor is enforced
  independently.
* A table's row height grows as cells wrap. This story does not
  decide when growth is "too tall" to keep wrapping — that threshold
  is what triggers cascade stage 3, in the `table-scroll` story.
* Never discard cell text: every character of a cell's content
  remains present in its wrapped lines, down to the floor.

## Acceptance criteria

- [x] A table wider than the layout width, but still able to meet
      every column's floor, shrinks columns proportionally to their
      natural widths and wraps cell content.
- [x] Property test: for any generated table and any width at or
      above the table's minimum floor-respecting width, no cell text
      is lost (every character appears in some wrapped line of its
      cell) and no rendered line exceeds the given width.
- [x] A short column next to a column with one very long unbreakable
      token does not collapse below its floor (regression test for
      the glow #941 failure shape).
- [x] A column's floor equals the longest unbreakable token in that
      column when that token is longer than 8 cells, capped as
      specified in the milestone design notes.

## Execution notes

* **Crates:** codeless-layout.
* **Commands:** none.
* **Depends on:** table-natural.
* **Model:** opus.
