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

- [ ] The test uses `watch_as_read`, and still fails when `unwatch`
      does nothing (scratch change, reverted).
- [ ] `watch` passes in the `macos` job of the next CI run.

## Execution notes

* **Crates:** pathlamp-fs (tests only; `xtask red --allow-none`).
* **Points:** 1. **Model:** sonnet.
