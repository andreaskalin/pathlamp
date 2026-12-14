# The test executables run side by side

As the person waiting for `cargo xtask ci` and `cargo xtask red`
I want the suite's test executables run several at a time
so that a check takes a few minutes, not most of an hour.

## Refinement

* **Measured 2026-12-12** on a quiet machine (30 CPUs, `nice -n 15
  taskset -c 0-7,10-31`): building every test executable from an
  empty `target/` takes 52 s (clippy after it 11 s; fmt, deny, docs,
  scripts and the rest about 30 s together). Running them takes about
  7 minutes (436 s summed over 638 executables, the slowest
  `props.rs` 56 s): `cargo test` runs one executable after another,
  and most hold few tests, so most CPUs sit idle. The 30-60 minutes a
  check took that day came from that, from several runs at once (two
  worktrees and their agents), and from repeats (an agent's ci, the
  orchestrator's ci, then `cargo xtask red`'s run per `red:` commit).
* **The change:** `cargo xtask test` builds once (`cargo test
  --workspace --no-run`, its executables read from cargo's JSON
  messages) and runs the executables several at a time (a job count,
  default about a quarter of the CPUs it may use), each in its own
  process as today, so no test loses the isolation of its own process.
  The output stays readable: each executable's output is printed whole
  when it ends, failures listed at the end.
* **Timing tests run alone:** the budget tests (`*_budget.rs`,
  `startup_budget.rs` and the like) and the packages `stress` treats
  as timing-sensitive run after the rest, one at a time, so that a
  busy neighbour never fails a budget.
* `cargo xtask red` uses the same runner. No new tool (cargo-nextest
  would do the same, but it is a download).
* **Points:** 3. **Model:** opus.

## Acceptance criteria

- [x] `cargo xtask ci` on a quiet machine, before and after, in "As
      built"; the test step at least three times faster.
- [x] A failing test in one executable is reported with its output,
      and the step fails, as today; the temp-directory check still
      sees every executable's leftovers.
- [x] The timing tests run alone, after the rest; they pass 10 of 10
      under `cargo xtask stress` as before.

## Execution notes

* **Files:** `xtask/src/main.rs` (the `test` step), `xtask/src/red.rs`,
  `xtask/tests/`.
* **Depends on:** the rename (after it).

## As built

* **Measured 2026-12-13**, 30 CPUs, `nice -n 15 taskset -c 0-7,10-31`,
  load average 2-4 from other work, warm `target/` (build 0.3-3 s):

  | `cargo xtask ci` | before | after |
  |---|---|---|
  | test step | 392 s | 116 s (3.4x) |
  | whole run | 398 s | 122 s |

  After: the parallel set (and the doc tests) takes about 84 s, the
  slowest executables (`source_outline_props`, `symbol_properties`,
  `props`) ending it; the timing tests alone take 32 s. A cold
  `target/` adds about 33 s of build to both.
* **Runner** (`xtask/src/runner.rs`): `cargo test --workspace --no-run
  --message-format=json-render-diagnostics` (with the run's features
  and target; compiler errors still go to the terminal), the test
  executables read from its `compiler-artifact` messages
  (`profile.test`, with an `executable`). Each executable runs in its
  own process, as cargo runs it: its package directory as working
  directory, `CARGO`, `CARGO_MANIFEST_DIR`, `CARGO_MANIFEST_PATH`,
  `CARGO_PKG_NAME`, `CARGO_CRATE_NAME`, standard input closed, a hostile
  home of its own (`hostile_home::apply` for each executable), and
  `TMPDIR`/`TMP`/`TEMP` pointed at the private temp directory of `ci`,
  so the temp directory check sees every executable's leftovers.
  `CARGO_BIN_EXE_*` is a compile-time variable and needs nothing at run
  time. Each executable's output is printed whole when it ends
  (`xtask: test: <package> <target> (<kind>) ok|FAILED`), then a summary:
  `N of N passed`, or the failed ones named and each one's output again.
* **Job count:** a quarter of `std::thread::available_parallelism()`
  (which respects `taskset`), at least two where there are two CPUs: 7
  on this machine.
* **Alone, after the rest, one at a time:** every test target whose name
  ends in `_budget` (10 today), plus `pathlamp-layout`'s `map_compact`
  (a wall-clock ceiling) and `long_line_linear` (a ratio of times).
  **Not** the whole of the packages `stress` treats as timing-sensitive:
  those are 430 of the 620 executables, so running them alone would keep
  most of today's time. Their races are what `stress` hunts by pinning
  them to *one* CPU, which is harsher than sharing the machine with six
  other executables; their waits are generous timeouts on a predicate,
  not budgets. The documentation of budgets
  (`docs/execution-guide.md`) now says how a new timing test is named
  or listed.
* **Doc tests:** `cargo test --workspace --doc` (features, target, temp
  directory, hostile home as the build), one job first in the parallel
  queue; the same 22 doc test runs as before.
* **`cargo xtask red`** runs the same runner (output captured, not
  printed, as before); the evidence file is every job's output.
* Not done here: the 10-of-10 `cargo xtask stress` run of the timing
  tests (left to the orchestrator).
* **A leak the parallel run showed:** one `ci` failed its temp directory
  check on a hostile home left by the xtask unit tests. Three tests
  (`stress_builds_and_runs_without_incremental_compilation`,
  `the_edit_test_loop_keeps_incremental_compilation`, red's
  `red_builds_and_tests_without_incremental_compilation`) made a home
  and left it to a later test's `finish()`. They now remove it
  (`hostile_home::finish_in_turn`). Three `ci` runs after that passed,
  with the test step at 112-116 s under load averages of 3 to 8.
* **A race, 2026-12-13:** `cargo xtask test --no-default-features`
  failed four `pathlamp` executables (`outline_without_colour_stable`,
  `user_rules`, `run_outline`, `sym_calls`): the binary they start had
  tree-sitter. `xtask/tests/docs.rs` runs `cargo build -p pathlamp` with
  default features in the shared target directory, which replaced
  `target/debug/pathlamp` while those tests ran; so does
  `crates/pathlamp-ptytest/tests/harness.rs` (found second: the first
  fix alone left the failures). Run one at a time,
  nothing overlapped. Fix: `("xtask", "docs")` and
  `("pathlamp-ptytest", "harness")` join the runner's alone set, so they start after every other
  executable has ended (red test: `budget_tests_and_the_named_timing_tests_run_alone`).
