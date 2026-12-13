# The tests build on Windows

As a maintainer
I want `cargo xtask ci`'s clippy step to pass on Windows, for every
crate's tests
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
* **Widened 2026-12-13 (orchestrator)**, after the next run (49112849013)
  failed on `crates/pathlamp/tests/yank.rs` the same way: instead of one
  failure per GitHub run, every compile error for Windows was listed
  here at once with `cargo clippy --keep-going --workspace --all-targets
  --no-default-features --target x86_64-pc-windows-gnu -- -D warnings`
  (without default features, since the grammars need a mingw C
  compiler). 16 test targets in 6 crates, plus `pathlamp-term`'s library
  tests, all test code using Unix-only APIs without a guard
  (`std::os::unix`, `std::os::fd`, `Permissions::from_mode`), and the
  dead code and unused imports that follow on Windows:
  `crates/pathlamp-core/tests/changes_edges.rs`,
  `crates/pathlamp-rpc/tests/forwarders_common/mod.rs`,
  `crates/pathlamp-rpc/tests/names.rs`,
  `crates/pathlamp-term/src/input/mod.rs`,
  `crates/pathlamp-tui/tests/status_follow.rs`,
  `crates/pathlamp/tests/clip_policy.rs`,
  `crates/pathlamp/tests/external_policy.rs`,
  `crates/pathlamp/tests/external_policy_pin.rs`,
  `crates/pathlamp/tests/mouse_select.rs`,
  `crates/pathlamp/tests/mux_smoke.rs`,
  `crates/pathlamp/tests/socket_for_programs.rs`,
  `crates/pathlamp/tests/sym_calls.rs`,
  `crates/pathlamp/tests/sym_definition.rs`,
  `crates/pathlamp/tests/viewer_socket.rs`,
  `crates/pathlamp/tests/yank.rs`.
  Guard each as the xtask fix did (the test or the item that is Unix-only
  gets `#[cfg(unix)]`); a test that means something on Windows keeps its
  Windows part. The command above passes when done.
* Consider (say in "As built"; do not build without asking): `cargo
  xtask ci` could run that Windows clippy when the target is installed,
  so a push never finds these on GitHub.
* Windows has never run the suite: the next failure gets its own
  story, named in the `windows` job's `continue-on-error` comment.

## Acceptance criteria

- [ ] clippy passes in the `windows` job, and the command above passes
      here.
- [ ] The `windows` job passes, or its next failure has a story named
      in its `continue-on-error` comment.

## Execution notes

* **Crates:** xtask, pathlamp, pathlamp-core, pathlamp-rpc, pathlamp-term,
  pathlamp-tui (tests).
* **Depends on:** none.
* **Points:** 3 (1 before it was widened).
* **Model:** sonnet.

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
