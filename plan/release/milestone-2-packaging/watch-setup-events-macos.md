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

- [ ] A test that writes a file, watches it at once and expects no
      report for that write fails on macOS before the change (red
      proof: one CI run of the red commit) or, on the second route,
      the four tests settle before watching.
- [ ] `watch.rs` passes in the `macos` job.

## Execution notes

* **Crates:** pathlamp-fs. **Split roles** (P100) on the first route.
* **Points:** 2. **Model:** sonnet.
