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

## Acceptance criteria

- [ ] After a red check killed with SIGKILL, `cargo xtask ci` tests the code of
      the worktree, or says what to do and stops.
- [ ] The execution guide says what a killed run needs (it says "nothing" now).

## Execution notes

* **Crates:** xtask. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.
