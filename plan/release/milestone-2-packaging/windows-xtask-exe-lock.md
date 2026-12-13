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

- [ ] The `windows` job's test step runs (no "failed to remove
      xtask.exe"), and Linux still runs xtask's tests in `cargo xtask
      ci`.
- [ ] The `windows` job passes, or its next failure has a story named
      in its `continue-on-error` comment.

## Execution notes

* **Crates:** xtask, `.cargo/config.toml`.
* **Depends on:** none.
* **Points:** 2.
* **Model:** sonnet.
