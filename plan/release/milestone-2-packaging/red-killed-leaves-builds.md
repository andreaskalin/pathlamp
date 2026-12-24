# A red check that was killed leaves no wrong builds

As the orchestrator
I want `cargo xtask red` to leave nothing that a later test run takes for its own
so that a test result is always about the code in the worktree.

## Refinement

* **Found 2026-12-24** by the implementer of typed-place-after-resize.
  `xtask red` checks a commit out in `target/xtask-red` and builds into the
  workspace's own target directory. When the run is killed the checkout stays, so
  the files the builds were made from are still there: cargo takes the crates of
  the old commit for fresh, and an edit in the worktree is not built. Tests that
  should pass failed; the reverse can happen too.
* A run that ends by itself removes the checkout, and cargo then builds again:
  the logs of the two merges of 2026-12-24 show it.
* The next `xtask red` clears a leftover checkout, `ci` and a plain `cargo test`
  do not. Until this is done: after a killed run, `git worktree remove --force
  target/xtask-red` before anything else.
* Directions: a target directory of its own for the crates of the workspace (it
  costs disk: up to 40 GB); or `ci` and `test` clear a leftover or refuse to run;
  or the checkout is removed on SIGTERM and SIGINT as well (SIGKILL is left).

* **Also (2026-12-24):** each test program that `xtask red` or a plain
  `cargo test` runs gets a home of its own (`xtask/src/hostile_home.rs`) that is
  removed a day later: 5,162 were in the temp directory, some 450 for each red
  commit. A test that indexes the temp directory was then too slow once
  (`a_name_looked_up_in_a_generated_document_indexes_only_the_temp_directory`).
  `ci` has a private temp directory that it removes; `red` should too.

## Acceptance criteria

- [x] After a red check killed with SIGKILL, `cargo xtask ci` tests the code of
      the worktree, or says what to do and stops.
- [x] The execution guide says what a killed run needs (it says "nothing" now).

## Execution notes

* **Crates:** xtask. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.

## Test writer's notes (2026-12-24)

* Tests are at the end of `xtask/tests/red.rs`, on a workspace of two
  crates that builds into `target`, as the real one does. Seven are red;
  one guard passes (a run that ends by itself).
* **The fault is there today, both ways.** A real `red` run is killed
  with SIGKILL while its test sleeps (a marker file says when). After a
  change to the library in the worktree, `xtask test` still runs the old
  value: right code fails, and wrong code passes.
* The hostile homes of a `red` run that ends by itself are removed
  already. What stays in the temp directory is what its tests leave
  there; that is what the test shows. A killed run's homes are not tested.
* Tried with a throwaway change that only removes the checkout (not
  committed): all tests passed, so cargo builds again once the files are
  gone. The tests do not require a `cargo clean` of the workspace crates.
* "Each step that builds" is tested for `test`, `clippy` and `ci`; not
  for `windows-lint`, `scripts` or `docs`. The live run is tested with
  `ci`.
* The tests set `CARGO_INCREMENTAL=0`, for the `red` run and for the step
  after it; the fault was not tried with incremental builds.

## Implementer's notes (2026-12-24)

* `red::clear_before_build` is called by `ci` (first thing), by the steps
  `clippy`, `windows-lint`, `test`, `no-c`, `scripts` and `docs`, and by
  `stress`. Not by `publish-metadata` (it only reads `cargo metadata`), nor
  by `bench`, `size`, `smoke` and `mux-smoke`, which build too.
* Removing the checkout is enough: tried by hand on a workspace of two
  crates, with `CARGO_INCREMENTAL` 0 and 1, with and without builds made
  before the killed run. With 1 the fault did not show at all: `red` builds
  without incremental compilation, and cargo kept the two apart.
* `red` runs its tests with a `PrivateTemp` that is dropped, never checked.

**Verified (orchestrator, 2026-12-24):** `xtask red`, run with the new tool on itself, passed, 1 of 1, and left nothing in
the temp directory; full `xtask ci` passed. The orchestrator read the diff.
