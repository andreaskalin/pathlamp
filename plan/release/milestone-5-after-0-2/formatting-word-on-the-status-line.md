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

- [x] A large JSON and XML file say `formatting…` until their rows are there, and then no more, without a key. A JSON Lines file and a small file never say it.
- [x] A cancelled or failed job takes the word away; `view.info` does not say that rows are awaited, and no other job is started however often the loop turns. `=`, a reload and a new opening start one more.
- [x] Another document shown meanwhile does not say it.
- [x] A message and the pending keys are never cut for it, at 80 columns and in a narrow window.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core. **Split roles** (P100).
* **Points:** 2 (1 before the finding). **Model:** sonnet, tests; opus, implementation.

## Verified

Merged 2026-12-28 (4cea5b6f, with formula-speed of the 0.4 session). Red proven: fd511dfc (7 tests), b9da600e (5), 78845515 (2), d3196352 (2), 8a7924f4 (3), 9141fddc (2), f25ddd67 (4). `Session::format_ended` in `crates/pathlamp-core/src/format.rs` says that the job for this text and cap ended without rows; the viewer asks it before it asks for the rows again. `follow_auto`, which runs at every turn, was a second place that started jobs again.
Going to another document and back counts as a new opening and tries once more. `docs/command-signatures.md` says what `view.format` answers after such a job. Full `ci` at 269ea3a5: 14,071 passed, 0 failed; three stress rounds on one CPU passed.
