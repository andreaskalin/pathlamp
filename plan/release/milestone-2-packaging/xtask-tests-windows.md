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
