# The core's tests leave nothing in the temp directory

As a maintainer, and as the owner of the machine the tests run on
I want every directory a test of `codeless-core` makes in the temp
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
* **Size:** about 85 files in `crates/codeless-core` (`tests/` and the
  test modules in `src/`). Patterns seen in `/tmp` from this crate:
  `codeless-core-ansi` (39 960 directories), `codeless-dir-prop`,
  `codeless-source-outline-props`.
* **The workspace entry is on `main`:** `tempfile` was added to
  `[workspace.dependencies]` in the root `Cargo.toml` with the split
  (it is already in `Cargo.lock` and in `THIRD-PARTY.md` as MIT OR
  Apache-2.0); each conversion story only adds the dev-dependency
  line to its own crate.
* **No behaviour changes:** a conversion of tests and test helpers
  only. If a test turns out to depend on a directory outliving it,
  stop and report rather than change what the test checks.
* **Split roles:** none. **Points:** 3 (many files, one mechanical
  pattern). **Model:** sonnet.

## Acceptance criteria

- [x] No test of `codeless-core` builds a temp path by hand: every
      `std::env::temp_dir()` and `/tmp` left in the story's files is a
      production use, and each is listed under "As built" with its
      reason.
- [x] The story's tests, run with `TMPDIR` pointed at a new empty
      directory, leave that directory empty (the command and its result
      under "As built").
- [x] No test was removed and no assertion changed: only how the
      directory is made and who removes it. `cargo xtask ci` passes.

## Execution notes

* **Files:** `crates/codeless-core/tests/**`, the `#[cfg(test)]`
  modules in `crates/codeless-core/src/**`,
  `crates/codeless-core/Cargo.toml` (dev-dependency).
* **Depends on:** nothing. Independent of temp-dirs-tui,
  temp-dirs-binary and temp-dirs-rest.
* `cargo xtask red --allow-none`: no behaviour is added. `cargo deny
  check` after the `Cargo.toml` change.
* Run cargo as `nice -n 15 taskset -c 0-7,10-31`.

## As built

* 2026-12-09, branch temp-dirs-core (sonnet), merged with tui and
  binary. About 90 files: 7 test modules in `src/` and about 80 files
  in `tests/`. Fixture structs hold the `TempDir` in a `_temp` field;
  helpers that need the canonical path return `(TempDir, PathBuf)`.
  Hand-written `Drop` impls, counters and `remove_dir_all` calls are
  gone.
* **No temp path is left** in `codeless-core`: `grep -rnE
  'temp_dir\(\)|"/tmp' crates/codeless-core` finds nothing, so there is
  no production use to list. Two string-only socket addresses in
  `send.rs` became `unix:/nonexistent/...`.
* **Static fixtures:** the three codegraph stub programs live under
  `CARGO_TARGET_TMPDIR`, written atomically (`NamedTempFile::persist`);
  `sym_definition_limits.rs`'s `shared()` fixture is
  `CARGO_TARGET_TMPDIR/codeless-sym-def-props-<pid>`, which sweeps
  its own siblings older than a day (`Scratch::fixed` in
  `tests/sym_support/mod.rs`): its cache holds absolute paths, so it
  cannot be renamed into place.
* **Found on the way:** tests that started a background index job and
  ended without waiting for it recreated their directory afterwards;
  they now wait (`finish_index`, `index_job` in `sym_support`).
  `marks.rs` removed the whole directory to make a file gone; it now
  removes the file. Two tests that make a directory unreadable restore
  its mode in a drop guard (`Unlock`), so a failing assert still leaves
  a removable directory.
* **Empty temp directory:** `TMPDIR=$(mktemp -d /tmp/ctd-core2.XXXX)
  cargo test -p codeless-core --all-targets`: 1505 passed, the
  directory empty afterwards.
* No test removed, no assertion changed (a review compared them).
  `cargo xtask ci` passed on the three branches merged together (2026-12-09, with `TMPDIR` set to a new directory); `cargo xtask red main..<branch> --allow-none` passed (no behaviour).
* `codeless-tui` and `codeless` tests include `tests/git_support` by
  `#[path]`; the branch alone failed clippy there until tui's
  dev-dependency was merged too, so the three were verified together.
