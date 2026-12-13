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

## As built

* **Helper:** `crates/pathlamp/tests/common/mod.rs` has
  `scratch(prefix, below)`: a `tempfile` directory named `prefix` and 4
  random characters, which also asserts that the longest socket
  `below` it (`/run/pathlamp/t1.sock`) is shorter than 103 bytes on a
  macOS runner (`/private/var/folders/xx/<30>/T` = 56, `/xt-<8>` = 12,
  `/<dir name>`, `below`). The assertion judges by the name length, so
  it fails on Linux too, in the test that makes the directory.
  `assert_fits` does the same for a directory made elsewhere (the git
  sandboxes). `scratch_socket_len.rs` tests the computation (the 98
  bytes of agent-recipe, the 101 of the longest scratch directory, and a
  too long prefix refused).
* **Git sandboxes:** `fresh_dir` of `pathlamp-core/tests/git_support`
  made `pathlamp-git-<name>-<6>`, 123 to 134 bytes in the five git
  binary tests; it is now `pg-<first 3 of name>-<4>`.
* **"Exited early":** `common::stderr_to` and `assert_running` (and
  `assert_running_piped` for a piped stderr, in session_names) keep the
  server's stderr in `server.stderr` beside the scratch directory and
  show it with the exit status and the socket path with its length, in
  every test that waited for the socket and checked for an early exit.
* **Renamed to fit:** session `follow-mode` to `follow`, `changes` to
  `chg`, mux-smoke's `smoke` to `sm`, session_names' project folder
  `my project` to `a b` (still sanitised to `a-b`), prefixes `cl-chg-`,
  `cl-edrl-`, `cl-fol-`, `cl-mux-<kind>-`, `cl-sn-` shortened.
* **Table** (macOS runner under `cargo xtask ci`: 68 bytes before the
  directory name, then `/<prefix><random>` and `below`; before = old
  prefix and 6 random characters; 103 is the longest macOS accepts, so
  the 12 at exactly 103 passed and the 12 above it failed):

| File | Below the scratch directory | Before | After |
|---|---|---|---|
| changes | /run/pathlamp/changes.sock | 108 | 98 |
| editor_reload | /run/pathlamp/edr1.sock | 106 | 100 |
| follow_mode | /run/pathlamp/follow-mode.sock | 112 | 101 |
| mux_smoke | /run/pathlamp/smoke.sock | 112 | 100 |
| send_ui | /run/pathlamp/su1.sock | 104 | 102 |
| session_names | /run/pathlamp/my-project-20.sock | 113 | 101 |
| user_foreground | /run/pathlamp/fg1.sock | 104 | 102 |
| git_blame (`pathlamp-git-bin-blame-outside-status-`) | /run/pathlamp/t1.sock | 134 | 101 |
| git_diff, git_marks, git_status | /run/pathlamp/t1.sock | 123 | 101 |
| git_show | /run/pathlamp/t1.sock | 121 | 101 |
| editor, follow_recipe, open_with, results_enter, search_files, send, stdin_idle_producer, stdin_streaming, sym_calls, sym_definition, sym_index, user_commands | /run/pathlamp/<1-4>.sock | 103 | 101 (hooks, preview, reload, search_tree: 102 to 100) |
| agent_recipe (fixed in agent-recipe-macos) | /run/pathlamp/ar1.sock | 104 | 98 |
| clip, clip_both, clip_native, clip_policy, ctl, dir_sibling, external_policy_pin, outline_without_colour_stable, search_headings_ctl, serve, socket_for_programs | /pathlamp/<2-4>.sock (no `run`) | 96 to 101 | 94 to 99 |

  24 of 36 files were at or over 103 (12 over); all are now at most 102.
* The tick of the criteria waits for a green `macos` job on GitHub.
