# The compact map's oracle wraps code as the layout does

As a developer
I want the oracle of `map_compact` to match the layout it is compared with
so that the property fails only when the map is wrong.

## Refinement

* **Found 2026-12-23** by the opus review of 2026-12-22's merges; tests only.
* The oracle (`crates/pathlamp-layout/tests/map_compact/oracle/`) is a copy
  of the layout. map-compact-mark-after-wide brought `builder.rs` and
  `wrap.rs` up to date; `code.rs` kept the old wrap, and
  code-wrap-joined-cluster then changed the real one.
* `agrees_with_oracle` fails for a fence holding U+09CB U+09CB at width 8,
  and for the same code indented. `anything_maps_as_the_oracle` passed
  400,000 random cases, so a random failure in CI is unlikely.

## Acceptance criteria

- [x] The two cases above are fixed examples in the test, and pass.
- [x] The oracle's `code.rs` wraps as `src/code.rs` does; no change to
      `src/`.

## Execution notes

* **Crates:** pathlamp-layout, tests only (`cargo xtask red --allow-none`).
  Last of the code stories: after code-prepended-marks and
  code-wrap-cell-cost.
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-23)

* **The oracle lacked** (`tests/map_compact/oracle/`): the wrap by widths
  on the row (a tab split by its width at the start of one), padding,
  label and border fill measured as drawn, side borders wider than one
  cell and the Ascii fallback (`code.rs`); a tab measured as its spaces
  joined to what is before it (`builder.rs`). The wrap measures every
  cell joined, without the layout's fast path.
* **Tests:** the two cases above, U+0600 U+0600 TAB at tab width 5 and
  width 6, a label of U+09CB U+09CB, and a property of code blocks at
  widths 1 to 24. All failed on the old oracle and pass. The file passes
  at 100 000 cases a property (the count raised in the file for the run).
  No change to `src/`.
* **Found, a product bug, not fixed:** alignment of rendered text with
  source (`align` in `src/inline.rs`) stops where a mark joins another
  character shown than in the source, and what follows maps to offset 0.
  Seen with U+0600 before a backslash escape (`U+0600 \_bcd`, no space)
  and with U+09CB first on the second line of a code span (the newline is
  shown as a space). The oracle does the same, so the comparison passes;
  the strict round-trip law fails. So the marks are not in the
  `paragraphs` generator; `nasty`, the code and the text generators have
  them. With the marks in `paragraphs` and the law relaxed for the run,
  the comparison passed 100 000 cases.

**Verified (orchestrator, 2026-12-23):** tests only, no red commits. The
marks are in `nasty`, `textish` and the new code generator, not in the
strict `paragraphs`: align-joined-marks. Run in the full suite together
with history-corners-review.
