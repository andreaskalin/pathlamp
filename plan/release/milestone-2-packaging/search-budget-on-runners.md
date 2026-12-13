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

## As built

Measured 2026-12-13, the test alone (as `cargo xtask ci` runs it: test
binaries one after another, so nothing else ran at the same moment; the
runner log shows the previous binary finished before it started).

| where | build | keys l, i, n, e, z (ms) |
|---|---|---|
| runner linux-glibc | debug | 477, 153, 196, 238, 206 |
| runner linux-musl | debug | 577, 197, 165, 185, 142 |
| here, quiet | debug | 149, 63, 83, 99, 86 |
| here, 22 busy loops added (load 25) | debug | 148, 63, 83, 99, 86 |
| here, quiet | release | 23, 3, 3, 3, 2 |

Cause: not load and not another test binary. The runner is 2-4 times
slower than this machine on the same code (the first key 3.2 times, the
rest 2-3 times), and the first key, which matches every line, is the
slowest everywhere. Load here changed nothing (the pinned, niced run
has cores to spare). The old bound, the slowest key under 400 ms,
left 1.5x over the development machine's first key and none over the
runner's.

Fix, in the test only (no program code, no main loop change): the 400 ms
(release 50 ms) bound now holds for the median key (runner 185-196 ms,
2x margin); the slowest key gets twice that, 800 ms (runner 477-577 ms).
It still fails on the regression it guards: before search-keystroke-cost
a key took 1.3 s in a debug build here, so every key, the median
included, was over 800 ms (and 3 s or more on a runner). No `red:`
commit: no behaviour changed.
