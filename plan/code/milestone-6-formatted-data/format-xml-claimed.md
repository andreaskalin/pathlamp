# An invalid XML file opens with the message, as JSON does

## Refinement

As a reader opening a broken `.xml` file
I want the same "not formatted: invalid XML at L:C" message an
invalid `.json` file gets when it opens
so that the two data kinds behave alike.

* **Decided by Andreas, 2026-12-16** (code 6 question 14 in
  [notes.md](notes.md)): behaviour consistent with JSON.
* **Today:** `claimed` in `crates/pathlamp-tui/src/format.rs` is
  JSON-only (`.json`, `.jsonl`, `.ndjson`, language `json`). An
  invalid `.xml` opens as written with no message until the reader
  presses `=`.
* **Change:** a file claims XML by the extensions and language that
  `Kind::of` (`crates/pathlamp-data`) uses for XML (`.xml`, `.svg`,
  `.xsd`, `.xsl`, `.xslt`, `.plist`, `.rss`, `.atom`, language `xml`);
  content alone (a first `<`) does not claim, as a first `{` does not
  for JSON. HTML never.
* The test `invalid_xml_is_shown_as_written_with_the_message`
  (`crates/pathlamp-tui/tests/format_xml.rs`) pins the old behaviour
  through `view.format`; it stays valid (it turns formatting on by
  hand), and new tests cover the open.

## Acceptance criteria

- [x] An invalid `bad.xml` opens as written, with `view.format` on and
      the status line "not formatted: invalid XML at 2:…"; `view.info`
      says so, as for an invalid `.json`.
- [x] An invalid `.svg` the same; an invalid file named `page.html`,
      and one with no extension that starts with `<`, open as written
      with no message.
- [x] `docs/user-guide.md` says invalid JSON and XML both open with
      the message.

## Execution notes

* **Crates:** pathlamp-tui (`format.rs`), its tests; the user guide.
* **Split roles** (P100): test writer, then implementer.
* **Points:** 1. **Model:** sonnet (writer), haiku (implementer).

## As built (2026-12-16)

* `Kind::claimed(path, language)` in `pathlamp-data` names the kind a
  file claims by name or language; `format.rs`'s `claimed` asks it.
* The story's premise about `invalid_xml_is_shown_as_written_with_the_message`
  was wrong: an `.xml` file now opens with formatting asked, so the
  test's bare `view.format` toggled it off. The orchestrator changed the
  call to `{"enabled": true}` (the test's purpose unchanged).
