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

## Acceptance criteria

- [ ] After Escape from the `:` prompt, the file finder and the heading
      finder, `n`, `N`, `g d` and a mark set at once are from where the
      session was, cursor mode on and off; not after a reload that changed
      the line.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-prompt-gives-back.
* **Points:** 1. **Model:** sonnet.
