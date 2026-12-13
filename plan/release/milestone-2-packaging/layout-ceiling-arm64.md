# Laying out a 5 MB line stays under its ceiling on arm64

As a maintainer
I want the layout's time ceilings to hold on every runner the project
tests on
so that the arm64 job fails only on a real slowdown.

## Refinement

* **Found 2026-12-13** by github-move's first GitHub run (job
  `linux-arm64`, `ubuntu-24.04-arm`, a debug build):
  `crates/pathlamp-layout/tests/map_compact.rs`'s
  `a_document_of_one_5_mb_line_has_no_unit_per_grapheme` took 25.0 s
  against `CEILING` of 20 s (line 577). Measure first: the same test's
  time here (x86_64, debug and release), on the runner, and what the
  ceiling guards (the story that set it, in the code layout track).
  Then choose: the layout is slow on arm64 (a bug: fix it), or the
  ceiling is too tight for a debug build on a smaller runner (set it
  from a measured margin, as the other budget tests do).
* Budget tests must still be red in `cargo xtask red` (debug builds).

## Acceptance criteria

- [ ] The `linux-arm64` job passes this test, with the reason for the
      chosen fix and the measurements in "As built".

## Execution notes

* **Crates:** pathlamp-layout.
* **Depends on:** none.
* **Points:** 2.
* **Model:** sonnet.
