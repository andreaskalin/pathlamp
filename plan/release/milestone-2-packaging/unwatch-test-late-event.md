# The unwatch test does not see the write made before its watch

As a developer
I want the test of `unwatch` to ignore events from its own setup
so that FSEvents' late delivery is not a red job.

## Refinement

* **Found 2026-12-17** in GitHub run 50036947085 on `main` (c2c480c2),
  job `macos`: `crates/pathlamp-fs/tests/watch.rs`
  `an_unwatched_file_is_no_longer_reported`: "unexpected report" of
  `b.md`, the file still watched, which the test had not yet changed.
  The same commit passed in run 50277223886.
* **Probable cause (from the code, not reproduced):** the test writes
  `b.md` and watches it at once with a plain `watch`. FSEvents can
  deliver that write's event after the watch began. A plain watch of a
  file modified less than 2 s ago keeps no record (`initial_record` in
  `crates/pathlamp-fs/src/watch.rs`, the closed gap of
  watch-event-burst), so the event is reported, by design.
* **Fix:** the test watches both files with `watch_as_read`, as the
  core does for a file it has read: an event for unchanged content is
  then dropped. What it asserts about the unwatched file is unchanged.

## Acceptance criteria

- [x] The test uses `watch_as_read`, and still fails when `unwatch`
      does nothing (scratch change, reverted).
- [x] `watch` passes in the `macos` job of the next CI run.

## Execution notes

* **Crates:** pathlamp-fs (tests only; `xtask red --allow-none`).
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-19)

Cause confirmed on Linux by simulation: a scratch thread in
`watch_since` that sends the path 50 ms after the watch, as FSEvents'
late event would. The test failed with the runner's message, and so did
two more with the same setup:
`a_write_made_just_before_the_watch_is_not_reported` and
`other_files_in_the_directory_are_not_reported`. All three now watch
through a helper, `watch_as_written`, over `watch_as_read`: 3 of 3 runs
pass with the simulated event, 20 of 20 without. With an `unwatch` that
does nothing `an_unwatched_file_is_no_longer_reported` still fails. The
scratch changes are reverted.

## Verified (2026-12-19)

GitHub run 50495106883 on `main` (fb6b4a23): the test passed in `macos`,
`linux-glibc` and `linux-musl`; every other job passed. The run failed on
one other test (cursor-definition-index-race). Ticked.
