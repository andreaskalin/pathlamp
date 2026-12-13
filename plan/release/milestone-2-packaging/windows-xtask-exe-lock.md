# `cargo xtask ci` runs the tests on Windows

As a maintainer
I want the test step of `cargo xtask ci` to work on Windows
so that the Windows job runs the suite.

## Refinement

* **Found 2026-12-13** by GitHub run 49125717616 (job `windows`, after
  xtask-tests-windows: fmt and clippy pass): the test step fails with
  `error: failed to remove file D:\a\pathlamp\pathlamp\target\debug\xtask.exe`.
  `cargo xtask ci` runs `cargo test --workspace`, which rebuilds the
  `xtask` binary while `xtask.exe` is running it; Windows does not let
  a running executable be replaced.
* Options: the test step excludes the xtask package and runs xtask's own
  tests with a separate target directory; or `cargo xtask` runs from a
  copy of itself; or `.cargo/config.toml`'s alias builds xtask into its
  own target directory (`--target-dir target/xtask`), so the workspace
  build never touches the running file. Choose the smallest that keeps
  the same tests on every platform; say why in "As built".
* The next Windows failure gets its own story, named in the `windows`
  job's `continue-on-error` comment.

## Acceptance criteria

- [x] The `windows` job's test step runs (no "failed to remove
      xtask.exe"), and Linux still runs xtask's tests in `cargo xtask
      ci`.
- [x] The `windows` job passes, or its next failure has a story named
      in its `continue-on-error` comment.

## Execution notes

* **Crates:** xtask, `.cargo/config.toml`.
* **Depends on:** none.
* **Points:** 2.
* **Model:** sonnet.

## As built

* `.cargo/config.toml`: the alias is now `run --package xtask
  --target-dir target/xtask --`. xtask is built and run from
  `target/xtask`, so the workspace build in `target/debug` (the test
  step's `cargo test --workspace`, clippy, `publish-check`) never
  replaces the running `xtask.exe`. One change covers every step and
  every platform; xtask's own tests still run in `cargo xtask ci`
  everywhere.
* Why this option: excluding xtask from the test step would drop its
  tests from the step or need a second command per platform; running
  from a copy needs code in xtask and a bootstrap. The alias is one line.
  Cost: xtask and its dependencies are compiled twice (once in
  `target/xtask`, once as the workspace's test build), a few crates.
* Test (red first): `xtask/tests/alias.rs` reads the alias and asserts
  `--target-dir target/xtask` before `--`.
* Other places: `.github/workflows/ci.yml` and `ci-container` only call
  `cargo xtask ...`, so they need no change (the cache covers `target/`).
  `HANDOFF.md`'s wait loop now uses `pgrep -f "^target/xtask/debug/xtask"`.
  `continue-on-error` is left as is; whether the `windows` job passes
  is seen on the next push.

## Verified (2026-12-13)

* GitHub run 49141697471, job `windows`: the test step ran every
  executable (xtask's `alias` test passed), with no "failed to remove
  xtask.exe". It still fails, with 108 executables, the known
  Windows gaps. The job's `continue-on-error` comment now names term
  5's windows story, which makes the job a build and `cargo xtask
  smoke`.
