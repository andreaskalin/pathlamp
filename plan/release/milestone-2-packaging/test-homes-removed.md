# The tests' homes do not pile up

As a maintainer
I want the temporary homes the tests make to be removed
so that the temp directory does not fill with thousands of them.

## Refinement

* **Known since 2026-11-14** (`HANDOFF.md`, "Known, not yet a story");
  a cleanup, no behaviour change. On 2026-11-15 the temp directory held
  2 401 `codeless-test-home-<pid>` directories.
* `crates/codeless/tests/common/mod.rs` `fresh_home()` makes
  `<temp>/codeless-test-home-<pid>/<n>` per call; nothing removes them.
  A test binary has no teardown, so: the first call in a process sweeps
  the `codeless-test-home-*` directories last modified more than a day
  ago (no pid check: portable, and no test run lasts a day). Errors are
  ignored (another process may sweep the same one).
* `xtask/src/hostile_home.rs` makes `<temp>/codeless-hostile-home-<pid>-<n>`
  for each run of `ci`, `red` and `stress`: xtask removes its own
  directory when the run it made it for has finished, and sweeps old
  ones the same way.
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [x] A `codeless-test-home-*` or `codeless-hostile-home-*` directory
      older than a day is removed by the next test process or xtask
      run; a fresh one (another process's, still running) is not
      (unit tests with a set modification time).
- [x] After `cargo xtask ci`, no `codeless-hostile-home-*` of that run
      is left.

## Execution notes

* **Crates:** codeless (`tests/common/mod.rs`), xtask
  (`hostile_home.rs`).
* `cargo xtask red --allow-none` unless a test can be red first.

## As built

* `crates/codeless/tests/common/mod.rs`: `sweep(base, prefix, now)` (std
  only) removes real directories named `<prefix><digits and dashes>` last
  modified more than a day before `now`; symlinks, files and other names
  stay. The first `fresh_home()` in a process calls it once (`Once`) on
  the temp directory. Tested in `tests/test_homes_sweep.rs` (set
  modification times via `File::set_modified`), not in `common`, which
  every test binary includes.
* `xtask/src/hostile_home.rs`: the same sweep for `codeless-hostile-home-`
  (once per xtask process, on the first `apply`), and `finish()`, which
  removes the homes the process made. `main` calls `finish()` after every
  task (`ci`, `stress` and the rest) and after `red`.
* Not run: `cargo xtask ci`, left to the orchestrator.

**Verified by the orchestrator, 2026-11-15:** a full `cargo xtask ci`
left none of its hostile homes. Two leaks the story's own tests missed
were fixed on the branch: xtask's unit tests that only read a
command's arguments now remove the homes `apply` made for it, and
`apply` records a home only once it is whole (a `finish` on another
thread had removed one half-made, which was then filled again).

