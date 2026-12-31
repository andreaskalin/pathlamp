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

## Adjusted (2026-12-31, against the code)

* **Read.** The viewer already knows the match without a new command: `SearchTrail` (`crates/pathlamp-core/src/commands/open/searching.rs:46`) has `led`, `led_to` and `led_end`: the start and end of the match last moved to, kept when the reader scrolls away, given up by `search.clear`, and by a reload that takes the match away. `far_hit.rs` uses it. **No contract change.**
* Matches are drawn reversed by a fixed attribute, without a class of the theme (`paint`, `crates/pathlamp-tui/src/search_marks.rs:126`, 140, 148).
* **Bold alone will not do:** the cursor's line is bold in both themes (`cursor.line`), and the current match is mostly on it. Underline alone is used for a picture in a match.
* **Look proposed:** reversed in yellow, and underlined. A new class `search.current` (`fg = yellow`, reverse, underline). Themes stay foreground-only (P91): reversed, the colour becomes the block, as for the change marks. Without colour the underline is left.
* vim marks the match under the cursor (`CurSearch`); less has no such thing. Here the match last moved to stays marked while the reader scrolls, so that it can be found again.

Acceptance criteria (replace):

- [ ] After `/` (also while typing), `?`, `n` and `N`, the match moved to has the style `search.current`, on all rows it goes over; the others keep theirs.
- [ ] With `NO_COLOR` it is told apart by the underline, also on the cursor's line.
- [ ] It stays through a resize, a change of options, and scrolling away; over a reload it stays when the match does.
- [ ] `search.clear` and whatever else ends the highlights ends it. In cursor mode the cursor is seen on it.
- [ ] A match within a drawn diagram or a formula is marked on the source that is then shown.

* **Crates:** pathlamp-tui, theme (`classes.rs`, both themes); the list of classes in the docs. **Split roles:** no. **Points:** 2. **Model:** sonnet.
* **Core 7:** what-each-action-ends makes the table of what ends the highlights. After it is best; before it, follow what `marks` does.
