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

- [x] A test fails on a layout that is quadratic in one line's length
      and passes on a linear one, on this machine, in a debug build
      (`red:` commit), without a wall-clock limit that depends on the
      machine (for example a ratio of times at two lengths, or a count
      of the work done).
- [x] A property test: the positions of the wrapped rows of long lines
      with `\n`, `\r\n` and lone `\r` endings, wide and combining
      characters, equal what the store's `offset_to_pos` gives.
- [x] The `linux-arm64` job passes `map_compact.rs`; the measurements
      are in "As built".

## As built

Neither of the two options in the refinement: the layout was slow on
every machine, not only on arm64, and the ceiling was not what was
wrong. The one-line 5 MB layout was quadratic in the line's length.

* **Measured here** (x86_64, a few runs each, `nice -n 15 taskset -c
  0-7,10-31`; the machine was not idle, load average 3 to 12 from a
  sibling worktree's build): the test's layout took 9.5 s in a debug
  build and 7.5 to 8.4 s in a release build (a release build was barely
  faster, which pointed at an algorithm, not at unoptimised code). In a
  release build it took 0.18 s at 625 KB, 0.58 s at 1.25 MB, 2.0 s at
  2.5 MB and 8.1 s at 5 MB: four times for each doubling, quadratic.
  The 50 000-line test took 1.5 s debug, 0.2 s release, and was fine.
* **The runner** (job `linux-arm64`, debug): 25.0 s, 2.6 times this
  machine's 9.5 s. The log of the passing steps does not show the test's
  own time.
* **Cause:** `Builder::range` (crates/pathlamp-layout/src/builder.rs)
  turned the start and end offset of every physical line into a
  position with `TextStore::offset_to_pos`, which counts the characters
  from the start of the source line. On one 5 MB source line that is
  two scans of up to 5 MB for each of about 50 000 wrapped rows.
* **Fix:** the builder remembers the last position it resolved and
  counts only the characters between it and the next offset, as long as
  no line break (`\n` or `\r`, the store's line endings) lies between;
  otherwise it asks the store as before. The work is linear in the line.
  The existing oracle property tests (`map_compact.rs`) cover that the
  positions are unchanged.
* **After the fix:** 5 MB in one line takes 0.6 s in a release build and
  2.8 s in a debug build (3 runs, 2.80 to 2.90 s), the 50 000-line test
  is unchanged. Scaled by the runner's factor of 2.6, the runner's debug
  time is about 7.4 s.
* **The ceiling stays 20 s.** On the runner it is 2.7 times the expected
  time, enough for a slower or busier runner, and the regression it
  guards still fails it: the quadratic code took 25 s there, and a
  layout that is quadratic in the line's length must pass 20 s on a
  runner within a doubling of the length. Lowering it to the 10 s range
  would leave less than 1.4 times margin on a runner and would not have
  caught the quadratic on this machine (9.5 s) either, so the
  measurement does not support a tighter constant.
* The change is a behaviour-preserving performance fix: no new red
  commit; the guard that went red on arm64 is the test already there.
* **Split roles, after the fact (2026-12-13).** The fix above came
  first, without a red test (9.5 s here is under the ceiling). It was
  set aside; a second agent, without seeing it, wrote
  `crates/pathlamp-layout/tests/long_line_linear.rs`:
  `laying_out_one_long_line_takes_linear_time` (one line at 300 KB and
  1.2 MB, width 20, best of 2-3 runs, asserts the time ratio is below
  6: linear gives 4, the quadratic code about 9; red at 9.2x in a debug
  build, checked by the orchestrator) and the property
  `wrapped_rows_have_the_positions_the_store_gives` (widths 1-39, CJK,
  combining marks, `\n`, `\r\n`, lone `\r`, rows ending on the wrap
  boundary; every row's start and end equal `offset_to_pos`; it passed
  before the fix too, since the old code called `offset_to_pos`
  itself, and guards the fix's own counting). The fix was then applied
  unchanged on top.

## Execution notes

* **Crates:** pathlamp-layout.
* **Depends on:** none.
* **Points:** 3.
* **Split roles:** yes (re-planned 2026-12-13).
* **Model:** sonnet.
