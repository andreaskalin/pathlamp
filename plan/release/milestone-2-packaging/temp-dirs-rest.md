# The smaller crates' tests leave nothing in the temp directory

As a maintainer, and as the owner of the machine the tests run on
I want every directory a test of the smaller crates makes in the temp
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
* **Size:** about 45 files in eight crates: `codeless-fs`,
  `codeless-platform`, `codeless-index`, `codeless-rpc`,
  `codeless-term`, `codeless-ptytest`, `codeless-ext` and
  `codeless-search` (`tests/` and the test modules in `src/`). A
  pattern seen in `/tmp`: `codeless-fs-walk-*`
  (`crates/codeless-fs/tests/walk.rs`).
* **`codeless-ptytest` is a test support crate:** where its helpers
  make a directory for a caller, they return the `TempDir`, and the
  crate then takes `tempfile` as an ordinary dependency, not a
  dev-dependency (it is not part of the product).
* **Hard rules hold:** `cfg(unix)` and `cfg(windows)` stay in
  `codeless-platform` only.
* **No behaviour changes:** a conversion of tests and test helpers
  only. If a test turns out to depend on a directory outliving it,
  stop and report rather than change what the test checks.
* **Split roles:** none. **Points:** 3 (many files, one mechanical
  pattern). **Model:** sonnet.

## Acceptance criteria

- [x] No test of the smaller crates builds a temp path by hand: every
      `std::env::temp_dir()` and `/tmp` left in the story's files is a
      production use, and each is listed under "As built" with its
      reason.
- [x] The story's tests, run with `TMPDIR` pointed at a new empty
      directory, leave that directory empty (the command and its result
      under "As built").
- [x] No test was removed and no assertion changed: only how the
      directory is made and who removes it. `cargo xtask ci` passes.

## Execution notes

* **Files:** `tests/**` and the `#[cfg(test)]` modules in `src/**`
  of the eight crates, and their `Cargo.toml` files.
* **Depends on:** nothing (the workspace entry for `tempfile` is on
  `main`). Independent of temp-dirs-tui and
  temp-dirs-binary.
* `cargo xtask red --allow-none`: no behaviour is added. `cargo deny
  check` after the `Cargo.toml` change.
* Run cargo as `nice -n 15 taskset -c 0-7,10-31`.

## As built

* 2026-12-09, branch temp-dirs-rest (sonnet). Converted: codeless-fs
  (about 14 places, `src/image.rs`, `src/ignored.rs`,
  `src/tree_watch.rs` and its tests), codeless-platform (12),
  codeless-index (6), codeless-rpc (6), codeless-search (2), and
  codeless-ptytest, whose private temporary home is now a `TempDir`
  (`tempfile` an ordinary dependency there; its public API unchanged).
  codeless-term and codeless-ext made no directories. Socket
  directories have short `cl-<name>-` prefixes and now follow
  `$TMPDIR` instead of a fixed `/tmp`.
* **Left, production:** `crates/codeless-platform/src/dirs.rs`'s
  socket-directory fallback `/tmp/codeless-<uid>`, and its test,
  which asserts that path.
* String-only `/tmp` paths (tmux values in term and platform tests,
  kitty addresses and an editor path in ext, `elsewhere()` in
  `codeless-fs/tests/resolve.rs`) became `/nonexistent/...`.
* **Empty temp directory:** the eight crates' tests with their own
  `TMPDIR`: 968 passed, the directory empty afterwards. `cargo xtask
  ci` with its own `TMPDIR` after merging `main` left only six
  xtask entries (temp-dirs-guard's). A first ci run failed on
  ptytest-replacement-char's bug, because the chosen `TMPDIR` path
  was 18 characters; the rerun with 16 passed.
* No test removed; two assertions changed only in a fake socket
  string and a borrow. `cargo xtask red main..temp-dirs-rest
  --allow-none` passed.
