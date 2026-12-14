# The outline of a JSON or XML file: its keys and elements

## Refinement

As a reader of a large JSON or XML file
I want the outline (`t`) to list its keys or elements
so that I jump to the part I need.

## Adjusted (2026-12-14, against the code)

* **Stale in the draft.** There is no `nav.outline`: the command is
  `doc.outline` (`crates/pathlamp-core/src/commands/doc.rs`), which
  the contents pane reads (`crates/pathlamp-tui/src/toc.rs`). And the
  outline belongs to the document, not to a view: it is the same
  whether a view shows the file formatted or not, so the title lost
  "formatted".
* **What exists and how `doc.outline` chooses.** The handler calls
  `asked` (`crates/pathlamp-core/src/commands/sym.rs`): an open
  `source` document gives `Asked::Source(outline)`, the symbols its
  highlighting job extracted (`Highlights::outline`), turned into
  headings by `definitions_as_headings`; markdown and diff documents
  have their own arms; text and table documents have none
  (`has_no_outline`). JSON and XML have no symbol rule file
  (`crates/pathlamp-highlight/rules/` has none for them) and no
  tree-sitter grammar, so today their outline is empty.
* **Why not symbols.** Adding a rule file would be the track's usual
  way ("a language is a rule file"), and it is wrong here twice: a
  line longer than `source.long_line_threshold` is blank to every
  symbol source (`unguarded`, `crates/pathlamp-core/src/index.rs`),
  and that is every minified file; and symbols go into the project
  index, where `sym.definition name=version` would then list every
  `package.json` of the project. So the keys are **headings only**:
  `doc.outline` gets an arm for a document that is data
  (`pathlamp_data::Kind::of`), before the symbol path, and `sym.*`
  is untouched.
* **The pure part:** `pathlamp_data::outline(text, kind, depth) ->
  Vec<Entry { level, name, offset }>` (new `src/outline.rs`), from
  the same tokenizers. What it lists is question 9 in
  [notes.md](notes.md): keys down to `format.outline_depth` (default
  3); an object or array that is an element of an array as `[0]`,
  `[1]`, … counting as a level; at most 2 000 entries, then one last
  entry `… N more` at the place of the first one left out; XML
  elements by name to the same depth and cap; nothing for JSON Lines
  and for invalid text. A name is the key without its quotes, as
  written (not unescaped); the handler's `text` is sanitised as
  heading text is.
