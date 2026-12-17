# One write's burst of events is one change on macOS

As a reader on macOS
I want a file I just opened not to reload for a write it already shows
so that my selection and place survive opening a file an agent wrote.

## Refinement

* **Found 2026-12-17** in GitHub run 49988679302 on `main` (24ca6b63),
  job `macos`: `crates/pathlamp/tests/send_ui.rs`
  `with_two_tools_panes_set_the_last_send_decides_the_next` (line
  182): `user.send` answered `sel.none`, the selection set before it
  was gone. Probable cause (investigated, not proven by the log): a
  reload. `doc.reload` raises the revision even for identical text
  (`crates/pathlamp-core/src/commands/open.rs`, about line 256), and a
  new revision clears the selection (`crates/pathlamp-tui/src/view.rs`,
  about lines 1823 and 1848).
* **Why the reload:** notify 8's FSEvents backend turns one FSEvents
  record into one event per flag (`fsevent.rs`, about lines 95-243 and
  580): a new file written carries created, metadata and data flags,
  so three events. watch-setup-events-macos drops only the FIRST event
  after the watch whose stamp is unchanged and then uses up the
  record, so the second event of the same burst reloads. (Before that
  story the burst reloaded too: a latent race, not a regression.)
* **Fix:** the record of the file as read (watch-stamp-as-read) drops
  every event whose stamp still equals it during a short grace after
  the watch begins (FSEvents' delivery delay; one debounce window or
  a measured bound, said in the code). The record is spent at the
  first event whose stamp differs, or when the grace ends; after that
  every event is reported as before. The same-size-rewrite risk stays
  confined to that grace.
* **Confirm on the runner:** the send_ui test can read `doc.info`'s
  `revision` before its last send (2 means a reload happened); and/or
  a `pathlamp-fs` test that counts the raw events for a new file
  written then watched.

## Acceptance criteria

- [ ] Unit tests of the decision (red first): several events with the
      read stamp within the grace are all dropped; an event with a new
      stamp is reported and spends the record; an event with the read
      stamp after the grace is reported.
- [ ] `send_ui` and `watch.rs` pass in the `macos` job.

## Execution notes

* **Crates:** pathlamp-fs. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
