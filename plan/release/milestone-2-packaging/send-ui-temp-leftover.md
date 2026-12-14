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

- [x] The cause is named in "As built"; `send_ui.rs` run 50 times under
      the parallel runner's load leaves nothing in the temp directory.

## Execution notes

* **Crates:** pathlamp (`tests/`).
* **Points:** 2.
* **Model:** sonnet.

## As built

* **Cause.** A send runs its stub (`zellij`, `tmux`, ...) as a job,
  and a job leads a process group of its own (`pathlamp-platform`
  `spawn.rs`), so killing the headless server, as `Server::drop` did,
  does not end a stub the server started. A test that ends with a send
  it did not wait for (`a_dry_run_does_not_change_what_the_next_send_uses`
  ends with a real `user.send`, and the tmux adapter makes two calls)
  dropped the server while a stub was still running. The stub then
  created `calls/<n>.tmp` while `TempDir` was removing the scratch
  directory: `remove_dir_all` found the directory not empty, its error
  is ignored on drop, and `cl-sui-…` stayed. Not a product bug: pathlamp
  ends its jobs on `job.cancel`, which is what the fix uses.
* **Fix (tests only).** `Server::drop` cancels the jobs still running
  (`job.list`, `job.cancel`) and waits until the server has no child
  process left (`pgrep -P`), then kills the server. The last send of
  the dry-run test now waits for its calls (`seen_n(2)`).
* **Red.** `a_stub_still_running_when_the_server_is_dropped_is_ended_with_it`
  (a stub that sleeps one second, then writes into the scratch
  directory) fails before the fix and passes after it.
* **Reproduction.** The leftover itself did not reproduce: 250 runs of
  the old `send_ui` binary (batches of 5 and 25 at once, each with 8
  test threads, `nice -n 15`, CPUs 1-7 and 10-31, own `TMPDIR`) left
  nothing; after the fix 100 runs (batches of 10) left nothing. The race
  is a window of microseconds, so the red test shows the cause (the stub
  outliving the server) rather than the leftover.

**Orchestrator's note (2026-12-14):** the leftover itself could not be
reproduced (0 in 250 runs before the fix, 0 in 100 after), so the fix
is of the cause found by reading, shown red by a test that a stub
outlives the server. If a `cl-sui-…` leftover is seen again, this
cause was not the whole story: reopen as a new bug story.
