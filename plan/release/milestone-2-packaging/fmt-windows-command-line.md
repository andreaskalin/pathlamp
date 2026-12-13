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
