# A data file stays as it was shown when I come back

As a reader of JSON and XML
I want `=` to hold for the file until I press it again
so that a look at the help or at another file does not undo it.

## Refinement

* Wanted by Andreas on 2026-12-26 (P122), for markdown and data alike.
  markdown-as-written makes the memory of the choice, by document; this story
  uses it for `json`, `jsonl` and `xml`.
* `format.auto` says how a file is shown the first time. After that the
  choice made with `view.format` holds, on or off, until it is changed: also
  over the help, another document and back, and a close. Not after quitting.
* A file that nobody has pressed `=` on has no choice: it follows
  `format.auto`, also when that option changes meanwhile.
* **Contract** (the orchestrator, before the tests): `view.format` in
  `docs/command-signatures.md`, "the choice is kept while the same document is
  shown", and `docs/user-guide.md`, "showing another file starts again".

## Acceptance criteria

- [x] A JSON, a JSON Lines and an XML file that `=` was pressed on is shown as
      it was left after the help, after another document and back, and after
      a close, on its place; with `format.auto` on and off, formatted and as
      written.
- [x] A large file whose plan is made by a job is formatted again when one
      comes back, without another `=`; the job is not started twice.
- [x] A file that has become invalid meanwhile is shown as written, with the
      reason; the choice holds and it is formatted when it is valid again.
- [x] A file without a choice follows `format.auto`.

## Execution notes

* **Crates:** pathlamp-tui, docs.
* **Tests that change**, by the test writer:
  `the_choice_holds_across_a_reload_and_ends_when_another_document_is_shown`
  in `format_command.rs`.
* **Depends on:** markdown-as-written.
* **Commands:** `view.format`.
* **Split roles** (P100).
* **Model:** opus.

**Verified** 2026-12-26 by the orchestrator: the diff read; `xtask red` 5 of
5; an opus review with 200 walks of 9,000 steps against a second model of the
choice, no defect; the full `ci` at `13a32346`, together with
markdown-as-written and diagram-arrows; tried in tmux. Two older tests, of
which one in `back_keeps_place_told.rs`, had the rule that the choice ends
with the document: they now reach the other view by `format.auto`. Mended
beside it: a "not formatted" message that stayed over the next document.
