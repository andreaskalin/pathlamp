# The implicit links budget holds on CI runners

As a developer
I want `implicit_links_budget` to fail only when the turn is slow
so that a busy runner is not a red job.

## Refinement

* **Found 2026-12-17** by GitHub run 49988679302 on `main` (24ca6b63),
  job `linux-glibc`: `crates/pathlamp-tui/tests/implicit_links_budget.rs`
  `the_turn_that_shows_the_implicit_links_of_a_large_document_stays_within_the_budget`
  (line 214): 405 ms for the turn that lays the links out (debug,
  bound 400 ms); the turns before it 5 to 16 ms.
* **Not a regression:** measured locally the same day, today's `main`
  and yesterday's (84a7c492) under the same load: slowest turn 61 to
  146 ms against 85 to 196 ms.
* Same shape as search-budget-on-runners and macos-format-budget: measure
  that turn on the runner (print the times in a CI step), then either
  make the turn cheaper (it relays out 50 000 lines) or set the bound
  from the measurement, with the reason in the test's comment. Not a
  bound raised blindly.

* **Grown 2026-12-17** (2 to 3 pts): CI run 50014536856 passed, but
  its logs hold no timings: libtest hides a passing test's output.
  `cargo xtask ci`'s runner (`xtask/src/runner.rs`) runs the timing
  tests one at a time; it passes them `--show-output`, so every CI log
  carries their measured lines.

## Acceptance criteria

- [x] The runner passes `--show-output` to the timing tests (a test
      of the runner's command, red first).
- [x] The turn's time on the `linux-glibc` and `linux-arm64` runners is
      recorded here; the test passes five CI runs in a row.

## Execution notes

* **Crates:** pathlamp-tui (tests, maybe core). **Points:** 3.
  **Model:** sonnet.

## As built (2026-12-17)

**What the slow turn does** (timed with `Instant` in `reweave`,
`lay_out_keeping` and `keep`, a scratch change that was reverted; `perf`
is not allowed here). It is the turn that collects the detection job
and calls `reweave` (`crates/pathlamp-tui/src/view.rs`). In a debug
build, 61-95 ms in all, in these parts:

| Part | ms (debug) |
|---|---|
| `Session::current_document`: clones the whole document (3.5 MiB text, blocks) to weave the one link in | 15-28 |
| `show_document!`: drops the document it replaces | 6-14 |
| `keep`: measures the one changed block (the 500-line paragraph with the link) again | 19-27 |
| `slide`: lays the window out, the same block again and its neighbour | 18-22 |

Nothing is relaid out for the 50 000 lines; the height pass and the
pieces are kept (`cut_pieces` returns at once). What is left is a copy
of the document, a drop, and two layouts of one 500-line block.

**No change to the program.** Each part is 20-30 % of the turn. Taking
any of them out is more than 2 points and touches core or the window's
contract: not copying the document to weave (a `Cow` over the blocks,
core, the story current-document-cost's ground), reusing the changed
block's measured layout in the window (the layout would have to be
kept between `keep` and `slide`), or dropping the old document off the
loop. Reported, not done.

**The test:** it printed `a turn: N ms` for each turn over 5 ms; it now
also prints `slowest turn: N ms` for each test, so the CI log has it.
The two tests that lay the links out (reader at the top, and at 80 %)
have their own bound, `LAYOUT_BUDGET`: 800 ms in a debug build (2x the
runner's 405 ms) and 100 ms in a release build (4x the local 18-27 ms),
with the reason in a comment. The other two tests keep 400 ms and
50 ms: their turns are 5-16 ms. The bound still fails on the regression
it guards: before implicit-links-relayout-cost the turn took 1.0-1.3 s
in a debug build here and 205-239 ms in a release build.

**Local timings** of the slowest turn, `the_turn_that_shows_the_implicit_links_of_a_large_document...`,
10 runs of the test binary, one test thread, `nice -n 15 taskset`, debug
(the program is unchanged, so before and after are the same code; the
two sets differ by noise):

| | min | median | max |
|---|---|---|---|
| Before | 62 ms | 66 ms | 95 ms |
| After (bound changed only) | 63 ms | 65 ms | 133 ms |

Release, 3 runs: 18, 21, 23 ms (reader at the top), 24-27 ms (at 80 %).

The acceptance criterion (the turn's time on `linux-glibc` and
`linux-arm64` recorded, five CI runs in a row) waits for CI runs.
* Orchestrator, 2026-12-17: `ci --affected` passed (no behaviour:
  `xtask red --allow-none`). Merged; ticked after five CI runs record
  the turn on `linux-glibc` and `linux-arm64`. The turn's cost in
  release (18-27 ms here, over a frame) is the story
  weave-links-within-a-frame.

## As built (2026-12-17), second part

`exe_command` in `xtask/src/runner.rs` adds `--show-output` when
`runs_alone` is true: the `_budget` targets and the `ALONE` list (which
also holds the two docs/pty tests that run alone for another reason, so
their output is shown as well). Ordinary tests get no argument. The
runner already kept a job's stdout and `cargo xtask ci` printed it after
each job (`print!("{}", finished.output)` in `xtask/src/main.rs`), so
nothing else needed changing. Test:
`a_timing_test_is_run_showing_its_output_and_another_is_not`, red first.
The Budgets paragraph of `docs/execution-guide.md` says it.

## Runs (debug, slowest turn of the two layout tests, then the weave turn)

* 50019912104 (main 683debbf, after weave-links-without-copy):
  `linux-glibc` 127 and 100 ms, weave 37 ms; `linux-arm64` 68 and
  108 ms, weave 39 ms (bound 800 ms; 405 ms in run 49988679302 before
  the weave stories). The job failed on `scripting_guide`
  (scripts-wc-macos), not on these. Run 1 of 5.
* 50023628626 (main 4fc96070): `linux-glibc` 43 and 63 ms, weave 23 ms;
  `linux-arm64` 88 and 139 ms, weave 52 ms. Run 2 of 5.
* 50036947085 (main c2c480c2): `linux-glibc` 58 and 99 ms, weave 37 ms;
  `linux-arm64` 38 and 106 ms, weave 38 ms. The run failed on two other
  tests (serve-test-waits-for-bind, unwatch-test-late-event), not on
  these. Run 3 of 5.
* 50277223886 (main c2c480c2, all green): `linux-glibc` 124 and 122 ms,
  weave 74 ms; `linux-arm64` 73 and 136 ms, weave 50 ms. Run 4 of 5.
* 50473976074 (main c2c480c2): `linux-glibc` 59 and 126 ms, weave 60 ms;
  `linux-arm64` 55 and 136 ms, weave 50 ms. The run failed on three other
  tests in `linux-musl` (reload-keeps-screen,
  long-line-budgets-on-runners). Run 5 of 5: ticked 2026-12-19.
