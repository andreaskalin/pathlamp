# The formatting budget on the macOS and arm64 runners

As a developer
I want `format_budget`'s bound to hold on the hosted macOS runner
so that a slower machine is not a red job.

## Refinement

* Found in GitHub run 49739070710 (2026-12-16), job `macos`; sorted in [notes](notes.md), "GitHub run 49739070710".
* `crates/pathlamp-tui/tests/format_budget.rs`
  `the_turns_of_formatting_an_indented_file_of_24_mib…` (line 132):
  437.7 ms to start formatting in debug against the 400 ms bound. The
  turn copies the text for the worker and finds the longest line (code
  6 notes: 107 ms debug here). Measure on the runner (a step printing
  the times); either make the turn cheaper or set the bound from the
  measurement as release 2's search-budget-on-runners did. Not a
  bound raised blindly.
* **Grown 2026-12-17** (2 to 3 pts): GitHub run 49880498835 on `main`,
  after the as-built fix below, passed on macOS (run 1 of 5) but the
  `linux-arm64` job took 619 ms debug at line 132 ("to start
  formatting"). So the turn still costs more than the longest line:
  measure on the arm64 runner which part (the text copy for the
  worker, the job's start) takes the time.

## Acceptance criteria

- [x] The test passes in the `macos` and `linux-arm64` jobs five runs
      in a row, with the reason for the bound in the test's comment.
      Runs so far: 49880498835 (macOS passed, arm64 failed);
      49988679302 (both passed); 50014536856 (both passed); 50023628626 (both passed; arm64's
      start-formatting turn 125 ms in 50019912104).

## Execution notes

* **Crates:** pathlamp-tui (tests or format.rs). **Points:** 3.
  **Model:** sonnet.

## As built (2026-12-16)

* The turn that starts formatting read every line's text to find the
  longest; `TextStore::longest_line_len` reads it off the line index.
  Locally 54 ms to 5 ms debug (6 to 5 ms release) for 24 MiB; the
  bound unchanged. The macOS failure (437.7 ms, line 132) was this
  turn.
* The slowest turn while the job runs is noisy locally (45 to 201 ms
  debug under load) and is asserted against the same bound: watch it
  in the macOS run.
* Merged after the full suite; ticked once the `macos` job passes five
  runs.

## Verified (2026-12-19)

The test passed on both `macos` and `linux-arm64` in five GitHub runs
on `main` after the arm64 failure: 49988679302, 50014536856,
50023628626, 50036947085 (which failed on two other tests) and
50277223886. Slowest turn while the job ran, in the last two: `macos`
140 and 113 ms, `linux-arm64` 58 and 79 ms (bound 400). Ticked.
