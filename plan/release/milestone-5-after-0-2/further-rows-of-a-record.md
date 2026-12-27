# The further rows of a wrapped table row are the lines they show

As a reader of a CSV file with long fields of several lines
I want the cursor, a click and `n` to go by what I see
so that a long record is read like any other text.

## Refinement

* **Found 2026-12-26** by the review of csv-breaks-and-quotes; older. A table row that wraps has layout lines
  after its first whose source is an empty range at the row's end. Who takes that for "the source line
  shown" is wrong when the record is several source lines long, and here and there in one of a single line.
  csv-breaks-and-quotes mended three such places. With a record on source lines 3 to 33, wrapped, 30x12:
  1. `j` onto a further row says line 33: the status line shows `33/35 95%`, `n` after it goes back to the
     record's first match, `Y` copies the last line, a mark there comes back elsewhere
     (`cursor_source_line`, `cursor_place`, `held_place`, `text_at_cursor`).
  2. A click without the column cursor on a further row jumps to the record's first row and scrolls the
     screen away (`mouse.rs` sends only `cell.source_line`).
  3. Going to a line lands on the record's first row, not on the row that shows it (`go_to_line` in
     `motion.rs`, `view.cursor` without `col`).
  4. After a search `view.column` and `V` start at the row's first character and not on the match, also in
     markdown tables and fields of one line (`mark_span` in `column.rs`).
  5. The column cursor on a record whose cells are all empty says offset 0, line 1 (`no_place`).
* **Settled:** one question is asked in one place: "which source does layout line N show": for a further line of
  a table row the units it draws, as `cursor_start` in `selection.rs` does; for one that draws nothing, the
  nearest row of the same record that does. The lines keep their `source` as it is: the anchors and the
  pieces of large-tables-open rest on it. All users of a line's `source.start.line` in pathlamp-tui are
  looked at, and use it.

* **Settled after the tests, 2026-12-26:**
  * Going to line 20 of a record says 20, also where the row that shows its start began with line 19, as vim. In
    a joined markdown paragraph it says what it says now.
  * A click without the column cursor goes to the source line under it: where that line starts a row above,
    either row is right, and the screen does not scroll. On a further row of a record of one source line it goes
    to the record's first row, as in a long wrapped line.
  * `V` pressed straight after a search starts at the row's first character, as its description says and as in
    any text; `v`, `view.column` and `v` then `V` start on the match.
  * `n` and a mark go by the line where the row starts in the middle of one, as in paragraphs.
  * A record whose cells are all empty has no place in the document: its line is counted from its place among
    the empty records after the last one with text.
  * More users than the five were wrong, and are in: resize, reload, wrap off and on, sideways scroll and back,
    the record view, what `view.scroll` and `view.goto` answer, `V` over two long fields side by side.

* **Settled after the review, 2026-12-27:** in a table row the column cursor begins on the match the session is at,
  when the cursor's own row draws it; else on the first match drawn on that row; else on the row's
  first character. It never moves the reader to another row, as `v` in vim. The same for records of one source line
  and of several, and for markdown tables. `=` keeps the place on the screen in a wrapped table row too.
  A click on a row near the top of the screen, whose source line starts above, may scroll by the margin.

## Acceptance criteria

- [x] The five above, each by a command test with the example, and by a click through the mouse.
- [x] A record written over several source lines and the same with spaces for its breaks behave alike under
      random motions, searches, clicks, marks and copies (property).
- [x] Markdown, source files and CSV files without breaks behave as before.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After csv-breaks-and-quotes, before large-tables-open.
* **Points:** 5. **Model:** opus.

**As built:** `crates/pathlamp-tui/src/line_source.rs` answers what a layout line shows of the source, and everything that asked the line itself asks there.

**Verified 2026-12-27:** The red commits proven, three of them by hand (55f26454 d427a483 e2f34858: `xtask red` refuses them, for 39431836 before them left a unit test module that does not compile). Opus review against `main`: some 20,000 random steps without a difference outside of table rows; two regressions in where `v` begins and an older fault of `=` mended. The reader's keys cost at most 0.35 ms in 100,000 records. Full `ci` of both at b3a01290: passed at the first try, 1,161 test programs.
