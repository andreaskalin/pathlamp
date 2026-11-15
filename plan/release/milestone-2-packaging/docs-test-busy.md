# The flaky xtask docs test

As a maintainer
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **Found 2026-11-15** by the orchestrator in `cargo xtask ci` on
  private-state-files (a story that does not touch xtask):
  `xtask/src/docs.rs` `docs::tests::the_manual_pages_and_completions_are_generated_files_too`
  failed with `cannot run /tmp/xtask-docs-test-<pid>/codeless: Text
  file busy (os error 26)`. The rerun passed.
* **Cause (known pattern).** The test writes a fake `codeless` script
  and runs it at once (through `generate`). If another test thread of
  the same binary forks between the script's open and close, the
  child holds the write handle until it execs, and running the script
  fails with `ExecutableFileBusy`. `codeless-platform`'s
  `spawn::run` already retries that error (`BUSY_RETRIES`), and
  `crates/codeless/tests/clip_both.rs` holds a lock around writing
  and starting (`FORK`).
* **Fix.** Where xtask runs the binary to generate the docs, retry a
  spawn that fails with `io::ErrorKind::ExecutableFileBusy` a few
  times with a short sleep, as `spawn::run` does (xtask does not
  depend on codeless-platform; a few lines of its own). Check the
  other xtask tests that write a script and run it, and treat them
  alike.
* Test first: the failure made reliable is hard; a unit test of the
  retry helper with a spawn that fails busy twice and then succeeds
  (a closure, not a real fork) is enough.
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [ ] xtask retries a spawn that fails with `ExecutableFileBusy`
      (unit test of the helper); the docs generation uses it.
- [ ] 30 runs of `cargo test -p xtask --bin xtask` pass beside a
      `cargo build` of another worktree.

## Execution notes

* **Crates:** xtask (`docs.rs`, and any other script-running test).
* **Depends on:** none.

## As built

* `xtask/src/busy.rs`: `retry_busy(start)` tries again up to 20 times,
  5 ms apart, while the start fails with `ExecutableFileBusy` (same
  numbers as `spawn::run`); other results return at once.
* `xtask/src/docs.rs`: both places that run the binary (`Isolation::run`
  and `generate_from_parser`) go through it.
* The other xtask code that starts a process runs `bash SCRIPT` or a
  system program, never a script written a moment before, so it needs
  no retry.
