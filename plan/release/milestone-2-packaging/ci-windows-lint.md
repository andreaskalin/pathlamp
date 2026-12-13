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

- [x] With the target installed, `cargo xtask ci` runs the Windows lint
      and fails on Windows-only compile errors (a test, or a check by
      hand that is reverted, described in "As built").
- [x] Without the target, `cargo xtask ci` says it skips the step and
      passes.

## Execution notes

* **Crates:** xtask.
* **Depends on:** none.
* **Points:** 2.
* **Model:** sonnet.

## As built

* New `ci` step `windows-lint` (also runnable alone: `cargo xtask
  windows-lint`), right after `clippy`. It runs `cargo clippy
  --keep-going --workspace --all-targets --no-default-features --target
  x86_64-pc-windows-gnu --target-dir target/win -- -D warnings`.
* It runs when `rustup target list --installed` lists the target (pure
  function `windows_target_installed`, tested for present, absent and
  look-alikes such as `-gnullvm` and `-msvc`); otherwise it prints
  `xtask: windows-lint: skipped, the x86_64-pc-windows-gnu target is not
  installed (rustup target add ...)` and passes (also when `rustup`
  itself is missing).
* The command is fixed: `--target`, `--features` and
  `--no-default-features` of the `ci` run do not change it, so a musl or
  feature run still lints Windows (the step is the same everywhere).
* Failure shown: an unguarded `use std::os::unix::fs::PermissionsExt;
  let _ = std::fs::Permissions::from_mode(0o644);` in a test of
  `pathlamp-search` made `cargo xtask windows-lint` print `could not
  compile pathlamp-search (lib test)` and `xtask: windows-lint failed`
  (exit 1); reverted.
* Time here: step cold inside the whole `ci` run was part of an 8.5 min
  run; warm about 3 s alone (0.5 s with nothing changed).
