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

- [ ] The two cases above are fixed examples in the test, and pass.
- [ ] The oracle's `code.rs` wraps as `src/code.rs` does; no change to
      `src/`.

## Execution notes

* **Crates:** pathlamp-layout, tests only (`cargo xtask red --allow-none`).
  Last of the code stories: after code-prepended-marks and
  code-wrap-cell-cost.
* **Points:** 1. **Model:** sonnet.
