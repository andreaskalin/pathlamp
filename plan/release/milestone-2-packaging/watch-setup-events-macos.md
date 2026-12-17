# A write made before a watch starts is not reported on macOS

As a reader on macOS
I want a file to be reported only for changes after it is watched
so that opening a file just written by an agent does not reload it
for nothing, and the watch tests hold.

## Refinement

* **Found 2026-12-17** by GitHub run 49880498835 on `main` (job
  `macos`): `crates/pathlamp-fs/tests/watch.rs`
  `an_unwatched_file_is_no_longer_reported` (line 159, in `quiet`)
  got a report of `b.md`, the file still watched, while it waited for
  silence after writing the unwatched `a.md`. `a.md` was never
  reported, so `unwatch` worked.
* **Suspect:** FSEvents (P101) delivers the event of the setup write
  `write(&other, "b\n")`, made just before `watcher.watch`, after the
  watch began. The other tests in `watch.rs` that write and then watch
  at once (`a_write_to_a_watched_file_is_reported_with_its_path`,
  `other_files_in_the_directory_are_not_reported`,
  `two_files_changed_in_one_window_are_one_report_of_both`) can flake
  the same way.
* **Choose after reading the watcher:** either the watcher drops
  events from before the watch (FSEvents event ids, or a file's
  modification time against the watch's start), which is the product
  behaviour the story asks for; or, if that cannot be done reliably,
  the tests wait out the settle time before watching and the
  docs say a change just before opening may be reported once. Report
  the choice in the as-built notes.

## Acceptance criteria

- [x] A test that writes a file, watches it at once and expects no
      report for that write fails on macOS before the change (red
      proof: one CI run of the red commit) or, on the second route,
      the four tests settle before watching.
- [x] `watch.rs` passes in the `macos` job.

## Execution notes

* **Crates:** pathlamp-fs. **Split roles** (P100) on the first route.
* **Points:** 2. **Model:** sonnet.

## As built (2026-12-17)

- `Watcher::watch` records a `Stamp` (modification time and length from
  `std::fs::metadata`, or none if the file does not exist) for the file.
  `unwatch` removes the record; watching again records afresh.
- `is_stale` is true only when both stamps exist and are equal.
- The thread compares the record only for the first event it sees for a
  path after the watch (`first_event_is_stale`): a stale event is dropped,
  and either way the record is used up, so every later event is reported
  with no comparison.
- Why first event only: a comparison kept for the file's whole life would
  silently drop a real same-size rewrite within one modification-time
  tick (coarse on some file systems), and a reader would then see stale
  content. Restricting it to the event of the setup write keeps that risk
  to the moment of opening.
- Remaining risk: a same-size rewrite within one modification-time tick
  of the watch is dropped, if it is the first event for that file.
- The red proof of `a_write_made_just_before_the_watch_is_not_reported`
  is still a macOS CI run (it passes on Linux).
* Orchestrator, 2026-12-17: route 1 narrowed to the first event after
  the watch (a comparison for the file's life would drop real
  same-size rewrites). `xtask red`: 1c272224 and c54bdaf4 red;
  `ci --affected` passed. Merged; ticked once a `macos` job runs
  `watch.rs` (the red proof of the integration test is that it was
  the failure of run 49880498835).

## Verified (2026-12-17)

GitHub run 49988679302 on `main` (24ca6b63), job `macos`: `watch.rs`
passes, with `a_write_made_just_before_the_watch_is_not_reported`; the
red proof is run 49880498835's failure of
`an_unwatched_file_is_no_longer_reported`. Ticked. The same run's
`send_ui` failure is watch-event-burst (one write is several notify
events), and the record now holds the stamp as read
(watch-stamp-as-read).
