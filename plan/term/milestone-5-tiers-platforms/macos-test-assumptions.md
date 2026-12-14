# The tests stop assuming Linux on macOS

As a maintainer
I want the tests to stop assuming Linux paths and programs
so that the `macos` CI job shows real macOS bugs, not test mistakes.

## Refinement

* **Found 2026-12-13** in GitHub run 49141697471 (job `macos`). The
  run's failures are sorted by cause in this milestone's
  [notes](notes.md) ("GitHub run 49141697471"). This story takes the
  causes that are wrong assumptions in the tests or in xtask, not in
  pathlamp. The watcher goes to release 2's
  [changes-on-macos](../../release/milestone-2-packaging/changes-on-macos.md).
  `pbcopy` and the PTY harness go to [macos](macos.md).
* **`/var` is a link to `/private/var`.** A temporary directory is
  under `/var/folders/…`, but pathlamp reports the canonical path
  (`/private/var/folders/…`). Tests that compare the two fail:
  `crates/pathlamp/tests/file_list.rs` (3 tests),
  `crates/pathlamp/tests/render_hyperlinks.rs` and
  `crates/pathlamp-tui/tests/hyperlinks.rs` (the `file://` URI), the
  `mouse_follow` test of pathlamp-tui, and xtask's `checks` test (a
  linked worktree's `.git` file). The fix belongs in the tests:
  canonicalise the temporary directory before building the expected
  value. pathlamp stays as it is.
* **`setsid` does not exist on macOS.** `cargo xtask scripts` cannot
  start: "cannot start bash under setsid: No such file or directory".
  This breaks the scripts tests of xtask and its own bin tests. Start
  a new session another way on macOS (`setsid()` from the child
  before exec, through the code xtask already has), or skip `setsid`
  when it is missing. The implementer chooses and writes the choice
  down here.
* **`/bin/true` does not exist on macOS** (it is `/usr/bin/true`).
  `crates/pathlamp-tui/tests/external_policy_results.rs` and
  `suspend_without_a_terminal_is_1006_even_without_job_control` (exit
  `NotFound`) name absolute paths. Look the program up on `PATH`, or
  use `sh -c true`.
* **BSD `man` has no `--` options.**
  `every_page_renders_with_man_and_no_warnings`
  (`crates/pathlamp/tests/man_and_completions.rs`) fails with "man:
  /usr/bin/man: illegal option -- -". Use options that both `man`s
  accept, or `mandoc -T lint` where available. Skipping the test on
  macOS is acceptable if no portable form exists: say so here.
* **Socket paths over 103 bytes.** A test in `pathlamp-rpc`'s `server`
  tests (`shutdown_returns_when_the_socket_file_was_replaced…`) gets
  `PathTooLong` under the runner's long `$TMPDIR`. Use a shorter
  temporary root for that test, as server-tests-macos did for the
  others.
* **Out of scope:** anything that fails because pathlamp behaves
  wrongly on macOS. If one of the causes above turns out to be that,
  stop and report it as a bug story.

## Adjusted (2026-12-14, against the code)

* The named places exist as described: `xtask/src/scripts.rs:112`
  starts `setsid` by name; `man_and_completions.rs:159` passes
  `--warnings -l`; the rpc test uses `runtime_dir("replaced")`.
* `/bin/sh` is started by absolute path in many tests. It exists on
  macOS, so it stays; only Linux-only paths (`/bin/true`, `/bin/mv`,
  `/bin/cat` where macOS has them elsewhere, `/usr/bin/…` that macOS
  lacks) are in scope. `pathlamp-ext`'s `declare` tests only parse the
  string `/bin/true` and never start it: out of scope.
* `setsid` is also started by name in `crates/pathlamp/tests/run.rs`
  (around line 791) and `crates/pathlamp-core/tests/user_foreground.rs`
  (around line 260). Run 49141697471 did not list them; check whether
  they skip without `setsid`, and treat them like the xtask case if not.
* No contract changes, no split roles. Files: the tests named above,
  `xtask/src/scripts.rs`, the xtask tests.

## Choices (implementation, 2026-12-14)

* **`setsid`:** where `setsid` is not on `PATH` (macOS), perl starts
  the program in a new session (`perl -MPOSIX -e 'POSIX::setsid();
  exec @ARGV'`; perl ships with macOS). A test crate cannot call
  `setsid(2)` without `cfg(unix)` or a libc dependency. Used by xtask's
  `scripts` (`session_starter`) and by the two tests that run without a
  controlling terminal (`run.rs`, `user_foreground.rs`); they no longer
  skip. Checked on Linux with `setsid` hidden from `PATH`.
* **`man`:** `--warnings` and `-l` are man-db's and BSD `man` has no
  equivalent, so the test skips (with a message) where `man --version`
  fails. No red test is possible on Linux.
* **`/var`:** tests now reach their files through a symbolic link, as
  `/var` is one on macOS, and compare canonical paths. The `mouse_follow`
  test of pathlamp-tui has no path comparison: it fails on macOS because
  `user.follow start` needs the watcher (1004 `changes.unwatchable`), so
  it belongs to changes-on-macos.
* **Socket path:** `server.rs`'s `socket()` helper asserts the path fits
  under a macOS-length temporary directory (60 bytes).

## Acceptance criteria

- [x] The tests named above compare canonical paths, and pass on
      macOS and Linux.
- [x] `cargo xtask scripts` runs its scripts on macOS, and its tests
      pass there.
- [x] No test starts `/bin/true` or another program by a Linux-only
      absolute path. A grep in the story's review shows this.
- [x] The man page test passes on macOS, or is skipped there with the
      reason in a comment and here.
- [x] The `server` socket test passes on macOS.
- [x] `cargo xtask ci` still passes on Linux.

## Execution notes

* **Crates:** pathlamp (tests), pathlamp-tui (tests), pathlamp-rpc
  (tests), xtask (scripts, tests).
* **Depends on:** none. Can run before changes-on-macos and macos.
* **Points:** 3.
* **Model:** sonnet.
* **How to check:** only the GitHub `macos` job can show it passes.
  Start it on demand (`gh workflow run ci -R andreaskalin/pathlamp`)
  after merging, and read that job's list of failed tests.

**On GitHub (run 49359144239, 2026-12-14):** the `macos` job went from
32 failing executables to 23. Gone: the hyperlink tests, xtask's
`checks` and scripts, the policy tests, the man page test, the socket
test, the `run` suspend test. Left of this story's list: `mouse_follow`
(the watcher, changes-on-macos) and one `file_list` test of another
cause. Found by the same run, new: macos-tests-second-pass in release 2.
