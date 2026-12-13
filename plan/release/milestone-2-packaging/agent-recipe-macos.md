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

- [ ] The four tests pass in the `macos` job, with the cause in "As
      built".
- [ ] The `macos` job passes, or its next failure has a story named in
      its `continue-on-error` comment.

## Execution notes

* **Crates:** pathlamp (`tests/`), maybe pathlamp-platform.
* **Depends on:** none.
* **Points:** 2.
* **Model:** sonnet.
