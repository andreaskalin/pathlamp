# Builds take less disk

As the person running several story worktrees on one machine
I want each worktree's `target/` to be much smaller
so that three worktrees fit where two do now, and a full disk never
shows up as failing tests.

## Refinement

* **Measured 2026-12-12** in a busy worktree: `target/debug` 72 GB;
  638 test and binary executables in `debug/deps`, up to 236 MB each,
  about 70 % of each debug information (`.debug_str` 74 MB,
  `.debug_info` 64 MB, `.debug_line` 15 MB of a 215 MB file; `.text`
  25 MB); `incremental/` second.
* **Agreed with Andreas, 2026-12-12:**
  * `debug = "line-tables-only"` for the `dev` and `test` profiles in
    the workspace `Cargo.toml`: backtraces keep file and line; only
    stepping through variables in a debugger is lost (none is used
    here). Also links faster.
  * `CARGO_INCREMENTAL=0` for the one-off runs only: `cargo xtask red`
    and `cargo xtask stress` (and their builds), not for the edit-test
    loop, where incremental compilation pays.
  * **Not** one test executable per crate: many tests rely on a
    process of their own (the working directory, environment
    variables, signals, the terminal). A study of its own if ever.
* **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] A clean `cargo xtask ci` in a fresh worktree: `target/` size
      before and after, in "As built" (and the build time).
- [ ] A test panic still shows file and line in its backtrace.
- [ ] `cargo xtask red` and `cargo xtask stress` build without
      incremental compilation; the edit-test loop keeps it.

## Execution notes

* **Files:** `Cargo.toml` (profiles), `xtask/src/red.rs`,
  `xtask/src/main.rs` (stress).
* **Depends on:** the rename (after it, so the two do not conflict).
