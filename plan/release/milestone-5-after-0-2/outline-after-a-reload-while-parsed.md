# The outline of a source file comes after a reload too

As a script, or a reader without colours, that asks for the outline of a file an agent is writing
I want the outline of the new text to come when it is ready
so that one ask is enough.

## Refinement

* **Found 2026-12-28** beside links-after-a-reload-while-looked-for, and measured in a session with a loop: `doc.open` of a large `.rs` file, `doc.outline` (which starts `doc.highlight`), `doc.reload` with another text while that job runs, `doc.outline`
  once: when all jobs have ended the outline is still `complete: false` without headings, and `sym.upgraded` does not come for the new text. The next ask starts the job.
* Cause: `extract` in `crates/pathlamp-core/src/commands/sym.rs` does nothing while a job runs for the path, also one of an older revision. A viewer with colours starts a job of its own, which cancels the old one; one without colours may have the fault.
* **Settled:** what the old job makes is of no use after a reload, so the ask cancels a highlighting job of an older revision and starts one for the new text. A job of the same revision goes on. A job that the reader cancelled is not started again
  for the same text by every ask, as today. Not at the reload itself, where nobody may want an outline.

## Acceptance criteria

- [x] In a session with a loop, `doc.outline` and `sym.outline` asked once after a reload while the old job is held at a gate: the outline of the new text is there when the jobs have ended, and `sym.upgraded` came for it; also after three reloads in a row.
- [x] In a viewer without colours the outline pane shows the headings of the new text with no further command.
- [x] At most one highlighting job runs for a document at a time; one of the same revision is not started twice.

## Execution notes

* **Crates:** pathlamp-core; a test in pathlamp-tui. **Split roles** (P100). After links-after-a-reload-while-looked-for.
* **Points:** 1. **Model:** sonnet, both.

## Verified

Merged 2026-12-28 (1273c877). Red proven: 5658ab30 (7 tests). The viewer without colours did not have the fault; two guards hold that. Read by the orchestrator, no review of its own: it goes to the daily one. Full `ci`: 13,931 passed, 0 failed.

Reviewed afterwards (opus, at a18844ec): no fault. 5,510 random walks of reloads, asks, cancels, failures, closes and options, 1,395 with an index that arrives meanwhile, 695 in the viewer with its colours; the same walks find the lost asks in the version before. An ask that waits costs every command 0.5 microseconds in a debug build, and nothing measurable when none waits. Seen and not traced: with the file watcher on, 11 of 322 walks in the viewer had one more highlighting job after everything was quiet, perhaps a reload of a file that `doc.reload` had just read.
