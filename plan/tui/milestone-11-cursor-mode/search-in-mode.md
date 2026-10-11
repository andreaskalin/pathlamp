# Searching moves the cursor in the cursor mode

As a reader in the cursor mode
I want `/` to take me to the text I am after
so that I can put the cursor, or the end of a selection, on a word far
away without leaving the mode.

## Refinement

* Found by Andreas (2026-10-11, P48): `/` left the mode, because
  opening the prompt and any jump left it (`cursor-select`).
* In the mode, opening the search prompt (`/`, `?`) keeps the mode.
  Accepting the search puts the column cursor on the first character
  of the match it goes to; with an anchor set the selection extends to
  there. Cancelling returns the cursor to where it was. `n` and `N`
  (`search.next`, `search.prev`) move the cursor to the next and
  previous match and keep the mode.
* The incremental search shows matches while typing as it does
  outside the mode; the cursor moves when the search is accepted.
* Other jumps still leave the mode: history, a link, a mark, another
  document, a pane taking the focus, the command prompt (`:`).
* The status line keeps the mode's word while the search prompt is
  open, as far as the prompt leaves room.
* The orchestrator walks through `v / word enter v e y` in a real
  terminal before the story is ticked.

## Acceptance criteria

- [ ] In the mode, `/`, a word and `enter` leave the column on, the
      context `cursor`, and the cursor on the first character of the
      match the search went to; `esc` in the prompt leaves the cursor
      where it was and the mode on.
- [ ] `n` and `N` in the mode move the cursor from match to match;
      at the last match what the search does outside the mode happens
      and the mode stays.
- [ ] With an anchor set, accepting a search and `n` extend the
      selection to the match's first character, and `y` copies from
      the anchor to there.
- [ ] A match on a row off the screen scrolls the view as a search
      does outside the mode, and the cursor is on it.
- [ ] `:` in the mode, a followed link, `nav.back` and a pane taking
      the focus still leave the mode.
- [ ] Outside the mode the search behaves as before.

## Execution notes

* **Crates:** codeless-tui (the prompt and the search's client side,
  `column.rs`, leaving the mode in `view.rs`).
* **Commands:** none new (prompt.open, search.next, search.prev,
  view.cursor).
* **Depends on:** rows-and-cursor.
* **Model:** sonnet.
