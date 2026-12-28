# A file that changes while its links are looked for gets its new links

As a reader of a file that an agent is writing
I want the paths and names in the new text to be links
so that I can follow them without opening the file again.

## Refinement

* **Found 2026-12-28** by the test writer of document-shared-with-the-view; older. When a markdown file is reloaded while the job that looks for links still works on the text before, the viewer shows no links that
  the new text has, until something asks `doc.links` again or the file changes once more.
* Cause, by reading: `start_detection` (`crates/pathlamp-core/src/commands/doc.rs`) does nothing while a job runs for the path, also when that job is of another revision; and the viewer asks once for each edition.
* **Settled:** when the job that ran was of an older revision, the ask that came meanwhile is carried out when it has ended (or at once, the old job being cancelled): the client need not ask again. A script that waits for
  `doc.links` with `complete: true` must not wait for ever. One job at a time for a path, as now; many reloads in a row start one more job and not one for each.
* `crates/pathlamp-tui/tests/document_shared_guards.rs` asks `doc.links` once more in that case, with a comment: that goes with this story.
* **Settled 2026-12-28, after the tests** (contract, the orchestrator):
  * The ask waits for the job that runs, which is not cancelled; so many reloads give one job more. Nothing starts when nobody asked after the reload, as today.
  * It is carried out for the text that is open when the old job has ended or was cancelled by the reader: the reader cancelled the look at the old text. A cancelled look at the new text is not started again.
  * It is carried out also when another document is current by then, but not when the document is closed, is no markdown any more, or `nav.implicit_links` is off.
  * A script learns of the end by `doc.finished` or `job.list`, and by `revision` for which text; in `docs/command-signatures.md`.

## Acceptance criteria

- [x] After a reload while the job is held at a gate, and the gate opened, the viewer shows the links of the new text with no further command; also after several reloads, and after a reload to a text without links.
- [x] As many jobs run as said above (counted).

## Execution notes

* **Crates:** pathlamp-core, perhaps pathlamp-tui. **Split roles** (P100). After document-shared-with-the-view (merged).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Verified

Merged 2026-12-28 (1273c877). Red proven: 4f8c279b (5 tests), 0ec76f8e (5), fa1a88fd, 181bbc34, 4ffa01f4, 7d7d8276. An index of symbols that comes while a job runs had the same gap and is mended with it. Read by the orchestrator, no review of its own: it goes to the daily one. Full `ci`: 13,931 passed, 0 failed.

Reviewed afterwards (opus, at a18844ec): no fault. 5,510 random walks of reloads, asks, cancels, failures, closes and options, 1,395 with an index that arrives meanwhile, 695 in the viewer with its colours; the same walks find the lost asks in the version before. An ask that waits costs every command 0.5 microseconds in a debug build, and nothing measurable when none waits. Seen and not traced: with the file watcher on, 11 of 322 walks in the viewer had one more highlighting job after everything was quiet, perhaps a reload of a file that `doc.reload` had just read.
