# Escape from a search goes back to the place after a new layout

As a reader in the cursor mode
I want Escape to take me back to where I began a search
so that a reload or a resize while I type does not lose my place.

## Refinement

* **Found 2026-12-19** by the evening's review; older than that day.
* In the cursor mode, with a search being typed, a new layout (line
  numbers, a resize, a reload with lines added above) and then Escape or
  one more key: the cursor is two lines off and at the top of the screen.
  `Moves::row` (`crates/pathlamp-tui/src/search_mode.rs`) is a row of the
  layout from when the prompt opened. From the code, arriving change
  marks do the same.
* `docs/configuration.md` ("Files that change") promises the place.
* reload-then-command has the same point for a reload: it is done here.

## Acceptance criteria

- [x] In each of the cases, Escape and one more typed character go from
      the text the search began at, on the same row of the screen.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-20)

* **The place a search began at is a held place**
  (`crates/pathlamp-tui/src/held.rs`), not a row number. It is taken when
  the prompt opens (`ViewState::begin_search` in `search_mode.rs`), and
  is of that search and that document only: it ends when the session's
  search is over, is another or is of another document.
  Escape, and a line with no match, show it again as any place is shown
  over a new layout, so several changes and changes back do not drift.
* **The next match typed after the rows changed** is gone to from that
  place: the view is put there first, then on the match. Changed means
  another shape of the layout, another revision, or links woven in with
  another number of rows. Else a typed character does what it did, also in
  the directory pane, which is laid out anew at every character.
* **A reload:** the session finds the search's start again already; the
  view asks it (`Session::search_start`, hidden, not a command) and does
  not search for the text a second time. `DocView::show_reloaded` is the
  one step that shows a place in the text of a reload. It counts the
  place anew there: the row counted in a line the reload changed was
  another text at the next new layout, with a search and without one.
  Without the column cursor the session knows only the line, so the text
  held (how far into the line the reader was) stays while it is still on
  the row counted; only else it becomes the start of that row.
* **Changed for the reader beyond the criterion:**
  * Escape also gives back the top when the screen began in the middle
    of a wrapped line; it went to that line's first row.
  * A typed character may scroll once after a new layout although the
    match was on the screen, when it was not on the one the search began
    on.
  * On a screen made lower meanwhile, Escape goes to the text the search
    began at. The same resize without a search leaves the cursor on the
    nearest row that is left.
  * In the cursor mode `/` begins at the cursor also when a script has
    left a search of its own in progress; it began where that one did.
* With the cursor mode off nothing changed for a search.
* Tests of this step:
  `crates/pathlamp-tui/tests/search_return_place_cases.rs`.

Orchestrator, 2026-12-20: the two acceptance tests of a character typed
after a reload had a wrong premise and were changed. They typed it with the
command `prompt.edit`, which leaves the message `reloaded` on the screen,
while the viewer they compare with had pressed a key, which clears it. They
now press a key, as the reader does. The assertions are as they were.

The viewers of `mouse_select_common` no longer watch their file: the
watcher's late event reloaded it once more in the middle of a comparison
(4 of 150 runs failed; 0 of 300 after). What that reload did to the cursor
is older than this story: reload-while-typing.

## Verified (2026-12-20)

Orchestrator: `xtask red`: 10 of 10 red commits red. `ci --affected`: 444 of
445 test programs passed; `send_ui` failed because another program on the
machine (a Codex sandbox) had a `.git` in `/tmp` for a tenth of a second, so
that `/tmp` was the project root. Shown: five tests of `send_ui` fail the
same way with a `.git` above the temporary directory, by exactly the bytes
seen. Reviewed twice before the merge; the reviews found three regressions
that the tests had missed, all fixed here. Merged and ticked. Left, filed:
reload-while-typing, search-place-mode-off, format-and-abort-place,
reload-character-above-top.