* **The heading's shape** is the existing one (`OutlineHeading`):
  `level`, `slug` (the name made unique as `definitions_as_headings`
  makes symbol names unique), `text`, `location` (the path and the
  `Pos` of `offset`, at the first character of the key or of the
  element's name), `kind: "section"`.
* **Large files.** The outline is one pass over the text, like the
  plan. Up to `INLINE_BYTES` (format-large-job's constant) it is made
  in the call. Above it, it is made by the plan's job, which keeps
  the entries beside the plan in `Formats`; until then `doc.outline`
  answers no headings with `complete: false` and starts the job (as
  asking a source document's outline starts its highlighting), and
  when the job is collected it publishes `sym.upgraded` with the
  outline, the event the contents pane already listens to
  (`toc.rs`, `refresh`). The orchestrator notes in the event's
  contract text that it also carries a data document's outline.
* **Re-anchoring on reload** uses the old headings (`old_headings` in
  `commands/doc.rs`): a data document's keys join it, so a reload of
  an agent's JSON file finds the key the reader was under.
* **The contents pane shows them** with no change of its own, once
  [outline-by-offset](outline-by-offset.md) has landed: without it
  every key of a one-line file is "on line 1" and the pane neither
  follows nor steps.
* **Files touched:** `crates/pathlamp-data/src/outline.rs` (new),
  `lib.rs`; `crates/pathlamp-core/src/commands/doc.rs` (the arm,
  `old_headings`), `format.rs` (the entries beside the plan, the
  event); `crates/pathlamp-config/src/lib.rs` (remove
  `format.outline_depth`'s "Not yet in effect.");
  `crates/pathlamp-core/tests/data_outline.rs` (new),
  `crates/pathlamp-data/tests/outline.rs` (new),
  `crates/pathlamp-tui/tests/format_outline.rs` (new: the pane);
  `docs/commands.md` by `cargo xtask docs`.
* **Split roles:** no.

## Acceptance criteria

- [x] `doc.outline` of a JSON document lists its keys by depth down
      to `format.outline_depth`, each with the location of the key in
      the file; the same for a one-line file and its indented twin,
      formatted view or not (tested through the dispatcher and
      `pathlamp run doc.outline path=…`).
- [x] Array elements that are objects are listed as `[0]`, `[1]`, …;
      a file with more than 2 000 entries ends with `… N more`.
- [x] `doc.outline` of an XML document lists its elements by name and
      depth.
- [x] Invalid JSON, JSON Lines and a text file give no headings and
      `complete: true`.
- [x] `sym.outline`, `sym.definition` and the project index hold no
      JSON key (a test with a project that has a `package.json`).
- [x] A document above `INLINE_BYTES` answers `complete: false` at
      once, and `sym.upgraded` then carries its outline.
- [x] In the viewer, the contents pane of a formatted one-line JSON
      file lists the keys, follows the cursor, and `view.goto
      target=heading direction=next` goes to the next key's row.
- [x] After a reload that inserted a key above, the view is still on
      the key it was on.

## Execution notes

* **Depends on:** format-large-job (the job and `INLINE_BYTES`),
  outline-by-offset.
* **Points:** 3.
* **Split roles:** no.
* **Model:** sonnet.

## As built

* `crates/pathlamp-data/src/outline.rs`: `outline(text, kind, depth) ->
  Vec<Entry { level, name, offset }>`; a key's offset is its opening
  quote, an array element's its `{` or `[`, an XML element's its `<`.
  The text is checked first (`json::validate`, `xml::validate`), then
  walked once (`xml::elements` in `xml.rs`); 2 000 entries, then `… N
  more` at the first one left out. Tests: `tests/outline.rs` (with a
  property test: indenting changes no name, offsets ascend).
* `crates/pathlamp-core/src/data_outline.rs` (new): `DataOutlines`, a
  slot of the registry, **not** inside `Formats` as the adjusted text
  said: the plan is never made for a document with a line over
  `format.max_line` (`TooLong`), and a minified file is exactly that,
  so an outline kept beside the plan would be missing for it. It has
  its own job, `doc.data_outline` (not dispatchable), above
  `INLINE_BYTES`; the job's done hook stores the outline and publishes
  `sym.upgraded` (`command` `doc.outline`, `query.path`, `result` the
  full `doc.outline` result). Slugs are made by `Slugs`, which
  `definitions_as_headings` now uses too. `Session::hold_outlining`
  (hidden) holds the worker for tests.
* `doc.outline` (`commands/doc.rs`, `Asked::Data` in `commands/sym.rs`):
  a data document (`data_kind`: `source` or `text` that `Kind::of`
  takes for data) answers before the symbol path; a file that is not
  open is made in the calling thread, whatever its size. `sym.outline`
  gives no symbols for it (`Asked::Data` is `source` `none`).
  `format.outline_depth` is read by `ConfigLoad::outline_depth`; "Not
  yet in effect." is off it and `docs/configuration.md` says the five
  `format.*` options are in effect.
* Re-anchoring on reload: `old_headings` and the new revision's headings
  (`new_headings`) include a data document's keys when its text is up
  to `INLINE_BYTES` (a large one has them only once its job is done).
  A place is the start of a line, so a reload lands on the key whose
  line the place was on or the last key before it.
* The contents pane needed no change (outline-by-offset). Tests:
  `crates/pathlamp-core/tests/data_outline.rs`,
  `crates/pathlamp-tui/tests/format_outline.rs`.
* **For the orchestrator.** The contract text of `sym.upgraded`
  (`docs/command-signatures.md`) does not yet say that it also carries a
  data document's `doc.outline` (`command` `doc.outline`, not
  `sym.outline`); not edited here. The `doc.outline` row there says
  nothing of the 2 000 cap or of `[n]` names beyond what is written;
  the command text (generated `docs/commands.md`) does.
