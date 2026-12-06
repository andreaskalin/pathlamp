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

## As built

* **Cause (from the code; it did not reproduce).** `finish()` takes
  the list of homes out of `MADE` and then removes them without
  holding any lock. The test helper `args` in `xtask/src/main.rs`
  (used by every `cargo_command` test, which makes a home through
  `apply`) calls `finish()` without holding `TURN`. When it ran
  between the `apply` and the `finish()` of
  `finish_removes_the_homes_this_process_made`, it took that test's
  home off the list and was still inside `remove_dir_all` when the
  test's own `finish()` found the list empty and returned at once;
  the test's `assert!(!scratch.exists())` then saw the directory
  still there. This matches the found failure ("still existed after
  `finish()`", under load). Evidence: the xtask suite ran 50 of 50
  green on one CPU (`taskset -c 3`) before the change, so the race
  is a rare window, not reproducible on demand; the cause is named
  from the code path.
* **Fix (test only).** `TURN` moved out of the test module to
  `pub(crate)` under `cfg(test)`, and `args` in `main.rs` takes it
  around its `finish()`. Now no `finish()` runs while a
  `hostile_home` test holds its home. No production change, so there
  is no `red:` commit; use `cargo xtask red --allow-none`.
* **The `xtask red` report (keys-doc-backtick, red commit
  `7c00a7ff`).** Checked, not an environment overlap: a home's
  directory is `<temp_dir>/codeless-hostile-home-<pid>-<n>`, and the
  child `cargo test` run by `red` has its own pid and the unchanged
  `TMPDIR`, so the parent's `finish()` and homes never touch the
  child's. Five xtask runs with `HOME` and the `XDG_*` variables
  pointing elsewhere passed 5 of 5. The most likely reading is the
  same in-process race: that branch is based on a `main` without this
  fix, and `red` runs the whole workspace suite under load. If it
  fails again after this is merged, the cause is something else.
