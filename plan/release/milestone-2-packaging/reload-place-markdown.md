# A reload keeps the place in hard-wrapped markdown

As a reader of a markdown file an agent is writing
I want a reload of unchanged text to move nothing
so that I am not pulled back at every save.

## Refinement

* **Found 2026-12-19** by the day's review; older than that day.
  reload-keeps-screen has no markdown case.
* In a paragraph joined from several source lines, a source line can start
  in the middle of a row. With the cursor on a later row of that line,
  the `holding < first` branch of `show_held`
  (`crates/pathlamp-tui/src/view.rs`, about line 978) moves it back to the
  row where the line starts, and the top with it.
* Measured at 40x12, 280 reloads of the unchanged file each: the place
  moved in 130 to 138 of them for the four markdown fixtures (138 for one
  of them before reload-keeps-screen), in none for text, code and
  JSON Lines.
* With the column cursor on an empty row, a reload moves it one row down:
  in markdown, and in formatted JSON Lines (106 of 280 reloads; the blank
  row between records).
* Already fixed by reload-place-regressions: a reload with the cursor on
  a later line of the last paragraph went to the top of the document.

## Acceptance criteria

- [x] A reload of an unchanged markdown file moves neither cursor, top
      nor screen, at every place of the markdown fixtures (a sweep or a
      property test), with the column cursor on and off; the same for
  formatted JSON Lines.
- [x] Lines inserted above keep the cursor on its text and its row.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  reload-place-regressions (the same function).
* **Points:** 3. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-19)

* **The rule:** the cursor's row is counted from the row that shows the
  start of the source line the session has the cursor on. The session
  finds that line again in the new text, so neither lines inserted above
  nor a block above of another height count. `Held` and `show_held` in
  `crates/pathlamp-tui/src/view.rs`; `row_starting` and `row_of_line` in
  `window.rs`.
  * The row counted from may be another line's (a joined paragraph, the
    divider of a table, which also covers the start of the first body
    row). It is the same one before and after, so no case is special.
  * A blank row above a block is counted upwards, over blank rows only:
    it never becomes a row of the block before.
  * A line that got shorter has the cursor on its last row, as before.
  * When the text width changed, a long line wraps at other places, and
    the row is the one that shows the same text (bytes into the line). A
    reload changes the width itself: when the line numbers get a digit
    more, and from the code also when the change marks go.
* **The session's line is not always the view's:** after a jump to a
  line that shows nothing (a blank line, a table's delimiter line), and
  on a divider with the column cursor. `ViewState::session_line` keeps
  it, and `Held::shown` the difference, so `view.info` says the same line
  after the reload. This was the case of the divider in `gfm.md`.
* **The column cursor** goes back to its character only when it stood on
  one; on a row that draws none it stays on the row. Putting it on a
  character was what moved it off the blank rows.
* A place held while a formatting job runs keeps its line with it
  (`PendingHeld`), for the text as written may show the cursor on a row
  of another line.
* **Cost:** as before this story, for a last line of 16 MiB (release 31
  to 41 ms, debug 117 to 158 ms; before it 31 to 43 and 117 to 173).
* **For relayout-keeps-place:** `held_place(line)` before the layout and
  `show_held` after it. Rows are counted when the text width is the same
  and the text is used when it is not; a change of the options alone
  (`view.join_lines`, `tabs.width`, `view.wrap`) keeps the width, so that
  story must have it use the text there too.
* Tests of this step: five in `crates/pathlamp-tui/src/window_tests/reload.rs`.
  Also tried, not kept: the small markdown, data and text fixtures at 25
  and 60 columns, at 45 places each with the column cursor on and off; no
  reload of unchanged text moved anything.

### Left alone, not in this story

* With lines inserted above, the cursor can still go to another line
  when its own line occurs more than once near it or is blank: `re_anchor`
  (`crates/pathlamp-nav/src/anchor.rs`) does not find it by its text and
  falls back to the heading or the line number. In `blocks.md`, two lines
  inserted above take the cursor from an empty line of the quote (line
  30) to the heading on line 5.

## Verified (2026-12-19)

Orchestrator: `xtask red`: 3 of 3 red commits red; `ci --affected` passed;
the review's sweep run on the branch: no markdown, code, text or JSON
Lines place moved (one of 280 in `t.csv` with the column cursor on:
relayout-keeps-place). Merged and ticked. The second criterion holds
where the source line is found again; a blank or repeated line is the
story reanchor-repeated-line.
