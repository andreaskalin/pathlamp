# The status line says that a large JSON file is being formatted

As a reader who opens a large JSON or XML file
I want to see that its rows are being made
so that I do not take the text as it is written for all there is.

## Refinement

* **Split 2026-12-28 from large-file-parsed-beside-the-loop** (P128 in `docs/decisions.md`): today nothing is said while the job `doc.format` makes the rows (`format_pending` in `crates/pathlamp-tui/src/format.rs`).
* **Settled:** `formatting…`, with the ellipsis of the glyph set, among the words left of the position in `crates/pathlamp-tui/src/status.rs`, after `indexing…`. It is there while the area's document waits for its rows, whether `=` or `format.auto` asked. The words go first when there is no room, as today.

* **Found 2026-12-28 by the test writer, and taken in here:** a job `doc.format` that is cancelled or fails is started again at the next turn of the loop (`refresh` in `crates/pathlamp-tui/src/format.rs`, `known` in `crates/pathlamp-core/src/format.rs`), so `job.cancel` has no effect and
  one that fails each time would run for ever. Settled, as P128 has it for the parsing: the same text (revision and `format.max_line`) is not tried again by itself; the area stays as written and waits no more. `=`, an option that changes, a reload and a new opening try once more.
  A job that is cancelled because the text or the cap is another now is followed by a new one, as today. The message line tells of a failure when the reader asked with a key (`crates/pathlamp-tui/src/failed_jobs.rs`), not when `format.auto` did.
* **Corrected 2026-12-28:** a JSON Lines file never has a job, whatever its size; its plan is made on the spot and stores nothing for a line. So it never says the word.

## Acceptance criteria

- [ ] A large JSON and XML file say `formatting…` until their rows are there, and then no more, without a key. A JSON Lines file and a small file never say it.
- [ ] A cancelled or failed job takes the word away; `view.info` does not say that rows are awaited, and no other job is started however often the loop turns. `=`, a reload and a new opening start one more.
- [ ] Another document shown meanwhile does not say it.
- [ ] A message and the pending keys are never cut for it, at 80 columns and in a narrow window.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core. **Split roles** (P100).
* **Points:** 2 (1 before the finding). **Model:** sonnet, tests; opus, implementation.
