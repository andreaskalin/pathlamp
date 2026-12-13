# `cargo xtask ci` lints for Windows when it can

As a maintainer
I want `cargo xtask ci` to check that the code builds for Windows when
the Windows target is installed
so that Windows compile errors show up before a push, not in a GitHub
run a day later.

## Refinement

* **Proposed 2026-12-13** by xtask-tests-windows's agent; taken as a
  default by the orchestrator when Andreas said "continue" (to reverse
  if he wants). On that day most Windows failures on GitHub were
  compile errors in test code, found here in seconds by
  `cargo clippy --keep-going --workspace --all-targets
  --no-default-features --target x86_64-pc-windows-gnu --target-dir
  target/win -- -D warnings`. Measured cold: 11 s wall, about 2 min of
  CPU, 1.8 GB of disk; warm a few seconds.
* `cargo xtask ci` runs that step when `rustup target list --installed`
  lists `x86_64-pc-windows-gnu`, in its own target directory (so the
  host build is not invalidated), without default features (the
  grammars need a mingw C compiler); when the target is not installed,
  it says so and goes on. CI on GitHub needs no change (its `windows`
  job builds natively).
* Tests first (`red:`): the step is planned when the target is listed,
  skipped with a message when not (as other optional steps of xtask
  are tested).

## Acceptance criteria

- [ ] With the target installed, `cargo xtask ci` runs the Windows lint
      and fails on Windows-only compile errors (a test, or a check by
      hand that is reverted, described in "As built").
- [ ] Without the target, `cargo xtask ci` says it skips the step and
      passes.

## Execution notes

* **Crates:** xtask.
* **Depends on:** none.
* **Points:** 2.
* **Model:** sonnet.
