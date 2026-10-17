# Milestone 11 — Cursor mode

Goal: select and copy text with the keyboard, down to the character,
without taking a key from the document: a mode entered on purpose, in
which a column cursor is moved, an end is anchored, and the selection
is copied. Decided 2026-10-11 (P45) after tui 5 showed that a keyboard
selection without a cursor column is line by line.

Phase: 3
Depends on: tui/milestone-5.

Demo: `v`, move to a word with `w`, `v`, `e` twice more, `y`: three
words are in the clipboard and the mode is left. `w` then goes to the
next pane again. The same in the emacs profile with `space` to anchor.

⚠️ Andreas runs this demo on the real chain (it is the keyboard half
of tui 5's demo).

## Design notes (apply to all stories)

* The contracts are written (P45; `docs/command-signatures.md`:
  `view.column`, `view.cursor col`, the column targets of
  `view.goto`, `sel.start`; `docs/architecture.md`: context `cursor`).
  A story that needs more stops and reports.
* The cursor is a source offset, the start of a unit the layout draws.
  It moves over what the view shows: a wide character is one step, the
  `**` of bold text is no step, and a gutter, a frame, a table's rule
  or the space after a line is no place for it (the position map has
  no source there). `j` and `k` keep the display column they started
  from (a sticky column) and take the nearest unit on that row.
* The cursor is painted by the client as a reversed cell over the
  unit (theme entry `cursor`); the terminal's own cursor stays
  hidden, and `codeless-term` does not change.
* Not a vi clone: no operators, no counts beyond the motions' own, no
  marks. The document context loses no key.

## Stories

In order; each needs the one before it.

* [x] [A column cursor](milestone-11-cursor-mode/column-cursor.md) — 5 pts
* [x] [Moving the column cursor](milestone-11-cursor-mode/column-motions.md) — 5 pts
* [x] [The cursor mode: anchor, extend, copy](milestone-11-cursor-mode/cursor-select.md) — 5 pts
* [x] [The cursor starts where the reader is looking](milestone-11-cursor-mode/cursor-placement.md) — 2 pts

From Andreas trying the mode (2026-10-11, P48); the first two can run
side by side, the third needs the second:

* [x] [The innermost key context wins](milestone-11-cursor-mode/innermost-context.md) — 3 pts
* [x] [Selecting follows the rows on screen, and the text stays put](milestone-11-cursor-mode/rows-and-cursor.md) — 5 pts
* [x] [Searching moves the cursor in the cursor mode](milestone-11-cursor-mode/search-in-mode.md) — 3 pts

From the milestone demo (2026-10-13, P53), the one thing it found:

* [x] [Every blank row is a row](milestone-11-cursor-mode/blank-rows.md) — 3 pts

Total: 31 pts

## Demo (2026-10-17)

Run by Andreas on kitty → et → zellij: `v w v e e e y` copied three
words; `V j j y` copied the lines (with their source line breaks);
`f`, `/` in the mode, `w` after leaving it, and the emacs profile
with `space`. Milestone ticked.
