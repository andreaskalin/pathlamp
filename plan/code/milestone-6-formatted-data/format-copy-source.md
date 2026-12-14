# A selection in a formatted view copies the original text

## Refinement

As a reader copying from a formatted file
I want the copy to be the original text
so that what I paste is what the file holds.

* Andreas, 2026-12-13: "we may not always want formatting, say, if we
  want to copy/paste"; an option may copy what is shown.

## Adjusted (2026-12-14, against the code)

* **What exists: the story's main criterion holds by construction.**
  A selection is a range of source offsets
  (`crates/pathlamp-tui/src/selection.rs`: "a selection is view
  state … and lives in source positions"), and `sel.yank
  target=selection` copies `doc.text` of that range
  (`crates/pathlamp-tui/src/yank.rs`: `resolve`, then
  `selection::selection_text` and `range_text`), sanitised, through
  the one gate `checked` and `hand_over` to `clip.copy`. A formatted
  view changes rows, not offsets, so the copy is the file's compact
  text already. The mouse's copy (`tui.copy_on_select`) takes the same
  path. What is left for `source` is tests that prove it.
* **What is new.**
  * **`format.copy = shown`**: the rows as the view shows them at an
    unlimited width, indent and the space after a colon included, one
    row per line. A pure function in `pathlamp-data`,
    `shown(text, plan, range) -> String` (new `src/shown.rs`): the
    pieces of the rows that the range touches, cut to the range; a
    row whose start lies in the range has its indent, the first row
    of a selection that starts inside a row has none. It reads the
    plan, not the screen, since the window holds only the rows near
    the screen. The view's plan is the one in `DocView::options`.
  * **The text is sanitised as `doc.text` sanitises it** before it
    reaches `checked`: a control or bidi character inside a JSON
    string comes out as its visible replacement, since copied text is
    pasted into shells. `doc.text` uses `pathlamp_text::sanitise`
    (`crates/pathlamp-core/src/commands/doc.rs`); use the same, not a
    second one. This is the reason for the mandatory test below.
  * **`sel.yank target=line`** (`y y`) copies the cursor's source
    line (`view.cursor_source_line()`, `Source::line_text`): in a
    one-line file that is the whole file, and above 74 994 bytes
    `clip.copy` refuses it (`clip.too_large`). In a formatted view it
    copies the row the cursor is on: the row's source range
    (`layout.lines[cursor].source`), or its shown text with `shown`
    (question 8 in [notes.md](notes.md)). Unformatted views are
    unchanged.
  * In line mode a selection covers whole rows as drawn
    (`selection.rs`, P48); a formatted row is such a row, so it needs
    no change, and one test.
  * `sel.get` keeps returning the source range and the file's text,
    whatever `format.copy` says: the option is about what is copied.
* **Stale in the draft:** "maps through the source map to a source
  range" describes what the selection already is.
* **Files touched:** `crates/pathlamp-data/src/shown.rs` (new),
  `lib.rs`; `crates/pathlamp-tui/src/yank.rs` (`resolve`: the two
  targets), `selection.rs` only if `selection_text` is where the
  option is read; `crates/pathlamp-tui/Cargo.toml` (`pathlamp-data`,
  if the plan's type is not reachable through `pathlamp-layout`);
  `crates/pathlamp-config/src/lib.rs` (remove `format.copy`'s "Not
  yet in effect."); `crates/pathlamp-tui/tests/format_copy.rs` (new);
  `crates/pathlamp-data/tests/shown.rs` (new).
* **Split roles:** no, with the sanitising test written first. The
  sanitiser itself is not changed; if the implementer finds it must
  be, the story stops and goes back to the orchestrator.

## Acceptance criteria

- [x] In a formatted view, a selection over several rows copied with
      `sel.yank` gives the file's text of that range, compact, byte
      for byte what `doc.text` gives for it (the clipboard text is
      read from the test's clipboard command).
- [x] With `format.copy = shown` the same selection gives the rows
      as shown, indented, one per line; pasting it parses to the same
      value when the selection is a whole value (property test on
      `shown` in `pathlamp-data`).
- [x] **A control character and a bidi character inside a selected
      string are replaced in the copy as `doc.text` replaces them,
      with `source` and with `shown`** (red first).
- [x] `sel.yank target=line` in a formatted view copies the cursor's
      row; in the same file unformatted it copies the source line as
      before.
- [x] A line-mode selection of three formatted rows copies those
      rows' text and nothing of the rows around them.
- [x] `sel.get` returns the source range and the file's text with
      either value of the option.

## Execution notes

* **Depends on:** view-format-command.
* **Points:** 3.
* **Split roles:** no.
* **Model:** sonnet.

## As built

* **`pathlamp_data::shown(text, plan, range) -> String`**
  (`crates/pathlamp-data/src/shown.rs`): walks the text's lines, asks
  the plan for each touched line's rows, and cuts every piece to the
  range. A row whose first piece starts in the range has its indent
  (two spaces a level, at most 64 levels, as the layout has it); a row
  the range starts inside has none. The space after a colon is there
  when the piece before it is in the range too. A broken JSON Lines row
  is the line as written, with no `! ` marker, and no blank line is put
  between JSON Lines records. An empty source line inside the range is
  an empty row. Tests: `crates/pathlamp-data/tests/shown.rs`, with the
  property that a whole value's copy parses to the same value (compact
  and indented), and that the whole text is the plan's rows at their
  indents.
* **`sel.yank`** (`crates/pathlamp-tui/src/yank.rs`): `selection` and
  `line` ask the view for `DocView::formatted_text` (`view.rs`), which
  runs `shown` and then `pathlamp_text::sanitise`, the function
  `doc.text` uses; the sanitiser is unchanged. It is used only while
  the view is formatted and `format.copy` is `shown` (read with
  `config.get`); otherwise the old path runs, so `source` is what
  `doc.text` returns and `sel.get` is untouched. `line` in a formatted
  view takes the row the cursor is on (`DocView::cursor_row_source`:
  the layout line's source range), as the file's text or as shown; an
  unformatted view is unchanged. The final `checked` gate still runs on
  every text.
* **No contract change.** `docs/command-signatures.md` already had
  both sentences; the `sel.yank` command text and `format.copy`'s
  option text changed (`docs/commands.md` regenerated, "Not yet in
  effect." removed).
* Tests of the commands: `crates/pathlamp-tui/tests/format_copy.rs`.
  The sanitising tests (bidi, C1, DEL in a JSON string; an escape in a
  JSON Lines line that is not data, with `source` and `shown`) are the
  first commit. Two expectations in `shown.rs` started a selection at a
  row's start, which has its indent, so they were corrected after the
  red commit.
* An escape character cannot sit inside a valid JSON string, so the
  escape case is tested through a JSON Lines line that is not data.
