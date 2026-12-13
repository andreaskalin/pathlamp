# A key typed into `/` stays within its budget on CI runners

As a maintainer
I want the search keystroke budget test to fail only on a real slowdown
so that the Linux jobs on GitHub pass on every push.

## Refinement

* **Found 2026-12-13**, the second failure of this test (the first:
  load average 22 in layout-ceiling-arm64's first `cargo xtask ci`,
  release 2's notes, "Known, not yet a story"): GitHub run 49095530321,
  jobs `linux-glibc` (477.9 ms) and `linux-musl` (577.7 ms) failed
  `crates/pathlamp-tui/tests/search_keystroke_budget.rs`'s
  `a_key_typed_into_the_search_prompt_of_a_large_document_stays_within_the_budget`
  against its debug budget of 400 ms (release 50 ms). `linux-arm64`,
  a native job on a slower machine, passed the same commit. The story
  that set the budget (search-keystroke-cost) measured 60-106 ms debug
  here, 1-13 ms release.
* **Measure first**: the per-key times the test prints, on the runner
  (the job's log) and here (debug and release, quiet and under the load
  of a parallel `cargo test`). Find why the container jobs on
  `ubuntu-latest` are 5x slower than here while arm64 passes: other
  test binaries running at the same time in the same job, the container,
  a slower path in a cold cache. Then choose: a real cost on the main
  loop (fix it; it touches the main loop, so stop and report for split
  roles), or a budget measured on the wrong conditions (isolate the
  measurement, for example run the budget test alone or take the best
  of several keys, or set the debug budget from runner measurements
  with a margin while it still catches the regression it guards: 1.3 s
  per key before search-keystroke-cost).
* `cargo xtask red` runs debug builds: a budget test must still fail on
  the regression it guards.

## Acceptance criteria

- [ ] The test passes in the `linux-glibc` and `linux-musl` jobs, and
      still fails on the cost search-keystroke-cost removed (argued
      from measurements in "As built", or shown by an experiment that
      is reverted).
- [ ] The measurements and the reason for the chosen fix are in "As
      built".

## Execution notes

* **Crates:** pathlamp-tui (`tests/`), maybe xtask.
* **Depends on:** none.
* **Points:** 2.
* **Split roles:** only if the fix changes the main loop's code.
* **Model:** sonnet.
