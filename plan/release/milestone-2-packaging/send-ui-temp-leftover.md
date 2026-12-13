# send_ui's tests leave nothing in the temp directory

As a maintainer
I want `crates/pathlamp/tests/send_ui.rs` to remove its scratch
directory every time
so that the temp-directory check never fails a run that passed.

## Refinement

* **Found twice on 2026-12-13**: the temp check reported one entry,
  `cl-sui-…` (send_ui's scratch prefix), in the `linux-no-tree-sitter`
  job of GitHub run 49125717616, and in the orchestrator's verification
  of runner-cargo-race (every test passed, 621 of 621). The second
  failure makes it a bug story (release 2's notes, "Known, not yet a
  story").
* Likely: a process the test starts (a viewer or a stub) still writes
  into the scratch directory, or holds a file there, after the
  `TempDir` is dropped, so the removal leaves a directory behind; or a
  panic path skips the drop. Find the order of teardown; the fix makes
  the test wait for its child to end before the directory goes (as the
  temp-dirs stories did elsewhere).
* Reproduce under load: the parallel runner (parallel-test-binaries)
  makes such races likelier.

## Acceptance criteria

- [ ] The cause is named in "As built"; `send_ui.rs` run 50 times under
      the parallel runner's load leaves nothing in the temp directory.

## Execution notes

* **Crates:** pathlamp (`tests/`).
* **Points:** 2.
* **Model:** sonnet.
