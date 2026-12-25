# `cargo xtask ci` lints for macOS when it can

As the maintainer
I want a warning that only a Mac gives to show here
so that it does not cost an hour of GitHub's Macs.

## Refinement

* **Found 2026-12-25:** two imports used only by a Linux test ended both Mac jobs of `main`'s
  run 51799613104 at clippy, after a full local `ci` had passed.
* The step `windows-lint` (ci-windows-lint) lints for `x86_64-pc-windows-msvc` when the target
  is installed. The same for `aarch64-apple-darwin`, with `--no-default-features` (no C).
  It took seconds here once the workspace was built.
* **Found 2026-12-25, when it was started:** `windows-lint` asks for the target
  `x86_64-pc-windows-gnu`, and this machine has only `x86_64-pc-windows-msvc`, so the
  step is left out here. It takes either: the one that is installed.

## Acceptance criteria

- [x] With the target installed the step runs clippy for it with `-D warnings` on all targets;
      without it the step says that it is left out, and passes.
- [x] `windows-lint` runs with either Windows target.

## Execution notes

* **Files:** xtask. **Points:** 1. **Model:** haiku.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed, 2 of 2. Full `xtask ci`: 972 of
972 groups of tests and every step, both lints among them, with no warning. In `ci` they run
only on x86_64 Linux without `--target` or feature flags: `rust-toolchain.toml` installs both
targets everywhere, and every GitHub job would else have built the workspace twice more. They
replace the two `cargo check` steps of the job linux-glibc. Not seen on GitHub yet.
