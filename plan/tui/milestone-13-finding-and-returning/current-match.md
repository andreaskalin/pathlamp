# The current match stands out

As a reader who searches
I want the match the search moved to drawn unlike the others
so that I see at once where I am.

## Refinement

From the backlog, as it stood 2026-12-26:

* **Finding the match a search moved to.** After `/`, it is hard to
  see where on the screen the match is (Andreas, 2026-10-28). Today
  every visible match is drawn reversed alike
  (`crates/pathlamp-tui/src/search_marks.rs`), and the core knows
  which one is current (`search.start` and `search.update` answer
  it as `match`). Ideas: a short flash on the
  current match after each jump; a marker in a side column on its
  row; and, cheapest, a style of its own for the current match, as
  vim and less give it. Related to the column of `FILE:LINE:COL`
  above (one place shown that is neither the cursor nor a selection).
  Not decided which.

* The cheapest of the ideas is taken: a style of its own, as in `less`
  and vim. It must be told apart without colour too.

## Acceptance criteria

- [ ] After `/`, `n` and `N` the current match has a style of its own and
      the others keep theirs.
- [ ] It can be told apart in both built-in themes, and with `NO_COLOR`.
- [ ] Over a reload and a resize the style stays on the current match.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-theme.
* **Depends on:** nothing.
* **Split roles** (P100).
* **Model:** sonnet.
