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

- [ ] A unit test with the minimal input above and one with a single
      U+0600 before a tab at tab widths 1, 4 and 8 (red first); the
      regression seed is committed.
- [ ] The property passes 20 000 cases locally
      (`PROPTEST_CASES=20000`).

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
