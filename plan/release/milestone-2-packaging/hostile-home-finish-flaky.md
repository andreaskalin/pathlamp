# The test homes' clean-up test does not race other tests

As a maintainer
I want `finish_removes_the_homes_this_process_made` to pass whatever
runs beside it
so that `cargo xtask ci` does not fail at random.

## Refinement

* **Found 2026-12-05** verifying tui 12 pane-rows: in one full `cargo
  xtask ci` (three other builds and a stress run on the machine) the
  xtask test `hostile_home::tests::finish_removes_the_homes_this_process_made`
  (`xtask/src/hostile_home.rs` ~line 217) failed: the scratch directory
  still existed after `finish()`. Alone it passed 20 of 20, the whole
  xtask suite 10 of 10, and the full ci rerun passed.
* Likely cause, to confirm first: another test in the same process
  calls `apply` (which makes a home in the same per-process scratch)
  without holding `TURN`, between `finish()` and the assertion; or
  `finish()` races a home being made. Find it by running the xtask
  tests in a loop under load (`stress`-style, pinned to one CPU), then
  make every test that makes a home hold `TURN`, or give the test a
  scratch of its own.
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [ ] The cause is named in the story's "As built", with the run that
      showed it.
- [ ] The xtask tests pass 50 runs in a loop pinned to one CPU.

## Execution notes

* **Files:** `xtask/src/hostile_home.rs` (tests), perhaps the tests
  that call `apply`.
