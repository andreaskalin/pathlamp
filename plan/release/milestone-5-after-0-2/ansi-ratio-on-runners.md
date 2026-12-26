# The test of a long ANSI line's cost holds on a busy machine

As the maintainer
I want a test of a ratio of times to fail only when the code is slow
so that a red run means something.

## Refinement

* **Found 2026-12-25** in the full run of 0.2.0's commit (51846962663, `macos-arm64`, the only one
  of 982 groups that failed): `a_line_eight_times_as_long_takes_about_eight_times_as_long`
  (`crates/pathlamp-source/tests/ansi_review.rs`), "8 times the spans took 35.7 times as long
  (11.6 ms, then 414 ms)", bound 20. The code had not changed since 0.1.1, every other machine
  passed, and 20 runs of 20 passed here.
* The test measures each time once, and the runner has it beside other test programs. A timing
  test runs alone (`_budget` in the name, or the list in `xtask/src/runner.rs`), and takes the
  fastest of several.
* **Another, 2026-12-26**, here, in a full `ci` beside other builds: `many_rows_that_start_elsewhere_than_the_header`
  (`crates/pathlamp-markdown/tests/cells_budget.rs`), 601 ms with a bound of 600, the only one of 1,049
  programs; 5 runs of 5 passed right after. Load 43 on 30 CPUs: builds and random walks of four other
  worktrees. It runs alone and takes the fastest of several, but all
  the short ones first and then the long ones: a lull and then a busy stretch looks like slow code.
  A third, the same day and the same way: `many_links_on_one_long_line_of_content`
  (`crates/pathlamp-markdown/tests/multiline_link_budget.rs`), 247 ms with a bound of 230, the only one of
  1,051 programs, load about 45; 5 of 5 passed right after.
  They are to be measured in turns, and the tests with the same helper too.
* Other tests that compare times outside that rule are looked for at the same time.

## Acceptance criteria

- [ ] The two timing tests of `ansi_review.rs` run alone and measure the fastest of several; a
      quadratic parser still fails them (tried with one).
- [ ] The tests that compare a short run with a long one measure them in turns (`cells_budget.rs`, `multiline_link_budget.rs` and
      those like it).
- [ ] The other timing tests of the workspace that do not run alone are listed here, and mended.

## Execution notes

* **Crates:** pathlamp-source (tests), others as found. **Split roles:** none.
* **Points:** 1. **Model:** sonnet.
