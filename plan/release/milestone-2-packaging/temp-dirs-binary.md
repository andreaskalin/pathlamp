# The binary crate's tests leave nothing in the temp directory

As a maintainer, and as the owner of the machine the tests run on
I want every directory a test of the `codeless` binary crate makes in the temp
directory removed when the test ends
so that these tests add nothing to `/tmp`.

## Refinement

* **Split from** [test-temp-dirs](test-temp-dirs.md) on 2026-12-09:
  the survey of the code found about 298 files in 15 crates, not one
  5-point story. The background (554 452 directories, the slow boot)
  is in that file.
* **How:** the shared convention in [notes](notes.md), section "Temp directories in tests (2026-12-09)". In short: a test holds a `tempfile::TempDir` with
  the prefix `codeless-<test-name>-`; a helper that returned a
  `PathBuf` returns the `TempDir`; a static fixture goes under
  `CARGO_TARGET_TMPDIR`; production uses of the temp directory stay.
* **Size:** about 75 files in `crates/codeless`: `tests/`, the shared
  helpers in `tests/common`, and the test module of `src/opening.rs`.
  Patterns seen in `/tmp` from this crate: `codeless-pager-*`,
  `codeless-keysflag-*`, `codeless-render-*`.
* **`tests/common` first:** most tests get their directory from a
  helper there, so the helpers change first and the callers follow
  (`.path()`).
* **`fresh_home()`** makes `<temp>/codeless-test-home-<pid>/<n>` and
  sweeps homes older than a day
  ([test-homes-removed](test-homes-removed.md)). Under the convention
  it returns a `TempDir`. The day-old sweep and its test
  (`tests/test_homes_sweep.rs`) are then removed if nothing is left
  for them to sweep: no dead code. If a test needs the home to outlive
  a handle (a child process still running), say so and report.
* **The socket directory:** the fallback `/tmp/codeless-<uid>` when
  `XDG_RUNTIME_DIR` is not set is production code and stays. A test
  that starts a viewer sets `XDG_RUNTIME_DIR` to its own directory, so
  the test does not make that fallback directory.
* **No behaviour changes:** a conversion of tests and test helpers
  only. If a test turns out to depend on a directory outliving it,
  stop and report rather than change what the test checks.
* **Split roles:** none. **Points:** 3 (many files, one mechanical
  pattern). **Model:** sonnet.

## Acceptance criteria

- [x] No test of the `codeless` binary crate builds a temp path by hand: every
      `std::env::temp_dir()` and `/tmp` left in the story's files is a
      production use, and each is listed under "As built" with its
      reason.
- [x] The story's tests, run with `TMPDIR` pointed at a new empty
      directory, leave that directory empty (the command and its result
      under "As built").
- [x] No test was removed and no assertion changed: only how the
      directory is made and who removes it. `cargo xtask ci` passes.

## Execution notes

* **Files:** `crates/codeless/tests/**` (with `tests/common`), the
  test module of `crates/codeless/src/opening.rs`,
  `crates/codeless/Cargo.toml` (dev-dependency).
* **Depends on:** nothing (the workspace entry for `tempfile` is on
  `main`). Independent of temp-dirs-tui and
  temp-dirs-rest.
* `cargo xtask red --allow-none`: no behaviour is added. `cargo deny
  check` after the `Cargo.toml` change.
* Run cargo as `nice -n 15 taskset -c 0-7,10-31`.

## As built

* 2026-12-09, branch temp-dirs-binary (sonnet), merged with core and
  tui. About 75 files in `tests/` (with `tests/common` and
  `tests/mouse_nav_common`) and `src/opening.rs`'s tests. A
  `TempDir` that holds a control socket has a short prefix
  `cl-<2-4 letters>-`, so socket paths are no longer than before
  (macOS's limit); the others `codeless-<name>-`.
* **`fresh_home()`** stays a path, not a `TempDir`: about 205 call
  sites take a plain `Command`, and the processes it starts can
  outlive it. Its homes moved to
  `CARGO_TARGET_TMPDIR/codeless-test-home-<pid>/<n>`, out of the temp
  directory; the day-old sweep of test-homes-removed moved with them
  and stays.
* **Left:** `tests/startup_budget.rs` asserts that the PTY harness's
  home is under `std::env::temp_dir()`: a read-only check on
  `codeless-ptytest`, which makes nothing. No production use in this
  crate. The `TMUX` value `/tmp/tmux-1000/...` (only a string) became
  `/run/tmux-1000/...`.
* **Empty temp directory:** `TMPDIR=$(mktemp -d /tmp/ctd-bin.XXXX)
  cargo test -p codeless --all-targets`: 825 passed, 10 ignored, the
  directory empty afterwards.
* **Found:** with an 18-character `TMPDIR` an external-policy test
  failed every time; the PTY harness's screen model drops U+FFFD.
  A bug story: ptytest-replacement-char.
* No test removed, no assertion changed. `cargo xtask ci` passed on the three branches merged together (2026-12-09, with `TMPDIR` set to a new directory); `cargo xtask red main..<branch> --allow-none` passed (no behaviour).
