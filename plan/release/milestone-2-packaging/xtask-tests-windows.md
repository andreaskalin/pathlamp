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

- [x] clippy passes in the `windows` job, and the command above passes
      here.
- [x] The `windows` job passes, or its next failure has a story named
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

### Widened part (the other crates)

* The Windows clippy command of the "Widened" bullet now passes, and
  `cargo clippy --all-targets -- -D warnings` on Linux is unchanged.
  Production code did not change; only test code and `#[cfg(test)]`
  items.
* **Whole file Unix-only (`#![cfg(unix)]` after the file's `//!` doc):**
  in `crates/pathlamp/tests`: `clip_policy`, `external_policy`,
  `external_policy_pin`, `mouse_select`, `mux_smoke`,
  `socket_for_programs`, `viewer_socket`, `yank` (shell-script spies,
  a PTY viewer and `Permissions::from_mode` throughout); in
  `crates/pathlamp-rpc/tests`: `forwarders_teardown` and
  `forwarders_unsubscribe` (the Windows `Stream` is still an
  `Infallible` stub, so there is nothing to connect to; they also count
  threads). 10 files.
* **Single tests (`#[cfg(unix)]`):** `pathlamp-term/src/input/mod.rs`
  3 tests that turn a pipe into a device with `std::os::fd`;
  `pathlamp-rpc/tests/names.rs` 1 test (`UnixListener`);
  `pathlamp-tui/tests/status_follow.rs` 1 test.
* **Helpers and items that only those tests use (guarded the same, no
  `allow`):** `PAUSING` and `next_bytes` in `pathlamp-term`;
  `declared` in `status_follow.rs`; `stub_calls`, `callers_answer`,
  `from_codegraph` in `sym_calls.rs`; `GRAPH_ANSWER`, `stub_calls`,
  `run_with_path` in `sym_definition.rs`. 9 items.
* **Imports moved into the one Unix test that uses them:** `Instant`
  in `pathlamp-core/tests/changes_edges.rs`, `Viewing` in
  `status_follow.rs`.
* Not split: the files above have no platform-neutral test worth
  keeping; the tests that already carried `#[cfg(unix)]` in
  `sym_calls.rs`, `sym_definition.rs` and `changes_edges.rs` keep their
  neutral siblings.
* **Consider (running the Windows clippy inside `cargo xtask ci`):**
  measured once here, cold (empty `--target-dir`, no default
  features, 20 CPUs): 11 s wall, about 2 minutes of CPU, 1.8 GB of
  disk; warm and unchanged it is a few seconds. That is small next to
  the 100 GB worktree target. Recommended, when the
  `x86_64-pc-windows-gnu` target is installed (skip with a message
  otherwise, like other optional tools), with its own target directory
  so it does not invalidate the host build. It would have caught all
  of today's failures before the push. Not built; needs a decision.
