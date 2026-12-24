# Escape from the `:` prompt leaves the session's cursor where it was

As a reader who opened `:` and thought better of it
I want `n` to go to the next match, not to the one I am on
so that Escape changes nothing.

## Refinement

* **Found 2026-12-24** by the review of search-prompt-gives-back; older.
* `/zz` Enter, `prompt.open kind=command`, Escape, `n`: the same match again.
  Opening the `:` prompt or the file finder has the session go to the start of
  the line shown. The same fault that search-prompt-gives-back corrects for
  `/`, with its column (`Took::col` in `search_mode.rs`).
* Also when `:` is opened over an open `/`.
* Beside it, older, from the implementer of search-prompt-gives-back: `/zz`
  Enter, `n` to a second match in the same line, then `v`: the column cursor
  is on the match before, not on the one `n` went to.

## Acceptance criteria

- [ ] After Escape from the `:` prompt, the file finder and the heading
      finder, `n`, `N`, `g d` and a mark set at once are from where the
      session was, cursor mode on and off; not after a reload that changed
      the line.
- [ ] `v` after `n` and `N` puts the column cursor on the match gone to.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-prompt-gives-back.
* **Points:** 2. **Model:** sonnet.
