# The tests leave nothing in the temp directory

As a maintainer, and as the owner of the machine the tests run on
I want every directory a test makes in the temp directory removed when
the test ends
so that `/tmp` does not fill with hundreds of thousands of them and the
machine does not boot slowly.

## Refinement

* **Found 2026-12-08** by a separate session analysing a slow boot on
  Andreas's machine: `/tmp` is on the root disk, systemd empties it at
  every boot, and that step grew from 1–2 s (4–5 December) to 65 s
  (6 December) and over 2 minutes (7 and 8 December), the rest of the
  boot waiting. Counted the same day: **554 452** `codeless-*`
  directories directly in `/tmp`, of 1 478 name patterns, 282 source
  files naming the temp directory. The biggest: `codeless-tui-mouse-nav`
  (234 458), `codeless-core-ansi` (39 960), `codeless-tui-digits`
  (35 757), `codeless-tui-selprop`, `-link-styles`, `-yank`, `-tokens`,
  `-extpol`, `-help`, `codeless-dir-prop`; also `codeless-pager-*`,
  `codeless-keysflag-*`, `codeless-render-*`, `codeless-fs-walk-*`
  (`crates/codeless-fs/tests/walk.rs:11`). Most are made per generated
  case of a property test, named `<pattern>-<pid>-<n>`, and never
  removed.
* **Not covered by the earlier stories:** test-homes-removed swept only
  `codeless-test-home-*` and `codeless-hostile-home-*` older than a
  day; test-crashes named `codeless-source-outline-props-<pid>`. The
  rest was never cleaned.
* **The fix, one way for all:** a test's directory is removed when the
  test's handle for it is dropped, so a passing test and a failing one
  (a panic unwinds) both clean up, and a proptest case cleans up before
  the next. Either `tempfile::TempDir` (a new dev-dependency: check its
  licence for `cargo deny` and record it in `THIRD-PARTY.md`) or a
  small helper of our own in the test support crates that removes on
  drop; and a directory under `CARGO_TARGET_TMPDIR` (cargo gives it to
  integration tests) where a test wants to keep its files for a look
  after a failure, so nothing of a test lands directly in `/tmp`. One
  helper, used everywhere: no test builds a temp path by hand.
* **A guard against a relapse:** a check in `cargo xtask ci` that
  counts the `codeless-*` entries in the temp directory before and
  after the test step, and fails when the run added any.
* **The existing pile is the reader's to remove,** not the tests' (a
  sweep of everything named `codeless-*` could take another user's or
  another run's files). Removed on 2026-12-08 at the end of the
  session, with no test running, by
  `find /tmp -maxdepth 1 -name 'codeless-*' ! -regex '/tmp/codeless-[0-9]+' -exec rm -rf {} +`:
  `/tmp/codeless-<uid>` is the socket directory of running viewers
  when `XDG_RUNTIME_DIR` is not set, and must be kept. The new test
  helper's names must therefore never be `codeless-<digits>`.
* **Split roles:** none. **Points:** 5 (many files, one mechanical
  pattern; split by crate if it grows past 8). **Model:** sonnet.

## Acceptance criteria

- [x] After `cargo xtask ci` on a clean temp directory, no `codeless-*`
      entry is left in it (the xtask check, which fails the run
      otherwise).
- [x] A test that panics after making its directory leaves no
      directory behind (a test of the helper).
- [x] A property test's cases each remove their directory: running the
      mouse-navigation property test alone leaves none.
- [x] No test file builds a path under `std::env::temp_dir()` or
      `/tmp` itself (a grep in the xtask check, with the helper's own
      file excepted).

  (Met 2026-12-09 by the five stories of the split and
  ptytest-replacement-char, together.)

## Execution notes

* **Files:** the test support modules (`crates/codeless/tests/common`,
  the tui's and core's test helpers), every test that makes a temp
  directory, `xtask` (the check), `THIRD-PARTY.md` if `tempfile` is
  added.
* **Depends on:** nothing. Before 0.3, and soon: it slows the boot of
  the machine the tests run on.

## Split 2026-12-09

Not done as one story. The survey of the code before dispatch found
about 298 source files in 15 crates that build a temp path by hand,
far more than 5 points and past the limit of 8, so the story is split
by crate as its refinement foresaw. This file stays as the parent: the
background and the measurements. The acceptance criteria above are
carried by the five stories and are not ticked here.

* [temp-dirs-core](temp-dirs-core.md) — 3 pts: `codeless-core`, about
  85 files. First: it adds `tempfile` to the workspace.
* [temp-dirs-tui](temp-dirs-tui.md) — 3 pts: `codeless-tui`, about 84
  files; carries the criterion on the mouse-navigation property test.
* [temp-dirs-binary](temp-dirs-binary.md) — 3 pts: the `codeless`
  binary crate, about 75 files.
* [temp-dirs-rest](temp-dirs-rest.md) — 3 pts: eight smaller crates,
  about 45 files.
* [temp-dirs-guard](temp-dirs-guard.md) — 3 pts: the check in
  `cargo xtask ci`, the grep check, the panic test, and xtask's own
  tests (about 15 files). Last, after the four above.

The convention they share (`tempfile::TempDir`, static fixtures under
`CARGO_TARGET_TMPDIR`) is in [notes](notes.md), section "Temp
directories in tests (2026-12-09)". Two things changed from the
refinement above: `tempfile` is chosen over a helper of our own, and
the guard uses a private temp directory for the run instead of
counting `codeless-*` entries in the shared one.
