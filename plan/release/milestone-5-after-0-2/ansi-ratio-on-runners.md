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

- [x] The two timing tests of `ansi_review.rs` run alone and measure the fastest of several; a
      quadratic parser still fails them (tried with one).
- [x] The tests that compare a short run with a long one measure them in turns (`cells_budget.rs`, `multiline_link_budget.rs` and
      those like it).
- [x] The other timing tests of the workspace that do not run alone are listed here, and mended.

## Execution notes

* **Crates:** pathlamp-source (tests), others as found. **Split roles:** none.
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-26)

* `test-support/in_turns.rs`: what a bound compares is measured in turns and the fastest of each counts,
  up to 15 rounds or 30 seconds. `test-support/thread_time.rs`: the CPU time of the thread, from
  `/proc`, where the work is all on one thread; wall time on macOS and Windows. A test takes them in
  with `#[path]`: no crate and no dependency. No bound was loosened. `docs/execution-guide.md`, "Budgets".
* Turns alone were not enough: under a steady load a long run is never whole in one slice of the CPU.
* Mended: all ratio tests; 14 more in 11 files that did not run alone (`open.rs`, `searcher.rs`, `spawn.rs`,
  `ctl.rs`, `clip_policy.rs`, `clipboard_spawn.rs`, `spawn_start.rs`, `user_commands.rs`, `stdin_idle_producer.rs`,
  `stdin_read_on_loop.rs`, `search_shown_cost.rs`); three ceilings in pathlamp-tui. `ansi_review` and
  `search_shown_cost` run alone now.
* **Left:** ceilings of seconds where milliseconds are normal; and tests that run alone and measure once,
  of which `files_budget` (16 ms) is the tightest, then `search_budget`, `implicit_links_budget`,
  `linked_document_budget`, `search_keystroke_budget`. If one fails on a busy machine, mend it so.
* Not tried on macOS and Windows: the daily CI will tell.

**Verified** 2026-12-26 by the orchestrator: no behaviour, `xtask red --allow-none`; slow code put in on
purpose failed 16 of them; 23 changed programs held at loads of 33 to 115, where the old ones failed
twice; the full `ci` at `80b273bc`, at the first try.
