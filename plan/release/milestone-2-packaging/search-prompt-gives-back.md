# Escape from the search prompt gives back all it took

As a reader who pressed `/` and thought better of it
I want everything as it was, not only the screen
so that `n` still goes to the next match of my last search.

## Refinement

* **Found 2026-12-23** by the review of search-place-mode-off; all older.
* `/zz` Enter, `/` Escape: `n` does nothing and the highlights of `zz` are
  gone, as the prompt begins a search for an empty pattern.
  `docs/commands.md` describes this for `search.next`, but `less` and vim keep
  the last pattern, and a reader who cancels has not asked for a new one.
  The same after a pattern that was typed and then cancelled.
* `/` closes the record view, and Escape does not open it again.
* With the directory pane focused over the help, a results list or a diff, `/`
  takes the focus from the pane, and Escape does not give it back.

## Acceptance criteria

- [ ] After Escape from the search prompt, whatever was typed, `n`, `N` and
      the highlights are of the last accepted search, as before the prompt.
- [ ] The record view and the focus are as before the prompt.
- [ ] `search.start` and `search.abort` by command do the same; the
      descriptions of `search.next` and `search.abort` say it.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After
  search-place-mode-off. Reviewed before its merge.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
