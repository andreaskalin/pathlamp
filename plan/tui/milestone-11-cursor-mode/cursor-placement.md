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

## Acceptance criteria

- [ ] After a search accepted on a line with two matches, entering
      the mode puts the cursor on the first match's first character;
      on a line without a match, on the first drawn character.
- [ ] A click in the mode moves the cursor to the clicked unit; on a
      gutter or past the end of the text, to the nearest unit of that
      row; a click on a link follows nothing.
- [ ] With an anchor set, a click extends the selection to the
      clicked unit, and `y` copies it.
- [ ] A click outside the mode is unchanged (the tests of
      `mouse-navigation` pass untouched).

## Execution notes

* **Crates:** codeless-tui (`mouse.rs`, the mode's entry).
* **Commands:** none new (view.cursor, view.column).
* **Depends on:** cursor-select; click-select (both change
  `mouse.rs`).
* **Model:** sonnet.
