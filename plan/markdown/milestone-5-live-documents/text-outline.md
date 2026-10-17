# Plain text has no outline

As a reader
I want a large plain-text file to open at once
so that a log or a dump of 100 000 lines does not freeze the viewer
while it builds a table of contents nobody sees.

Found by viewport-layout (2026-10-16, "Limits"): `first_frame.rs`
takes 30.0 s against its 20 s in a debug build, 29.9 s of it in
`crate::toc::refresh` → `doc.outline`, which parses the whole
100 000-line `text` document as markdown on the main loop (5 s in
release). Decided by Andreas on 2026-10-17 (P62): plain text has no
outline. It blocks the merge of viewport-layout, viewport-layout-cursor
and ansi-input.

## Refinement

* *What exists.* `doc.outline` (`crates/codeless-core/src/commands/
  doc.rs`): a `source` document gives its definitions; a `markdown`
  document its headings; **any other open document is parsed as
  markdown** (`codeless_markdown::parse`), and a `path` that is not
  open is read as markdown (`markdown_of` → `read_markdown`). Reload
  already treats it otherwise: `markdown_headings` gives no headings
  for any kind but markdown, so re-anchoring a text file never uses
  headings.
* *Change.* `doc.outline` gives headings for `markdown` and `source`
  documents only. A `text` or `table` document (open, or a `path` not
  open whose kind, as `doc.open` would decide it through
  `codeless_fs::classify` and the content sniff for a file with no
  extension, is `text` or `table`) answers `complete: true` and no
  headings, and is not parsed. Kinds the command handles specially
  today (`directory`, `results`, `help`) keep their present answer.
  The implementer checks which kinds reach the markdown fallback and
  lists them in "As built".
* *Description.* The command's text "Any other file is read as
  markdown" becomes "A text or table file has no headings"; the
  reference is regenerated. `docs/command-signatures.md`'s row for
  `doc.outline` is checked: if it says other files are read as
  markdown, stop and report (the orchestrator edits contracts).
* The viewer's TOC pane is empty for a text file, as for any document
  with no headings; no client change expected.
* No key, no option.

## Acceptance criteria

- [x] `doc.outline` on an open `text` document whose lines include
      `# Title` returns no headings and `complete: true`.
- [x] `doc.outline path=` a `.txt` file not open, holding `# Title`,
      returns no headings; a `.md` file and a file with no extension
      sniffed as markdown still return theirs; a `.rs` file its
      definitions, as today.
- [x] `doc.outline` on a 100 000-line text document returns in well
      under a frame's time (a test on a generated document; assert
      under 50 ms in release terms, or, if the suite runs debug, that
      `codeless_markdown::parse` is not reached: the implementer picks
      a check that is not flaky and says which).
- [x] The existing outline, TOC and reload tests pass.

## Execution notes

* **Crates:** codeless-core (`commands/doc.rs`). Tests:
  `crates/codeless-core/tests/` (the outline tests), and the TOC tests
  of `crates/codeless-tui/tests/` unchanged.
* **Commands:** `doc.outline` (behaviour and description).
* **Contract:** none expected (see Description).
* **Depends on:** nothing; must merge before viewport-layout.
* **Model:** sonnet.
* **Points:** 1.
* **Split roles:** no.

## As built (2026-10-17)

* `doc.outline` (`crates/codeless-core/src/commands/doc.rs`) answers
  `complete: true` and no headings for a `text` or `table` document
  without parsing it, for the current document (no `path`) and for a
  `path`, open or not (a `path` is always classified from the file on
  disk by `asked`, as before). `has_no_outline` and `no_headings` are
  the two helpers; the `doc.reload` part of the file is untouched.
* Kinds that reached the markdown fallback before: `text` and `table`
  (a `path`, or the current document), and, only for the current
  document without a `path`, `help` (re-parsed from its text), and
  `directory` and `results` (taken as they are by `markdown_of`).
  `help`, `directory` and `results` keep their answer; `markdown` was
  never a fallback. A `path` naming a directory is an error, as before.
* Description: "Any other file is read as markdown" became "A text or
  table file has no headings". The command reference is generated at
  run time from the registry, so no generated file is committed.
  `docs/command-signatures.md` does not say that other files are read
  as markdown; no contract change.
* Speed check chosen: a 100 000-line text document in which every line
  is `# Title N`. Parsed as markdown it would give 100 000 headings, so
  the empty answer is a deterministic proof that it is not parsed; a
  generous 2 s bound (the parse took 30 s in debug) catches a parse
  without being timing-sensitive. Tests: `crates/codeless-core/tests/
  text_outline.rs`.
* Two older tests in `crates/codeless-core/tests/commands.rs` asserted
  the old behaviour (a text file's `# Title` line is a heading) and were
  inverted: `outline_of_a_text_file_has_no_headings` and
  `a_text_file_with_a_line_written_as_a_heading_has_no_heading`.

## Verified by the orchestrator (2026-10-17)

Red check 1 of 1; `cargo fmt --check`, clippy and `cargo xtask ci`
pass after rebasing on `main`. The two older tests in `commands.rs`
that pinned the markdown fallback for `.txt` were inverted, as P62
decides. Merged.
