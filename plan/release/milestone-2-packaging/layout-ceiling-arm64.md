# Laying out one long line takes linear time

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
* **Re-planned 2026-12-13 (orchestrator)** after the first agent
  measured: the layout of one long line is **quadratic** in its length
  on every machine (release: 0.18 s at 625 KB, 0.58 s at 1.25 MB, 2.0 s
  at 2.5 MB, 8.1 s at 5 MB; 9.5 s debug here, under the 20 s ceiling,
  so no test was red here). Cause: `Builder::range`
  (`crates/pathlamp-layout/src/builder.rs`) turns the start and end of
  every wrapped row into a position with `TextStore::offset_to_pos`,
  which counts from the start of the source line. Its fix (counting
  from the last resolved position while no line break lies between)
  touches the layout's source mapping, so **split roles**: a test
  writer adds failing tests on a branch from `main` without the fix,
  the orchestrator checks them red, then the fix (kept on
  `layout-fix-impl`) goes on top without editing them. The ceiling
  stays 20 s. Points 3 (2 before).

## Acceptance criteria

- [ ] A test fails on a layout that is quadratic in one line's length
      and passes on a linear one, on this machine, in a debug build
      (`red:` commit), without a wall-clock limit that depends on the
      machine (for example a ratio of times at two lengths, or a count
      of the work done).
- [ ] A property test: the positions of the wrapped rows of long lines
      with `\n`, `\r\n` and lone `\r` endings, wide and combining
      characters, equal what the store's `offset_to_pos` gives.
- [ ] The `linux-arm64` job passes `map_compact.rs`; the measurements
      are in "As built".

## Execution notes

* **Crates:** pathlamp-layout.
* **Depends on:** none.
* **Points:** 3.
* **Split roles:** yes (re-planned 2026-12-13).
* **Model:** sonnet.
