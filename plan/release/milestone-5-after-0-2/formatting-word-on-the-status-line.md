# The status line says that a large JSON file is being formatted

As a reader who opens a large JSON or XML file
I want to see that its rows are being made
so that I do not take the text as it is written for all there is.

## Refinement

* **Split 2026-12-28 from large-file-parsed-beside-the-loop** (P128 in `docs/decisions.md`): today nothing is said while the job `doc.format` makes the rows (`format_pending` in `crates/pathlamp-tui/src/format.rs`).
* **Settled:** `formatting…`, with the ellipsis of the glyph set, among the words left of the position in `crates/pathlamp-tui/src/status.rs`, after `indexing…`. It is there while the area's document waits for its rows, whether `=` or `format.auto` asked. The words go first when there is no room, as today.

## Acceptance criteria

- [ ] A large JSON, JSON Lines and XML file say `formatting…` until their rows are there, and then no more, without a key; a cancelled or failed job takes the word away.
- [ ] Another document shown meanwhile does not say it.
- [ ] A message and the pending keys are never cut for it, at 80 columns and in a narrow window.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet, both.
