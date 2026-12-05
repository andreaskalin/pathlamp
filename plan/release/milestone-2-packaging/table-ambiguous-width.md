# A table's borders measured as the rest of the line

As a reader with ambiguous-width characters set to wide
I want a table's columns to line up
so that the cursor and the mouse land where the text is.

## Refinement

* **Found 2026-12-05** (Antigravity review, checked): `Row::text` in
  `crates/codeless-layout/src/table.rs` measures the borders it adds
  (`│`, `─`, `┼`, East Asian Ambiguous) with
  `codeless_text::width_of(text, Default::default())`, not the
  builder's `WidthOptions`; with `ambiguous_wide` true the units it
  records disagree with the line's measured width.
* `Row` gets the builder's width options and measures with them.
* **Split roles:** yes (layout's source mapping). **Points:** 1.
  **Model:** sonnet for both.

## Acceptance criteria

- [ ] With `ambiguous_wide` true, a laid-out table's units cover each
      line exactly as `line_width` measures it (a property test over
      tables of random cells, which fails today).
- [ ] With it false, nothing changes (existing table tests pass).

## Execution notes

* **Files:** `crates/codeless-layout/src/table.rs`, tests.
