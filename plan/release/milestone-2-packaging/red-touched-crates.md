# The red check runs only the tests a red commit can fail

As the orchestrator
I want `cargo xtask red` to run only the tests of the crates a red
commit touches
so that checking a red step takes a minute or two, not the whole suite.

## Refinement

* **Found 2026-12-15** measuring where the time goes
  (`docs/execution-guide.md`, "Pacing"; Andreas asked, all seven
  proposals adopted): `xtask red` checks out each red commit, builds the
  workspace without incremental compilation and runs every test binary
  (678). Median 7 minutes a red commit, one in ten 30 minutes or more;
  about 80 hours over the measured days.
* A red commit only has to compile and have failing tests. Its new
  tests are in the crates it touches. The build of the whole workspace
  stays (it must compile), but the tests run are those of the touched
  crates (`crates/<crate>/` paths in `git diff <sha>^ <sha>`), with the
  `pathlamp` binary's tests when that crate is touched.
* **Adjust before dispatch** against `xtask/src/red.rs` and
  `xtask/src/runner.rs` (`test_workspace`).

## Acceptance criteria

- [ ] `xtask red` runs only the test binaries (and doc tests) of the
      crates a red commit changes; a red commit that changes only
      `xtask` runs xtask's.
- [ ] A red commit whose failing test is in an untouched crate is
      reported as not red (its tests pass in the crates it touched).
- [ ] The time of `xtask red` on a two-commit branch is written in
      "As built", before and after.

## Execution notes

* **Crates:** xtask.
* **Points:** 2.
* **Model:** sonnet.
