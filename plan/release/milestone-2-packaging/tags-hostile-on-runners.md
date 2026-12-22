# The hostile tags test holds on a slow CI runner

As a developer
I want the test of a thousand almost matching tags patterns to pass on the
hosted runners
so that a slow machine is not a red job.

## Refinement

* **Found 2026-12-21** in GitHub run 50794239471 on `main`, job
  `linux-no-tree-sitter`, debug:
  `crates/pathlamp-index/tests/tags_hostile.rs`
  `a_thousand_long_almost_matching_patterns_do_not_stall_a_lookup` did not
  finish within its 20 s timeout. It searched a 2 MiB file for 1000 patterns
  of 10 000 bytes each. It passed in the other jobs, and on 2026-12-22.
* tags-pattern-bounded made each pattern's match bounded in time; the test
  guards against a stall, not a speed. Measure how long the lookup takes
  locally, in debug and release, and how close the runners come to 20 s.
* Same shape as long-line-budgets-on-runners: find what the lookup spends
  its time on, then make it cheaper or set the bound from the measurements,
  with the reason in the test's comment. Not a bound raised blindly.

## Acceptance criteria

- [ ] What the lookup spends its time on is recorded here, and either the
      lookup is cheaper or the bound says why it is what it is.
- [ ] The test passes five CI runs in a row in every job.

## Execution notes

* **Crates:** pathlamp-index (tests, maybe the tags lookup).
* **Points:** 2. **Model:** sonnet.
