# A prepended mark before a tab measures as the builder shows it

As a reader scrolling sideways through a long line
I want the chopped row's width to be the width it is drawn with
so that the scroll limits and the cursor match what is on screen.

## Refinement

* **Found 2026-12-17** by GitHub run 49880498835 on `main` (job
  `linux-arm64`; random cases, so not specific to arm64):
  `crates/pathlamp-layout/src/builder.rs`
  `a_chopped_piece_measures_as_the_builder_shows_it` (line 1126).
  Minimal input: text `"\u{600}\u{600}\t"`, `tab_width: 1`,
  ambiguous narrow, `wrap_lines: false`. `chopped_measure` gives
  `widest: 3`, the oracle (each grapheme shown by `shown` and the row
  measured again) gives `widest: 2`.
* U+0600 (ARABIC NUMBER SIGN) is a prepended concatenation mark: the
  case where the grapheme library and a re-measured row disagree
  (boundary-property-units and chopped-turn-cost's as-built notes cover
  U+0600 before a control). Which side is wrong is the story's first
  question: read `chopped_measure`, `shown` and the oracle before
  changing either. The width the terminal draws is the truth.
* The case also goes into `crates/pathlamp-layout/proptest-regressions/builder.txt`
  (seed `cc 994fc4159d3b216fd0b2c54471ddfe3a47a76cf5d935d6a9ad0b0f8fb5f0e1fd`)
  so the property tries it every run.

## Acceptance criteria

- [x] A unit test with the minimal input above and one with a single
      U+0600 before a tab at tab widths 1, 4 and 8 (red first); the
      regression seed is committed.
- [x] The property passes 20 000 cases locally
      (`PROPTEST_CASES=20000`).

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-17)

* **Fix** (`crates/pathlamp-layout/src/heights.rs`, `chopped_measure`):
  the rule for a stretch with a tab or a sanitised character now
  collects the texts `shown` gives for the stretch's graphemes in one
  reused `String` and returns `width_of` of that row, not the sum of
  the widths `shown` added. A tab after a prepended mark is shown as
  spaces and the first space joins the mark, so the row drawn is
  narrower than the sum. The columns the builder would be at keep
  running ahead of the row measured (`ahead`), so a later tab is
  placed at the column the oracle gives it. No allocation per
  grapheme; one buffer for the whole call, and only stretches with a
  tab or a sanitised character are built. The tab-budget tests
  (`long_line_budget`, `format_budget`) pass.
* **Own test:** `a_tab_after_one_that_joined_a_mark_is_shown_at_the_builders_column`
  (two tabs after a joined mark, tab widths 2, 3, 4, 8) failed with
  the fix removed and passes with it.
* **Builder path, not fixed:** `shown` has the same inconsistency:
  after a prepended mark a tab adds its full width to the column and
  the item, though the row re-measured as text is narrower by the
  joined space. The existing property
  `a_grapheme_is_shown_as_the_join_measures_it` pins a tab as full
  width in its model (`joined`), and the oracle is built from `shown`,
  so changing `shown` breaks that contract and the story's expected
  widths. It is left as it is here; the orchestrator filed it as
  [builder-prepend-tab](builder-prepend-tab.md) (one width rule: the
  row as `width_of` measures it).
* The property passes 20 000 cases (the test fixes its case count at
  2048, so the run raised it to 20 000 temporarily; `PROPTEST_CASES`
  alone has no effect).
* Orchestrator, 2026-12-17: `xtask red` showed 095d1b83 red (the
  minimal-input test and the property on the seed); `ci --affected`
  passed. Merged.
