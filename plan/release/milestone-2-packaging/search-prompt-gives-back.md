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

- [x] After Escape from the search prompt, whatever was typed, `n`, `N` and
      the highlights are of the last accepted search, as before the prompt.
- [x] The record view and the focus are as before the prompt.
- [x] `search.start` and `search.abort` by command do the same; the
      descriptions of `search.next` and `search.abort` say it.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After
  search-place-mode-off. Reviewed before its merge.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

Tests: `search_gives_back.rs` (pathlamp-core, 8, red),
`search_prompt_gives_back.rs` (pathlamp-tui, 17, red) and
`search_prompt_gives_back_guards.rs` (8, green). Most compare with a
viewer that had the same done to it and no search prompt.

Changed tests:

* `search.rs`: the test of a step after an abort pinned the aborted
  pattern; it now asks for the accepted one (red). Four others used
  `search.abort` to end a search and repeat its pattern; they accept it
  or leave it in progress (green before and after).
* `search_highlight.rs`: `n` after Escape marked the cancelled pattern;
  it is now accepted first (red).

Read as follows, for the orchestrator to settle:

* With no earlier accepted search, `n` after Escape is the answer before
  the prompt, `search.no_pattern`, not a step to what was cancelled.
* A pattern given to `search.start` counts as accepted only after
  `search.accept`. While it is in progress `n` is of it, as today.
* After a reload while typing only `n` and `N` are compared; the
  highlights are either none, as without a prompt, or the accepted
  pattern's.

Already right: what an accepted search replaces, `n` while a search by
command is in progress, the find and filter prompts, Enter from the
record view and from a focused pane, `/` in the directory pane (its
find).

Not pinned:

* Enter on an empty line. Today it aborts, so it follows Escape; the
  docs do not say whether it should repeat the last search.
* The record view and the focus after another document was shown while
  the prompt was open.

## Settled by the orchestrator (2026-12-24)

* A pattern counts as the last search only when it is accepted
  (`search.accept`, Enter). With none accepted before, `n` after Escape gives
  `search.no_pattern`, the answer before the prompt.
* After a reload while typing the highlights are none or the accepted
  pattern's, as the reload leaves them; `n` and `N` are pinned.
* The wording proposed for `search.abort`, `search.next` and `search.matches`
  is accepted; the implementer writes it.
* For Andreas, not in this story: whether Enter on an empty `/` line repeats
  the last search, and whether `n` goes backward after `?`, as in `less` and
  vim. Today: it cancels, and `n` is always forward.

## Implementer's notes

* **The core:** a search in progress has its own query and matches
  (`LiveSearch`), and `search.next`, `search.matches` and `search.clear` are
  of it while it lasts. The last accepted search of a document (`Searched`)
  is written by `search.accept` only, so an abort has nothing to restore.
  Gone: the copy of all matches made for each character typed.
  `search.clear` during a search is of that search: after an abort the marks
  of the accepted one are back.
* **The view:** what a search takes is in one place (`Took`, `search_mode.rs`),
  taken with the place it began at and given back once, when the search has
  ended there (`give_back`): the record view, the focus of the directory pane,
  and the column of the session's cursor. While the line is typed, also with
  no match, the record view stays closed and the focus is on the document.
* **The column** was found by the twin probe: without the cursor mode the
  prompt told the session the start of the line, so after `/zz` Enter, `/`
  Escape, `n` stayed on the same match. In the cursor mode the same holds at
  a match in text that is not drawn (a link's target). A search still begins
  where the view has the cursor; the view's top is told only when the session
  does not know it.
* **A prompt opened over itself the other way** (by command) keeps the place
  the first began at, as it did the same way.
* **Not given back:** the record view after a reload or after another document
  was shown (both end it with no search too).
* **A motion in the record view** now counts as one (`Anchor::record_line`): a
  new size after Escape and `j` put the column cursor back.
* **Seen, not changed** (older): a view whose cursor was brought onto a lower
  screen or taken from a filtered listing can be a line off the session, and
  Escape then leaves the session on the line shown; a new size without a
  search puts the session's cursor at the start of its line, so `n` finds the
  same match again.
* Tests of this step: `search_in_progress.rs` (pathlamp-core) and
  `search_took.rs` (pathlamp-tui).
* **After the independent review:** over a reload while typing the session's
  cursor is found again as the session finds its location
  (`took_over_reload`), so it is where it is without a prompt. A prompt opened
  the other way goes on only with a search in the document shown. A command
  that says where the focus is, or whether the record view is on, wins over
  what was taken. An accepted search hands its matches over, uncopied.
* **Left as on `main`:** `n` to another match in the same line and then `v`
  puts the column cursor on the match before; as the record view closes, the
  column cursor is drawn at the column kept by `j`, not on its character.

**Verified (orchestrator, 2026-12-24):** `xtask red` 9 of 9; full `xtask ci`
passed. The acceptance tests are unchanged by the implementer. An opus review
(424,640 model commands, 85 scenarios on both trees) found that Escape after a
reload while typing put the session on another column, and two small faults for
scripts: fixed, red tests first. Its batch case is in reload-then-command; the
`:` prompt's is command-prompt-keeps-column. A script that ran `search.start`,
`search.abort` and then `search.next` now gets the last accepted search or
error 1002, as decided.
