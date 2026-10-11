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

As built:

* A search within the document is told from other jumps in
  `view::follow` by what it did to the history (`search_mode::classify`):
  `search.update`, `search.next`, `search.prev` and a cancel move the
  location with no history entry, where a link, `nav.back`, a mark and
  `nav.goto` push or step one. Accepting is the one search that pushes
  an entry, so `prompt/search.rs` flags it (`PromptState::searched`,
  taken by `prompt::take_searched`). A search run as a command
  (`search.next` through `ctl`) is told apart by the history alone; a
  bare `search.start` and `search.accept` through `ctl`, with no
  prompt, are a jump and leave the mode.
* The prompt: `column::leave_unfocused` asks `prompt::leaves_cursor_mode`,
  which is any open prompt but the search prompt. The `cursor` context
  stays under the `prompt` context, which wins while the prompt is open.
* Landing (`DocView::land`, called from `follow` after `show_line`): on
  `n`, `N` and accept the column cursor is placed with `place_column` on
  the line and column of the location; while the line is typed it keeps
  its row and its sticky column, and after a cancel (the location is the
  one saved with its view) it is on the first row of the line it began
  on, with its sticky column. The selection is not touched, so its
  free end follows the cursor as for any motion. The top of the view is
  the one before when the match's row was in it, else the one the
  search sets outside the mode (the match's line at the top).
* While the line is typed the column cursor is drawn at its place when
  that row is still on the screen the search scrolled to; when the
  search scrolled it away, the cursor is drawn on the row the view
  keeps in range (`settle`), at the same column, and comes back on
  cancel. The prompt takes the whole status row, so the word `cursor`
  is not shown while it is open.
* Profiles: `/`, `?`, `n`, `N` are the `document` context's in less, vi
  and emacs alike, and none of the three `cursor` contexts binds them
  (or `ctrl-s`/`ctrl-r`), so they fall through unchanged.
* Tests: `tests/cursor_search.rs`. No existing test needed changing.
