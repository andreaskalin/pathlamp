# Red commits are checked

As the orchestrator
I want a command that proves each `red:` commit on a story branch had
failing tests
so that the red step of TDD is verified, not taken on a subagent's word.

## Refinement

* Subagents were told to use TDD, and often skipped the red step
  (handoff, phase 1 and phase 3). From now on every story branch
  carries, for each acceptance criterion or group of them, a commit
  whose subject starts with `red:`: new or changed tests, plus at most
  stubs (signatures with a wrong or `todo!()` body) so it compiles.
  The implementation follows in later commits (decision P40).
* **`cargo xtask red <range>`** (a git revision range, such as
  `main..HEAD`) checks every commit in the range whose subject starts
  with `red:`, oldest first:
  * the commit is checked out in a temporary, detached git worktree
    under `target/` (never the developer's working tree), built with
    the workspace's own `target` directory so nothing is rebuilt
    twice;
  * `cargo test --workspace --no-run` must succeed: a red commit that
    does not compile is not a red step, it is a broken commit;
  * `cargo test --workspace --no-fail-fast` must fail, with at least
    one test reported as failed;
  * it prints the commit, its subject and the names of the failed
    tests; the temporary worktree is removed afterwards, also on
    failure or interrupt where possible.
* The command fails when the range holds **no** `red:` commit, when
  any red commit compiles and passes, or when any fails to compile.
  It reports every red commit before exiting, not just the first bad
  one.
* `--allow-none` makes an empty range of red commits pass, for a
  change with no behaviour (docs, plan, refactor with unchanged tests).
* That the tests pass at the branch head is `cargo xtask ci`'s job,
  not this command's.
* Out of scope: checking that the failing tests are exactly the ones
  the red commit added (the report lists them; the orchestrator
  reads it).

## Acceptance criteria

- [x] In a throwaway git repository with a scratch crate, a range with
      one `red:` commit that adds a failing test and a later commit
      that fixes it: `xtask red` exits 0 and names the failed test.
- [x] A `red:` commit whose tests pass: exits nonzero and names that
      commit.
- [x] A `red:` commit that does not compile: exits nonzero and says it
      does not compile.
- [x] A range with no `red:` commit: exits nonzero; with
      `--allow-none`, exits 0.
- [x] With two bad red commits, both are reported.
- [x] The developer's working tree and its `git worktree list` are
      unchanged after a run, passing or failing.
- [x] `cargo xtask` with no arguments lists `red` in its usage.

## Execution notes

* **Crates:** xtask (new module `red.rs`, a line in `main.rs`'s
  dispatch and usage, tests in `xtask/tests/`).
* **Commands:** none (development tooling).
* **Depends on:** core/milestone-0 (xtask-ci).
* **Model:** sonnet.
