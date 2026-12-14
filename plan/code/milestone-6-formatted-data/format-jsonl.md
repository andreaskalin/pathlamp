# JSON Lines, one record at a time

## Refinement

As a reader of a JSON Lines log
I want each record formatted on its own
so that a log of events reads as a list of objects.

## Adjusted (2026-12-14, against the code)

* **What exists by the time this story starts.** The pieces were
  moved to where they belong: the kind `JsonLines`, its per-line check
  and the `broken` row are format-json-plan's; the blank row between
  records and the `!` of a broken line are format-json-layout's;
  `Kind::of` knows `.jsonl` and `.ndjson` (format-json-plan). This
  story is the proof from the outside, and whatever that proof finds.
* **What the code says today.** `.jsonl` and `.ndjson` are not in the
  extension table of `crates/pathlamp-source/src/detect.rs`, and are
  not prose extensions either, so such a file opens as a `source`
  document with no language: no highlighter colours. The formatter's
  own classes colour the rows when the view is formatted. Adding the
  two extensions to that table as `json` would colour the file as
  written too, but the highlighter's JSON syntax expects one value and
  may mark every record after the first as an error: try it in a
  test, and add the two lines only if the colours are right.
* **What the story got wrong or left open.**
  * "(and a file whose lines each parse as JSON)": content alone does
    not make a file JSON Lines. A file with no detected language whose
    first character is `{` is tried as JSON (question 6 in
    [notes.md](notes.md)); when that fails **because a second value
    follows the first on a new line**, it is tried as JSON Lines, and
    taken as such when every line that is not blank checks. That one
    step covers a log piped in on standard input.
  * **Follow mode.** A log grows while it is read (`user.follow`,
    reloads). A JSON Lines plan stores nothing per line, so a reload
    costs no pass over the file, and the reader's choice holds across
    reloads (view-format-command). One test: the file gets a line,
    the view is reloaded, the new record is formatted.
  * **Positions.** A record is a source line, so `:120` goes to
    record 120, the gutter numbers records, and the status line counts
    them: the one case where line numbers in a formatted view read
    naturally.
  * No outline for JSON Lines (question 9).
* **Files touched:** `fixtures/data/events.jsonl` (new; listed in
  `fixtures/MANIFEST.md`), `crates/pathlamp-tui/tests/format_jsonl.rs`
  (new), a black-box test in `crates/pathlamp/tests/` for the demo
  line (`pathlamp events.jsonl` through the virtual client);
  `crates/pathlamp-data/src/kind.rs` for the standard-input step;
  `crates/pathlamp-source/src/detect.rs` only if the colours are
  right; `docs/user-guide.md` (a paragraph).
* **Split roles:** no.

## Acceptance criteria

- [ ] `events.jsonl` with long records opens with each record
      indented and one blank row between records (`view.render`
      snapshot); `view.info`'s `format.kind` is `jsonl`.
- [ ] A line that does not parse is shown as written behind `!`, and
      the records around it are formatted.
- [ ] Each record maps to its line: a search match in the third
      record puts the cursor on the row that shows it, and
      `view.info`'s `cursor` is 3; `view.goto target=line value=3`
      goes to the third record's first row.
- [ ] After a line is appended and the document reloaded, the view is
      still formatted and shows the new record.
- [ ] Standard input holding two JSON values on two lines is taken as
      JSON Lines; a `.txt` file of prose that starts with `{` is not.

## Execution notes

* **Depends on:** format-auto (the file opens formatted on its own).
* **Points:** 2.
* **Split roles:** no.
* **Model:** sonnet.

## As built

* **Red commit** (one, all criteria): `red: JSON Lines proofs and
  standard-input detection tests`: `crates/pathlamp-tui/tests/format_jsonl.rs`,
  new tests in `crates/pathlamp-data/tests/kind.rs`, and the fixture
  `fixtures/data/events.jsonl` (four records of 242 bytes, in
  `fixtures/MANIFEST.md`). Only the standard-input criterion was red; the
  other four (formatted records with a blank row between, `!` for a broken
  line, record to line mapping, reload of an appended line) already held
  and their tests are guards, as the story expected ("proof from outside").
* **The one fix**: `Kind::of` (`crates/pathlamp-data/src/kind.rs`), in the
  step that takes the first character `{` or `[` for JSON: when the text
  has two or more lines that are not blank and each is one JSON value
  (`is_json_lines`, stops at the first line that is not), it is
  `JsonLines`. A file named `.json` or of the language `json` stays JSON.
  A `.txt` file of prose starting with `{` stays JSON (then invalid, with
  no message, as format-auto has it). The check costs one pass over a
  multi-value text and stops at the first bad line, so an indented JSON
  file (first line `{`) and a minified one (one line) cost almost nothing.
* Black-box: `a_json_lines_file_opens_formatted_in_the_real_binary` in
  `crates/pathlamp/tests/view_format.rs` (`doc.open` of the fixture in
  `serve --headless`, `view.info`, `view.render`).
* Standard input is tested as a file with no extension and no name
  (`stdin`), as format-auto does; a test cannot hold the real standard input.
* **Colours**: `.jsonl` and `.ndjson` are not added to
  `crates/pathlamp-source/src/detect.rs`: the formatted rows get colours
  from the formatter's own classes, and the view as written is left
  uncoloured, as it was. Not tried against the highlighter's JSON syntax.
* `docs/user-guide.md`: a paragraph on records, positions, standard input
  and a growing log. No contract changed.
