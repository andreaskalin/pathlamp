# Milestone 6 — Formatted data

Goal: read JSON and XML that a program wrote on one line as a person
would read it: indented, one value per line, with the file itself
untouched. Agents' output, logs and API answers are everyday reading
in this tool.

Phase: 5
Depends on: code/milestone-1 (source documents). Asked for by Andreas,
2026-12-13: "reading one line json is not easy for a human"; placed
before 0.3; format on its own only when a file is minified.

Demo: `pathlamp response.json` (one line, 40 KB) opens indented;
`view.format` shows the original; a selection copies the original
text; `pathlamp events.jsonl` formats each record; an XML file the
same.

⚠️ Andreas: the key for `view.format` (safe-keys rule: an unmodified
key in every shipped profile).

## Design notes (apply to all stories)

* **A view, not a rewrite.** Formatting is a different layout of the
  same text, like wrapping (`view.wrap`): the file is not changed,
  read-only as always. Every formatted line maps back to its place in
  the file, so search positions, `:` to a line, the editor handoff and
  the outline point at the real text. This touches the layout's source
  mapping: **split roles** for the stories that build the mapping.
* **Command first** (`view.format`, toggling per view; `view.info`
  says whether a view is formatted), keys after.
* **On its own only when it helps** (Andreas, 2026-12-13): a JSON or
  XML file is formatted when it is minified (a line too long to read;
  the threshold an option), never an already indented file.
* **Copy gives the original text** of the selection, compact (Andreas:
  "we may not always want formatting, say, if we want to copy/paste");
  an option may copy what is shown.
* **Never blocks a frame**: a large file is formatted as a job; until
  it is done, the original shows.
* **Invalid input** (truncated JSON, a stray byte) shows the original
  with a message, never a half-formatted guess.
* **Contracts:** the new command and options get their rows in
  `docs/command-api.md` and `docs/command-signatures.md`, written by
  the orchestrator before the first dispatch.

## Stories

Adjusted against the code on 2026-12-14: the design the stories now
follow, the waves, the contract rows and the open questions are in
[notes.md](milestone-6-formatted-data/notes.md).

* [x] [JSON into rows: the tokenizer and the plan](milestone-6-formatted-data/format-json-plan.md) — 5 pts
* [x] [The contents pane follows by position, not by line](milestone-6-formatted-data/outline-by-offset.md) — 3 pts
* [x] [JSON formatted, with every line mapped to the file](milestone-6-formatted-data/format-json-layout.md) — 6 pts (split roles)
* [x] [`view.format`: turn formatting on and off](milestone-6-formatted-data/view-format-command.md) — 5 pts
* [x] [A minified file opens formatted](milestone-6-formatted-data/format-auto.md) — 3 pts
* [x] [XML formatted, with every line mapped to the file](milestone-6-formatted-data/format-xml-layout.md) — 6 pts (split roles)
* [x] [A key for `view.format`](milestone-6-formatted-data/format-key.md) — 1 pt (`=`, P97)
* [x] [A large file is formatted as a job](milestone-6-formatted-data/format-large-job.md) — 5 pts
* [x] [A selection in a formatted view copies the original text](milestone-6-formatted-data/format-copy-source.md) — 3 pts
* [x] [The outline of a JSON or XML file: its keys and elements](milestone-6-formatted-data/format-outline.md) — 3 pts
* [x] [JSON Lines, one record at a time](milestone-6-formatted-data/format-jsonl.md) — 2 pts
* [x] [An invalid XML file opens with the message, as JSON does](milestone-6-formatted-data/format-xml-claimed.md) — 1 pt (question 14, Andreas 2026-12-16)
* [x] [The data checks are tested where mutants survive](milestone-6-formatted-data/data-check-mutants.md) — 3 pts (milestone-end mutants, 2026-12-16)
* [x] [Formatting in the core is tested where mutants survive](milestone-6-formatted-data/core-mutants.md) — 5 pts (milestone-end mutants, 2026-12-16; 3 before the tui part)

Total: 51 pts
