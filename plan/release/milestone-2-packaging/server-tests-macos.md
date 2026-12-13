# Every test that starts a server runs on macOS

As a maintainer
I want the tests that start `pathlamp serve` to pass on macOS
so that the macOS job stops failing one test file per run.

## Refinement

* **Found 2026-12-13** by GitHub run 49125717616 (job `macos`, after
  bookmarks-state-macos): three tests of `crates/pathlamp/tests/changes.rs`
  fail at line 120, "the server exited early", with the server's stderr
  sent to `Stdio::null()`: the same pattern as agent-recipe-macos, where
  the socket path was 104 bytes against macOS's limit of 103 (`sun_path`
  is 104 bytes with its NUL). The program reports that clearly
  (`Error::PathTooLong` in `crates/pathlamp-rpc`); the tests hid it.
* **All at once, not one file per run:** about 30 test files in
  `crates/pathlamp/tests` start a server (`git grep -l '"serve"'`).
  For each, compute the socket path a macOS runner gets
  (`/private/var/folders/xx/<30>/T` = 56 bytes, then xtask's `xt-<8>`,
  the test's scratch prefix, the runtime directory, `pathlamp/`,
  `<session>.sock`), and fix every one at or over 103: shorter scratch
  prefixes, or one shared helper in `tests/common` that builds a short
  runtime directory (preferred, if the tests can share it). Every
  "exited early" assertion keeps the server's stderr and shows it.
* `cargo test` stops at the first failing binary: the next macOS
  failure gets its own story, named in the `macos` job's
  `continue-on-error` comment.

## Acceptance criteria

- [ ] Every server test's socket path on a macOS runner is computed
      under 103 bytes (a test of the helper, or a table in "As built"),
      and every "exited early" assertion shows the server's stderr.
- [ ] The `macos` job passes the tests that start a server; it passes,
      or its next failure has a story named in its `continue-on-error`
      comment.

## Execution notes

* **Crates:** pathlamp (`tests/`).
* **Depends on:** none.
* **Points:** 3.
* **Model:** sonnet.
