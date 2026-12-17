# Graphemes join only within a style run and a row

As a reader of styled text with combining or prepended marks
I want the cursor and highlights to sit where the text is drawn
so that a mark at a style boundary does not shift the rest of the row.

## Refinement

* **Found 2026-12-17** by the day's review of builder-prepend-tab.
  The renderer draws each style run on its own
  (`crates/pathlamp-tui/src/view.rs`, about lines 2093-2112, ratatui
  `set_stringn`), so grapheme clusters never join across runs; the
  builder (`crates/pathlamp-layout/src/builder.rs` `shown`/`measure`,
  about lines 148-167) joins across items of different classes.
  Example: markdown `**\u{600}\u{600}**\tx`, tab width 4: drawn 2 + 2
  cells, the units say 2 + 1, so the cursor, search highlights and
  sideways scroll are one cell off for the rest of the row. The same
  holds for any grapheme joining across a run boundary
  (`**\u{600}**x`); builder-prepend-tab extended it to tabs.
* **Fix:** the builder's join (`last`) is reset at a change of style
  run, so it measures as the renderer draws. Decide in the writer's
  step whether the renderer or the builder is the one to change (the
  terminal joins what it receives in one write only if the runs are
  sent together: read `pathlamp-term`'s output path first).

* **Grown 2026-12-17** (3 to 4 pts) by the test writer: the
  property `the_items_of_every_row_add_up_to_the_row_drawn`
  (builder-prepend-tab, merged today) fails on a wrapped row: text
  `"\u{600}\t😀 "`, tab width 4, narrow, wrap width 3: items sum 3,
  drawn 2 (seed in `proptest-regressions/builder.txt`). A join across
  a wrap break is the same bug as across a run: each row is drawn on
  its own. Suspect the `alone`/`follows` re-measure of a row's first
  item in `wrap_items`/`end`.

## Acceptance criteria

- [x] A property: for styled lines, the sum of item widths per row
      equals the width the renderer draws (per-run `width_of`), red
      first on the example above.
- [x] `the_items_of_every_row_add_up_to_the_row_drawn` passes on the
      wrapped-row seed, and both properties pass 20 000 cases.

## Execution notes

* **Crates:** pathlamp-layout (maybe pathlamp-tui). **Split roles**
  (P100).
* **Points:** 4. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-17)

* `Builder::push_item` clears the join (`open.last`) when the item's
  class, link or style differs from the previous item's, so a grapheme
  joins only inside its style run.
* The soft wrapper (`wrap.rs`) re-measures an item that follows another
  grapheme on its row than the one it was collected after. Two causes,
  both found by the properties: whitespace left out of a row (the
  wrapped-row seed: the emoji joined the mark, not the dropped tab) and a
  cluster that began before the row (a word broken between two marks, so
  the next letter followed a lone mark). `Item` got `measure` (width
  options) and `new_cluster`; the wrapper keeps a `stale` flag and
  measures against the last grapheme of the item's own style run on the
  row. Cost: only rows with a drop or a cluster across the row start.
* `hard_wrap_items` and `chopped_measure` needed no change.
* `a_mark_at_the_end_of_a_run_does_not_join_the_letter_after_it` (the
  writer's) expects (3, 3), but U+0600 is one cell by `width_of` and
  `"\u{600}x"` is 2 either way, so (2, 2) is right and the test never
  tested the fix; it stays red and goes back to the writer.
* The old test `a_grapheme_split_by_markup_is_measured_as_one`
  (`*世*\u{b47}x`) asserted the join across runs; it now uses one run, and
  a new test pins the cross-run case.
* Orchestrator, 2026-12-17: the writer's
  `a_mark_at_the_end_of_a_run_does_not_join_the_letter_after_it`
  had a wrong premise (`\u{600}x` measures 2 joined or not, so it
  expected (3, 3) for a correct (2, 2)). Replaced by
  `a_sign_at_the_start_of_a_run_does_not_join_the_letter_before_it`
  (`世` strong, then `\u{b47}x`; items must add up to the runs drawn),
  checked red on the red commit's code (3 against 4) and green after.
  `xtask red` showed be65a457 red (four tests).
* `ci --affected` passed. Merged.
