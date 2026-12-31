# Following goes on to the second of two quick writes

As a reader who follows an agent's changes
I want the viewer to end at the last change
so that I do not look at the first of two while the second is further down.

## Refinement

* **Found 2026-12-30** by the implementer of large-file-read-again, by reading, not in a run; as read, small files have it too, and before that story.
* Two writes come so close that the file watcher tells of the first after both reloads, or of both as one change: `line_of` in `crates/pathlamp-core/src/commands/changes.rs`
  gives a change that arrives within `HOLD` (1 s) of a reload the line of that reload. When the second text was read by a reload that no change is told with, its line is never told, and following stays at the first.
* **First a test that shows it**, for a small file and for a large one. If it cannot be shown, close the story with what was tried.
* Random walks with a twin are kept: `zz_feed.rs` and `zz_again.rs` of that story's review; ask the orchestrator for them.

## Acceptance criteria

- [x] Two writes to different places, told as one change or with the second told late: following ends at the line of the last text, and `user.changes` has that line.
- [x] A change is still told once, and no reload is added for a file that changed once.

## Execution notes

* **Crates:** pathlamp-core.
* **Points:** 2. **Model:** sonnet.

## As built (2026-12-31)

* The fault was real, and worse than it was read: following stayed at the first of two quick writes, or went to line 1 a second later.
* Each reload that the change feed notes has the stamp of the file (time of change and length) from before its read. A change told afterwards is in the text when the file still has that stamp, and is told at once; else it waits for a later reload. A reload that finds no changed line keeps the line of the one before, when that was not told or the stamp is the same. Where the time is of whole seconds (FAT, some network mounts), or no stamp is taken, the older rule holds.
* `red` proven for 493dcff9b, 9f5e5e569 and 5d8cbe87c.
* **Verified:** a fresh review in the real viewer with the system's watchers, 20 rounds each: appending, a formatter, and a `chmod` soon after a write no longer end at line 1 (on `main` 2, 1 and 15 of 20); no change lost, doubled or out of order in 465 random walks. Its two small findings and a third, older one are mended.
* **Known limits:** a `touch`, or the same bytes written again, still gives line 1, and so can a file that is removed and written anew; both are under "Bugs to triage".
