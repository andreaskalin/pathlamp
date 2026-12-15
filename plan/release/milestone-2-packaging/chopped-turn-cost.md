# Turning wrapping off on a very long line stays within the budget

As a reader with a one-line file of several megabytes open
I want turning wrapping off (or scrolling it sideways) to take no
longer than a frame
so that the screen does not freeze on that key, whatever the text.

## Refinement

* **Found 2026-12-15** by long-line-non-ascii-cost, whose stop rule
  fired. Timed quietly (`crates/pathlamp-tui/tests/long_line_budget.rs`,
  100 by 30, one line of 16 MiB, debug / release):
  * text that is not ASCII: 858-862 ms / 110-119 ms (the story's stop
    rule was 500 ms debug);
  * ASCII: 469-479 ms / 58 ms.

  The test's bound is 2 s debug, 400 ms release, chosen so that a CI
  runner 2 to 4 times slower than this machine passes
  (search-budget-on-runners). The non-ASCII turn is the ignored test
  `a_line_of_16_mib_with_text_that_is_not_ascii_turns_wrapping_off_within_the_budget`;
  the ASCII turn runs, with little room on a slow runner.
* **Why** (long-line-non-ascii-cost's "As built"): with wrapping off a
  piece is one row of up to 16 KiB. The window holds the screen's
  pieces and up to `REACH` (64 KiB) on either side, about 30 to 36
  pieces, and lays each out once (`layout_pieces`, from
  `DocView::hold` in `crates/pathlamp-tui/src/window.rs`). A piece
  that is not ASCII goes through the builder's path for graphemes that
  are not printable ASCII (`crates/pathlamp-layout/src/builder.rs`,
  `measure` and `shown`): each such grapheme is measured twice (once
  for `alone`), each with a `format!` and a second segmentation.
* A screen shows at most 100 columns of each chopped row. Laying out
  16 KiB per row to show 100 cells of it is the larger cost for both
  kinds of text.
* **Adjust before dispatch** (a strong model, against the code). Two
  shapes to weigh: make the builder's non-ASCII path cheaper (one
  measure per grapheme, no `format!`), and lay out only the part of a
  chopped row that can be on screen at the current horizontal scroll
  (which touches the layout's source mapping and the `view.hscroll`
  limits). Split if over 8 points.

## Acceptance criteria

- [ ] The ignored test in `long_line_budget.rs` runs (no `#[ignore]`)
      and passes within its bound; the wrap-off turn of both lines is
      timed quietly in both builds and written in "As built", with
      room for a runner 4 times slower.
- [ ] The window-equivalence properties and the layout's piece
      properties still hold.

## Execution notes

* **Depends on:** long-line-non-ascii-cost (merged).
* **Crates:** pathlamp-layout, pathlamp-tui.
* **Points:** 5 (estimate before adjustment).
* **Model:** opus.
