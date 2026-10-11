# The cursor starts where the reader is looking

As a reader who has just searched for a word or clicked on one
I want the cursor mode to start there
so that I do not walk the cursor from the start of the line.

## Refinement

* Entering the mode with a search active puts the cursor on the first
  search mark of the cursor line, if it has one; otherwise on the
  line's first drawn character, as `column-cursor` says. No state is
  added: the marks are the view's.
* A click in the document while the mode is on places the column
  cursor at the clicked character (`view.cursor line col`, from
  `mouse::source_offset`), and with a selection anchored extends it
  to there. A click on a link in the mode places the cursor and
  follows nothing. Outside the mode a click does what it did.
* A drag in the mode selects as a drag does, from the press to the
  pointer, and the selection is then the mode's: the motions extend
  it from its free end.

As built:

* Entering: `ViewState::column_on` hands the view's marks to
  `DocView::column_on`, which places the cursor (`place_column`) on the
  first mark that starts on the source line of the cursor's layout line,
  or on a line joined to it or wrapped from it; none, the first place as
  before. A mark scrolled out of view is not known, so nothing is
  searched for beyond the visible rows. The `view.column` text in
  `command-signatures.md` says "the first character drawn of the cursor
  line"; with a mark on it the cursor stands on the mark instead (a
  sentence for the orchestrator to amend).
* A click in the mode (`mouse::document_click`, with the column on)
  is `view.cursor line col`, the character from `mouse::place` and
  `nearest` (the clicked cell's, else the nearest of its row, looking
  left first). A row that draws no text (an empty line, a frame, a
  rule) puts the cursor on its source line, column 1. The click is not
  a session move, so it leaves neither the mode nor the selection, and
  `Click if selection` (`sel.clear`) applies only with the column off.
* A double or triple click in the mode: `sel.set` as outside, after
  `view.cursor` put the cursor on the range's last character, so the
  selection stands with its free end at the cursor.
* A drag in the mode: the motions are `sel.set` as before; at the
  release, unless it copies, `anchor_drag` runs `sel.clear`,
  `view.cursor` (press), `sel.start mode=char`, `view.cursor` (release),
  so a drag backwards keeps the press as the anchor. A drag that copies
  leaves the mode (the yank does) and the selection is re-set as
  before.
* The tests are `tests/cursor_placement.rs`.

## Acceptance criteria

- [x] After a search accepted on a line with two matches, entering
      the mode puts the cursor on the first match's first character;
      on a line without a match, on the first drawn character.
- [x] A click in the mode moves the cursor to the clicked unit; on a
      gutter or past the end of the text, to the nearest unit of that
      row; a click on a link follows nothing.
- [x] With an anchor set, a click extends the selection to the
      clicked unit, and `y` copies it.
- [x] A click outside the mode is unchanged (the tests of
      `mouse-navigation` pass untouched).

## Execution notes

* **Crates:** codeless-tui (`mouse.rs`, the mode's entry).
* **Commands:** none new (view.cursor, view.column).
* **Depends on:** cursor-select; click-select (both change
  `mouse.rs`).
* **Model:** sonnet.
