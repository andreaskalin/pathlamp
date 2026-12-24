# With the cursor mode off, a search begins and ends without moving the screen

As a reader without the cursor mode
I want opening and cancelling a search to leave the screen alone
so that I am where I was.

## Refinement

* **Found 2026-12-20** by search-return-place and its review; older, the
  same on `main` (dc744a81). With the cursor mode on it is fixed there.
* When the screen begins in the middle of a wrapped line, opening the
  prompt puts the top on that line's first row: top 59 to 56, the cursor
  from row 66 to 65, while the session stays on line 34. Escape does not
  bring it back. In another case the view was on line 51 and the session
  on 53.
* Beside it, with the cursor mode on or off: in the directory pane, hidden
  files shown while a search is typed, then Escape: the cursor goes back to
  line 11, which is another file by then.

* From the test writer of reload-while-typing: with the mode off, a reload
  that removes the match, or adds a nearer one, while a search is typed
  leaves the view at the old match (line 41, top 38). A viewer that had the
  new text from the start goes back to where the search began, or to the
  nearer match. Enter after a removed match differs in the same way.
* From the review of format-and-abort-place (2026-12-23), older: a search
  begun by command and left running, cursor mode off: `search.start` at line
  40, read on to line 90, then `/` and Escape: the view is at line 40, and
  `/z` Enter searches from line 40. The prompt has to begin a search of its
  own at the place shown. With the mode on it is right.
* Also there, older, scripts only: after another document was shown,
  `search.abort` puts the top one row off, in one-line JSON at row 0 instead
  of 20, where `docs/commands.md` says "exactly".

## Acceptance criteria

- [x] With the cursor mode off, opening a search prompt moves neither top
      nor cursor, and Escape with no new layout gives the same screen; the
      view and the session are on the same line.
- [x] After a new layout while typing, Escape goes to the text the search
      began at, as with the mode on.
- [x] A reload that removes the match, or adds a nearer one, while a search
      is typed shows what typing it in the new text shows.
- [x] `/` after a search by command was left running begins at the place
      shown, and Escape goes back there.
- [x] In the directory pane Escape goes back to the entry the search began
      at when the listing has changed.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-return-place: use its origin (`search_mode.rs`, `held.rs`).
* **Points:** 5 (3 before the directory pane and the search left running). **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

Tests: `search_place_mode_off.rs` (29, all red on 31cdfe93) and
`search_place_mode_off_guards.rs` (7, green), in
`crates/pathlamp-tui/tests/`. No existing test was changed.

* The top moves in wrapped text, Markdown paragraphs, code, results lists
  and one-line formatted JSON (there to row 0). On a lower screen Escape
  also leaves the view and the session on different lines.
* Escape after a new layout is compared with a viewer that had the same
  change and no prompt, as with the mode on (a guard shows that the mode
  on passes that).
* A reload is compared with a viewer that had the new text first
  (`reload_while_typing_common`).
* Directory pane: `dir.toggle_hidden` and `dir.sort` while typing, mode on
  and off, compared with the same change and no prompt: same entry, same
  screen. The session goes back to a line number, so the fix may need
  more than pathlamp-tui.
* Already right: typing on after a new layout, Enter to a far match, `n`
  and `N`, the sideways scroll, the prompts of a pane.
* Not pinned: `search.abort` after another document was shown and left
  again. `nav.back` has lost the row already (it is line-based, as the
  session's view is: `top_line`), before the abort; `docs/commands.md`
  promises the location and view of `search.start`, which have no row. No
  acceptance criterion asks for more.

## Settled by the orchestrator (2026-12-23)

* `search.abort` after another document was shown stays as it is: "exactly" in
  `docs/commands.md` is what the session keeps, a top line. No criterion.
* In the directory pane Escape goes back to the entry the search began at, on
  the row it would have had without the prompt, as the tests have it.

## Implementer's notes

* **One rule** (`search_mode.rs`, its module comment): each search of the
  session has one place it began at, taken when the prompt opens or when the
  view first sees a search a command began. The view shows it again when the
  session says that this search is back (`Session::search_returned`), and for
  nothing else. The cursor mode and who began the search make no difference.
  The prompt always ends a search left running and begins its own.
* **Gone:** the origin's two kinds and their two ways of being taken and
  shown, and the comparison of locations that told Escape. The reload code of
  reload-while-typing now serves the mode off too, unchanged but for the line's
  start standing in for the cursor's character.
* **The directory pane:** the session remembers the path of the entry
  (`LiveSearch::entry` in pathlamp-core) and finds it in the new listing, as
  the start, the view and the history entry of an accepted search. So a next
  character is searched from the entry as well. A filter that hides the entry
  works as before.
* **Changed with the cursor mode on,** found by the comparison:
  * Escape after a jump within the document made by a script while typing is
    the exact screen; it was the line at the top.
  * A search that is back after another document was shown puts the cursor
    where the session is; it could stay on another row, with view and session
    on different lines.
  * Escape gives back a top past the last full screen.
* A pane that takes or gives back the focus lays the document out again with no
  search made: the view does not go back then (`Moves::back_at`).
* **Seen, not changed** (older): formatted one-line JSON after another document
  was shown, and a place left on a taller screen, can leave the view a line off
  the session.
* Tests of this step: `search_origin.rs` (pathlamp-tui) and
  `search_filtered_directory.rs` (pathlamp-core).
* **After the independent review:** a search begins at the line shown when the
  view had to bring its cursor onto the screen, off the session's line
  (`ViewState::tell_place_shown`). A top past the last full screen comes back
  only on a screen of the same height (`Origin::past_end`). A search started
  over one in progress keeps its directory entry. A held place is also of the
  line in its row, so scrolling away and back does not bring an old one back
  (`Anchor::placed`; found by the twin probe). Left as on `main`: Escape gives
  back the sideways scroll after `view.wrap` or `view.format` while typing, and
  on a lower screen keeps the text the search began at. Such a top past the
  end also comes back after a reload of the same text, where a viewer with no
  prompt shows the last full screen.

**Verified (orchestrator, 2026-12-24):** `xtask red` 8 of 8; full `xtask ci`
passed in the second run. The acceptance tests are unchanged by the implementer; the
orchestrator corrected one that forgot that a search wraps. An opus review
with twin viewers (45,560 rounds, one of the two opens a prompt and cancels)
found two regressions and a gap, fixed with red tests first, and its probe
found a third defect; in the last runs no opening and no Escape without a new
layout moved the screen. The small changes with the cursor mode on, listed in
the notes, are accepted. Older faults it found: search-prompt-gives-back.
The first full run failed in `xtask/tests/smoke.rs` (smoke-test-busy); the second passed.
