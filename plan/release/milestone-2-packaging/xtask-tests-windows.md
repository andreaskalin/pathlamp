# xtask's tests build on Windows

As a maintainer
I want `cargo xtask ci`'s clippy step to pass on Windows
so that the Windows job reaches the tests.

## Refinement

* **Found 2026-12-13** by the first manual GitHub run after
  fmt-windows-command-line (run 49107416440, job `windows`): fmt
  passes; clippy fails to build xtask's tests:
  `xtask/src/docs.rs:678` uses `std::os::unix::fs::PermissionsExt` and
  line 691 `fs::Permissions::from_mode(0o755)` without a guard. Check
  the whole of xtask (and its tests) for other Unix-only code the same
  way, with `cargo clippy --all-targets --target x86_64-pc-windows-gnu`
  if the target builds here (it is installed), else by reading.
* Guard the test as other tests guard platform-only code (a test of a
  Unix permission bit runs only on Unix); production code keeps the
  hard rule (only pathlamp-platform holds `cfg(unix)`/`cfg(windows)`;
  xtask's own rule is to be read from its code).
* Windows has never run the suite: the next failure gets its own
  story, named in the `windows` job's `continue-on-error` comment.

## Acceptance criteria

- [ ] clippy passes in the `windows` job.
- [ ] The `windows` job passes, or its next failure has a story named
      in its `continue-on-error` comment.

## Execution notes

* **Crates:** xtask.
* **Depends on:** none.
* **Points:** 1.
* **Model:** haiku.

## As built

* `xtask/src/docs.rs`: the `fake_binary` helper (a shell script with a
  Unix permission bit) and the test that uses it,
  `the_manual_pages_and_completions_are_generated_files_too`, are
  `#[cfg(unix)]`. The helper is dead code on Windows without the guard,
  so it is guarded with the test. No other Unix-only API is used
  without a guard: `kill -0` in `xtask/src/red.rs` runs as a command
  (it compiles everywhere), and `cfg!(windows)` in `xtask/src/main.rs`
  is already a plain runtime check.
* Checked with `cargo clippy -p xtask --all-targets --target
  x86_64-pc-windows-gnu -- -D warnings`: passes.
* Not fixed here, left for the next `windows` failure: some tests spawn
  `true`, `false`, `which` or shell scripts (`xtask/tests/checks.rs`,
  `xtask/tests/container.rs`, `xtask/src/tempguard.rs`,
  `xtask/src/hostile_home.rs`, `xtask/tests/red.rs`). They compile on
  Windows and fail only when run there.
