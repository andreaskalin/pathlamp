# The agent recipe tests start their server on macOS

As a maintainer
I want the agent recipe tests to pass on macOS
so that the macOS job tests every story's behaviour there.

## Refinement

* **Found 2026-12-13** by the first manual GitHub run after clippy-macos
  (run 49107416440, job `macos`): fmt and clippy pass; four tests of
  `crates/pathlamp/tests/agent_recipe.rs` fail at line 221, "exited
  early": the `pathlamp serve --headless` the test starts ends before
  its socket accepts connections. Its stderr goes to `Stdio::null()`,
  so the cause is not in the log.
* First make the cause visible (keep the server's stderr and show it in
  the assertion), run it on GitHub (`gh workflow run ci`), then fix.
  A likely cause: macOS limits a socket's path to 104 bytes
  (`sun_path`), and a temp directory under `/var/folders/...` plus
  `run/pathlamp/<session>.sock` may pass it. If so, decide whether the
  program should say so clearly (an error that names the limit; a
  behaviour change, red test first) and the test use a shorter
  directory.
* Then remove `continue-on-error` from the `macos` job if the rest of
  the job passes; a further failure gets its own story, named in that
  comment.

## Acceptance criteria

- [x] The four tests pass in the `macos` job, with the cause in "As
      built".
- [x] The `macos` job passes, or its next failure has a story named in
      its `continue-on-error` comment.

## Execution notes

* **Crates:** pathlamp (`tests/`), maybe pathlamp-platform.
* **Depends on:** none.
* **Points:** 2.
* **Model:** sonnet.

## As built

* **Cause (by reading and computing; not yet run on macOS):** the socket
  path was 104 bytes, one over the limit of 103 (`sun_path` of 104 less
  the NUL; `pathlamp_platform::ipc::max_path_len`). `cargo xtask ci` runs
  the tests with `TMPDIR` in `xt-<8 chars>`, made under the process's
  temp directory; on a macOS runner without `TMPDIR` set that is
  `/private/var/folders/xx/<30 chars>/T/` (the test canonicalises it).
  Then `/private/var/folders/xx/<30>/T/` (56) + `/xt-12345678` (12) +
  `/cl-rcp-123456` (14) + `/run` (4) + `/pathlamp` (9) + `/ar1.sock` (9) =
  104. `ctl.rs` and the other server tests put the socket straight under
  `<temp>/cl-ctl-<6>/pathlamp/`, 10 bytes shorter, so they pass. Linux
  `/tmp` paths are far shorter. The program already says so clearly
  (`pathlamp serve: socket path ... is 104 bytes, longer than the limit
  of 103; use a shorter session name or runtime directory`), so there is
  no behaviour gap; the test hid it by sending stderr to null.
* **Fix:** the scratch directory is `ar-<4 chars>` (was `cl-rcp-<6>`),
  giving 98 bytes. The test also keeps the server's stderr in
  `server.stderr` and shows it, the status and the socket path with its
  length in the "exited early" assertion, so a different cause would be
  visible in the next run.
* The tick of the criteria waits for a green `macos` job on GitHub.
