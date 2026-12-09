# The tui's tests leave nothing in the temp directory

As a maintainer, and as the owner of the machine the tests run on
I want every directory a test of `codeless-tui` makes in the temp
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
* **Size:** about 84 files in `crates/codeless-tui` (`tests/` and the
  test modules in `src/`). This crate made most of the pile:
  `codeless-tui-mouse-nav` (234 458 directories), `codeless-tui-digits`
  (35 757), `codeless-tui-selprop`, `-link-styles`, `-yank`, `-tokens`,
  `-extpol`, `-help`.
* **Property tests:** the `TempDir` is made inside the case, so each
  generated case removes its own directory before the next one starts.
* **No behaviour changes:** a conversion of tests and test helpers
  only. If a test turns out to depend on a directory outliving it,
  stop and report rather than change what the test checks.
* **Split roles:** none. **Points:** 3 (many files, one mechanical
  pattern). **Model:** sonnet.

## Acceptance criteria

- [ ] No test of `codeless-tui` builds a temp path by hand: every
      `std::env::temp_dir()` and `/tmp` left in the story's files is a
      production use, and each is listed under "As built" with its
      reason.
- [ ] The story's tests, run with `TMPDIR` pointed at a new empty
      directory, leave that directory empty (the command and its result
      under "As built").
- [ ] A property test's cases each remove their directory: the
      mouse-navigation property test, run alone, leaves no
      `codeless-*` directory.
- [ ] No test was removed and no assertion changed: only how the
      directory is made and who removes it. `cargo xtask ci` passes.

## Execution notes

* **Files:** `crates/codeless-tui/tests/**`, the `#[cfg(test)]`
  modules in `crates/codeless-tui/src/**`,
  `crates/codeless-tui/Cargo.toml` (dev-dependency).
* **Depends on:** nothing (the workspace entry for `tempfile` is on
  `main`). Independent of temp-dirs-binary and
  temp-dirs-rest.
* `cargo xtask red --allow-none`: no behaviour is added. `cargo deny
  check` after the `Cargo.toml` change.
* Run cargo as `nice -n 15 taskset -c 0-7,10-31`.
