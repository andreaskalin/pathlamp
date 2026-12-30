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

- [ ] Two writes to different places, told as one change or with the second told late: following ends at the line of the last text, and `user.changes` has that line.
- [ ] A change is still told once, and no reload is added for a file that changed once.

## Execution notes

* **Crates:** pathlamp-core.
* **Points:** 2. **Model:** sonnet.
