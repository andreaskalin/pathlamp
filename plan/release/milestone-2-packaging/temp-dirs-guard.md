# A check that the tests leave nothing in the temp directory

As a maintainer, and as the owner of the machine the tests run on
I want `cargo xtask ci` to fail when a test leaves anything in the temp
directory
so that the pile of directories in `/tmp` cannot grow back unnoticed.

## Refinement

* **Split from** [test-temp-dirs](test-temp-dirs.md) on 2026-12-09.
  This is the guard against a relapse, and the last of the five: it
  can only pass when the four conversion stories are merged.
* **A private temp directory, not a count in `/tmp`.** The parent
  story proposed counting `codeless-*` entries in the temp directory
  before and after the test step. That count is fooled by another run
  or another user on the same machine. Instead: xtask makes a new
  private directory for the run, runs the `ci` test step with
  `TMPDIR`, `TMP` and `TEMP` pointed at it, and afterwards fails if
  the directory holds any entry, listing what is left. Then it removes
  the directory, on a pass and on a failure. The directory's name is
  not `codeless-<digits>` (that is the socket directory of running
  viewers).
* **A grep check:** no file under `crates/*/tests` or `xtask/tests`
  calls `std::env::temp_dir()` or names `/tmp`. A file that must name
  one (a test of the socket-directory fallback, say) is listed by name
  in the check, each with its reason; the list is short and in one
  place.
* **A test of the convention:** a `TempDir` made as the convention
  says is removed when the closure holding it panics
  (`std::panic::catch_unwind`).
* **xtask's own tests:** the files in `xtask/src` and `xtask/tests`
  (about 15) that make a temp directory and leave it are converted as
  in the other stories. xtask's runtime directories that already
  clean up (the hostile home of `ci`, `red` and `stress`) are
  production code and stay.
* **How:** the shared convention in [notes](notes.md), section "Temp directories in tests (2026-12-09)".
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [x] The `ci` test step runs with `TMPDIR`, `TMP` and `TEMP` set to a
      private directory xtask made for the run; a test proves the
      variables reach the test command.
- [x] When an entry is left in that directory after the test step, the
      run fails and names every entry left; when none is left, it
      passes (tests of the check with a directory holding an entry,
      and an empty one).
- [x] The private directory is removed after the check, on a pass and
      on a failure, and its name does not match `codeless-<digits>`.
- [x] A file under `crates/*/tests` or `xtask/tests` that calls
      `std::env::temp_dir()` or names `/tmp` fails the check, which
      names the file and the line; a file on the exception list does
      not (tests with fixture trees).
- [x] A `TempDir` made by the convention is removed when the closure
      holding it panics (a test with `catch_unwind`).
- [x] xtask's own tests leave nothing: `cargo test -p xtask` with
      `TMPDIR` pointed at a new empty directory leaves it empty.
- [x] `cargo xtask ci` passes on main with the four conversion stories
      merged: nothing is left in the private directory.

## Execution notes

* **Files:** `xtask/src` (the `ci` task, a new check module),
  `xtask/tests`, `xtask/Cargo.toml` (`tempfile` as a dev-dependency,
  or an ordinary one if the check uses it for the private directory).
* **Depends on:** [temp-dirs-core](temp-dirs-core.md),
  [temp-dirs-tui](temp-dirs-tui.md),
  [temp-dirs-binary](temp-dirs-binary.md) and
  [temp-dirs-rest](temp-dirs-rest.md), all merged; and
  [ptytest-replacement-char](ptytest-replacement-char.md), whose bug a
  private temp directory of the wrong length triggers every time.
* **Real red commits:** one per group of criteria (the private
  directory and its check; the grep check; the panic test may be
  green at once, since it tests `tempfile`: put it in the commit of
  the check it belongs to). `cargo xtask red main..<branch>`.
* **Things to watch, and report if they bite:**
  * The hostile home xtask makes for the run lies in the temp
    directory. Either it stays outside the private directory, or it
    is removed before the listing; it must not fail the check.
  * A Unix socket path is at most about 100 bytes. A private
    directory with a long name can push a test's socket path over it;
    keep the name short.
  * A test that makes the production socket fallback
    (`<temp>/codeless-<uid>`) shows up in the listing. That is a
    finding for temp-dirs-binary (the test sets `XDG_RUNTIME_DIR`),
    not an exception in the check.
  * `ci` has other steps (clippy, docs, `cargo deny`). Only the test
    step is checked; say in "As built" what the others write to the
    temp directory, if anything.
* Run cargo as `nice -n 15 taskset -c 0-7,10-31`.

## As built

* 2026-12-09, branch temp-dirs-guard (sonnet). `xtask/src/tempguard.rs`:
  `ci` makes a private `tempfile::TempDir` named `xt-` and 8 random
  characters (`/tmp/xt-XXXXXXXX`: short, fixed in length, never
  `codeless-<digits>`); `cargo_command` sets `TMPDIR`, `TMP` and
  `TEMP` to it on the `test` command only. After the whole run, on a
  pass and on a failure, `PrivateTemp::finish` lists what is left,
  removes the directory, and fails `ci` naming every entry.
* xtask's own environment is unchanged, so its hostile home and the
  runtime directories of `scripts` and `docs` (production code that
  cleans up) stay outside the private directory. The other steps run
  with the normal temp directory; what they write there was not
  measured.
* `xtask/src/temp_grep.rs`, the new `ci` step `temp-grep` after
  `test`: no `.rs` file under `crates/*/tests` or `xtask/tests` names
  `temp_dir()` or `/tmp`, naming file and line. One exception:
  `crates/codeless/tests/startup_budget.rs`, which asserts that the PTY
  harness's home lies in the temp directory (a read-only check).
  `send.rs` and `send_ui.rs`'s string-only kitty addresses became
  `unix:/nonexistent/...`.
* The panic test (`catch_unwind`) is in `tempguard.rs`. xtask's own
  tests use `tempfile`; only `xtask-ack-*` (licences) and
  `xtask-docs-cfg-*` had leaked.
* `cargo xtask ci` on the branch with every conversion merged passed
  with nothing left; `cargo xtask red`: 2 of 2 red commits red.
