# A lower screen scrolls instead of moving the cursor

As a reader who makes the terminal lower
I want the cursor to stay on its text
so that I do not lose my place or my match.

## Refinement

* **Found 2026-12-24** by resize-keeps-match: when the terminal is made lower and
  the cursor's row falls off the screen, the view takes the cursor along to the
  last row, in both modes (documented at `ViewState::attach`; a comment in
  `reload_while_typing_cases.rs`). vim, from general knowledge, scrolls and keeps
  the cursor: try it first. `less` has no cursor. Andreas was told on 2026-12-24.

## Acceptance criteria

- [ ] After a lower screen the cursor is on the same text, the screen is scrolled
      as little as that needs, and `n` goes on from the match; both modes, also
      while a search is typed.

## Execution notes

* **Crates:** pathlamp-tui.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
