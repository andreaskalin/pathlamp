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

- [ ] In a formatted view, a selection over several rows copied with
      `sel.yank` gives the file's text of that range, compact, byte
      for byte what `doc.text` gives for it (the clipboard text is
      read from the test's clipboard command).
- [ ] With `format.copy = shown` the same selection gives the rows
      as shown, indented, one per line; pasting it parses to the same
      value when the selection is a whole value (property test on
      `shown` in `pathlamp-data`).
- [ ] **A control character and a bidi character inside a selected
      string are replaced in the copy as `doc.text` replaces them,
      with `source` and with `shown`** (red first).
- [ ] `sel.yank target=line` in a formatted view copies the cursor's
      row; in the same file unformatted it copies the source line as
      before.
- [ ] A line-mode selection of three formatted rows copies those
      rows' text and nothing of the rows around them.
- [ ] `sel.get` returns the source range and the file's text with
      either value of the option.

## Execution notes

* **Depends on:** view-format-command.
* **Points:** 3.
* **Split roles:** no.
* **Model:** sonnet.
