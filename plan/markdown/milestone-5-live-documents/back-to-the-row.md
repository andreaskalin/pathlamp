# Back lands on the row that holds the place

As a reader
I want `H` (`nav.back`) to show the row I left
so that going to a definition and back does not leave me a row further
down when my place was in the second half of a joined paragraph row.

Found in code 2's demo by Andreas (2026-10-17), reproduced by a
diagnosis agent at 160 columns: README lines 10 and 11 join into one
row; with the column cursor on line 11 (`rust-toolchain.toml`), `g d`
then `H` shows line 12; `k` brings back the row of 10. viewport-layout's
criterion says `nav.back` lands on the right source line
(`viewport-layout.md`, the criterion beginning "`G`, `50 %`, …").

## Refinement

* *Cause.* `nav.back` returns the location the column cursor recorded
  (line 11, col 20, offset 351). `view::follow`
  (`crates/codeless-tui/src/view.rs`, about line 1231) calls
  `show_line(location.pos.line, …)`, which uses `locate_from(line)`
  (`crates/codeless-tui/src/window.rs`, about lines 374–389): the first
  layout line that **starts at or after** that source line. Line 11
  starts in the middle of a row that begins at line 10, so the first
  row starting at or after 11 is the next row, line 12. Older than
  viewport-layout; shown now because the cursor mode records a
  mid-row offset.
* *Change.* Place the cursor on the layout line that **contains** the
  location (the last layout line whose source starts at or before the
  location's offset, within the document), not the first that starts
  at or after its line. The same lookup is checked for the other
  callers that pass a `Position.line` the same way (`restore`,
  `reweave`, around `view.rs` 956/1052/1115/1280); each is changed only
  where a test shows the same fault.
* `top_line` keeps its meaning. No key, no option, no command change.

## Acceptance criteria

- [x] At a width where a two-line paragraph is one row, with the column
      cursor on a character of the paragraph's second source line,
      `nav.goto` elsewhere then `nav.back` (`H`): `view.cursor` reports
      the row of the paragraph's first source line, and that row's
      source range contains the recorded offset.
- [x] The same through `g d` to a definition in another file and `H`,
      on the virtual client.
- [x] Property test: for any document of joined and plain paragraphs
      at any width from 20 to 200, and any offset in it, following a
      location at that offset puts the cursor on the row whose source
      range contains the offset.
- [x] Every existing TUI test passes unchanged.

## Execution notes

* **Crates:** codeless-tui (`view.rs`, `window.rs`). Tests:
  `crates/codeless-tui/tests/` (a new `back_to_the_row.rs`, or the
  existing back/forward tests), unit tests in `window.rs` if needed.
* **Split roles: yes** (layout's source mapping, CLAUDE.md). One agent
  writes the failing tests; the orchestrator checks them red; a second
  agent implements without editing them.
* **Contract:** none.
* **Model:** sonnet (tests), sonnet (implementation).
* **Points:** 2.

## As built (2026-10-17)

* `DocView::locate_holding(line, offset)` (`window.rs`): the last layout
  line that starts at or before the offset and on or before the line;
  `locate_from` when none, or when the one found ends before the line.
* `DocView::show_place` (`view.rs`) is `show_line` with the cursor on
  that row when the location has an offset; the top still uses
  `locate_from(top_line)`, so `top_line` keeps its meaning.
* `view::follow` passes `location.pos.offset`. `restore`, `reweave` and
  the other `show_line` callers are unchanged: no test shows the fault
  there (`Position` carries an offset only while the column cursor is on,
  and `restore` is not a jump to a recorded location).
* `nav.goto` with only `offset` reaches the same path and lands on the
  row that holds the offset; no separate fault was found.

## Verified by the orchestrator (2026-10-17)

Split roles kept: the red tests (`0ae01f7`) were checked red by the
orchestrator before the implementation, and are unchanged by it. Rebased
on `main`: red check 1 of 1, fmt, clippy and `cargo xtask ci` pass.
Merged.
