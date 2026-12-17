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

- [ ] A property: for styled lines, the sum of item widths per row
      equals the width the renderer draws (per-run `width_of`), red
      first on the example above.
- [ ] `the_items_of_every_row_add_up_to_the_row_drawn` passes on the
      wrapped-row seed, and both properties pass 20 000 cases.

## Execution notes

* **Crates:** pathlamp-layout (maybe pathlamp-tui). **Split roles**
  (P100).
* **Points:** 4. **Model:** sonnet (writer), sonnet (implementer).
