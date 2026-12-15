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

- [x] `xtask red` runs only the test binaries (and doc tests) of the
      crates a red commit changes; a red commit that changes only
      `xtask` runs xtask's.
- [x] A red commit whose failing test is in an untouched crate is
      reported as not red (its tests pass in the crates it touched).
- [x] The time of `xtask red` on a two-commit branch is written in
      "As built", before and after.

## Execution notes

* **Crates:** xtask.
* **Points:** 2.
* **Model:** sonnet.

## As built

* `xtask red` still builds the whole workspace at each red commit (it
  must compile). It then maps `git diff-tree -r --root <sha>` to
  packages through `cargo metadata --no-deps` of the checked-out commit
  (longest package directory that holds the file; root packages work
  too) and runs only those packages' test executables
  (`runner::test_workspace` got an `only` filter) and, for the touched
  packages with a library, `cargo test --doc -p <crate>...`. A package
  with only a binary has no doc step (`cargo test --doc -p` fails on
  it); when none has a library the doc step is skipped. A commit that
  changes only `xtask/` runs xtask's tests, one that changes only a
  crate's `tests/` runs that crate.
* A commit that changes no crate fails with "changes no crate, so no
  test can fail: this is not a red step", before building. The "tests
  pass" verdict now names the crates whose tests passed.
* Tests: unit tests of the mapping in `xtask/src/red.rs`, integration
  tests in `xtask/tests/red.rs` on a throwaway three-crate workspace
  (an untouched crate's failure does not count, tests-only change,
  binary-only crate, no crate changed).
* Time of `xtask red d15222eb^1..d15222eb^2` (the two red commits of
  long-line-non-ascii-cost, both in `pathlamp-layout` and
  `pathlamp-text`), niced on CPUs 0-7,10-31, with a mutants run loading
  the machine: **before 558 s, after 184 s**. The before run built the
  workspace cold in this worktree and the after run reused those
  builds, so part of the difference is cache; the tests run went from
  every executable and doc test (678 binaries) to those of two crates.
