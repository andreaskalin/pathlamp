# `cargo xtask ci` formats on Windows

As a maintainer
I want the fmt step of `cargo xtask ci` to run on Windows
so that the Windows job reaches the tests.

## Refinement

* **Found 2026-12-13** by github-move's first GitHub run (job
  `windows`): `xtask: fmt` fails at once with `The filename or
  extension is too long. (os error 206)`. The step is `cargo fmt
  --check` (`xtask/src/main.rs`); cargo-fmt hands every file of a
  crate to one rustfmt command line, which passes Windows' 32 767
  character limit on this workspace. Find the cause first (the job's
  log, a Windows VM or the runner), then the smallest fix: for example
  running `cargo fmt --check -p <crate>` per package, or rustfmt on its
  crates' roots.
* Windows has never run the suite natively: the next failure behind
  this one gets its own bug story, and the `windows` job's
  `continue-on-error` comment names it.

## Acceptance criteria

- [ ] `cargo xtask ci`'s fmt step passes on Windows (the `windows`
      job), and still fails on a misformatted file (test or a check run
      by hand, said in "As built").
- [ ] The `windows` job passes, or its next failure has a story named
      in its `continue-on-error` comment.

## Execution notes

* **Crates:** xtask, the workflow.
* **Depends on:** none.
* **Points:** 2.
* **Model:** sonnet.

## As built

* **Cause (measured).** `cargo fmt --check` over the workspace passes
  rustfmt one path per cargo target (every `tests/*.rs`, bin and bench
  is a target): 617 targets in 24 packages. With the runner's root
  `D:\a\pathlamp\pathlamp\` the line is about 40 900 characters,
  over Windows' 32 767. The largest single package (`pathlamp-tui`,
  159 targets) is about 11 000.
* **Fix.** `xtask`'s fmt step (`fmt` in `xtask/src/main.rs`) reads the
  package names from `cargo metadata --no-deps` and runs
  `cargo fmt --check -p <package>` for each; it stops at the first
  failing package. The check is the same on every platform.
* **Tests.** Red commit: `fmt_runs_for_every_workspace_package` and
  `no_fmt_run_nears_the_windows_command_line_limit` failed against the
  stub (empty package list). The second sums the path lengths per
  package with the runner's root and asserts under 20 000 characters.
* **Still catches a misformatted file.** By hand: appended
  `fn   ugly( ){ }` to `xtask/src/temp_grep.rs`, ran
  `cargo run -p xtask -- fmt`: rustfmt printed the diff and xtask
  printed `xtask: fmt failed`. Reverted.
* The `windows` job is untouched (`continue-on-error` stays); the
  acceptance criteria stay unticked until a GitHub run shows it.
