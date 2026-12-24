# Back returns the cursor to the line it was on

As a reader of a list or a text with long lines
I want Back to put the cursor on the line I left
so that I can go on with the next hit.

## Refinement

* **Found 2026-12-23** by the review of list-cursor-by-entry; older, the same
  in a plain text file.
* History keeps the top of the screen as a source line. When the line at the
  top was cut (its first rows above the screen) Back puts its first row at the
  top, everything moves down, the cursor's line can fall off the screen, and
  the cursor is moved to another line.
* Width 20, height 7, entries of 6, 5, 1 and 1 rows: `G`, go to another file,
  `nav.back`: the cursor was on entry 4 and is on entry 2. About 2% of follows
  in random small views; none in 468 at 80x24 with entries of up to 4 rows.
* From the review of search-place-mode-off: in one-line JSON, after `/` and
  Escape, leaving the document and going Back shows row 0; without the prompt
  it shows the place left. After Back on a lower screen the view and the
  session can be a line or more apart.

## Acceptance criteria

- [x] After Back and Forward, and `nav.jump`, the cursor is on the line it
      was on, and visible, whatever row of a wrapped line was at the top
      (property over random documents and views, in text and in lists).
- [x] Where the view has not changed size the screen is the same as before.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core (what a history place
  holds). **Split roles** (P100). Reviewed before its merge.
* **Points:** 5 (3 before the contract). **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-24)

* **Tests:** `crates/pathlamp-tui/tests/back_keeps_place.rs` (red),
  `back_keeps_place_guards.rs` (pass today), shared viewer in
  `back_keeps_place_common/`.
* **Faults seen.** A cut top line comes back at its first row, and the
  cursor can move to another line. A cursor on a later row of a wrapped
  line comes back on the first row, also under an uncut top. One-line
  formatted JSON comes back at row 0 or at an unrelated row. After Back,
  entering the cursor mode puts it at the start of the line, not on the
  character left. After a resize while away the cursor can be on another
  line.
* **Already right:** help and the directory pane opened and closed, a
  table scrolled sideways, a directory document (it is cut again each
  time it is shown, so its top is never inside an entry), a jump within
  one file with the record view on.
* **A history place has to hold more.** It holds `pos` and
  `view {top_line, hscroll}`: not which row of the top line is at the
  top, nor which row of the screen the cursor is on. With the cursor
  mode off `pos` is the start of the cursor's line, so a later row of it
  is not known either. **This is a contract change** (`View` in
  pathlamp-model, `nav.update`, `nav.history`'s answer,
  `docs/architecture.md`, `docs/command-signatures.md`); the history is
  not saved to disk. Proposed, for the orchestrator to decide: optional
  `top_row` (rows of `top_line` above the screen, default 0) and
  `cursor_row` (the cursor's row on the screen) in `view` and as
  parameters of `nav.update`. Row counts hold at the width they were
  taken at; at another width they are hints and `pos` decides the line.
  A client-side memory by history index would avoid the contract but has
  to follow merged and removed entries.
* **Read into the criteria**, for the implementer and the review:
  * The cursor mode may stay off after Back (a jump leaves it); the
    tests enter it again and ask for the character left. Keeping it on
    passes too.
  * A directory is not asked to stay wrapped after Back, nor the record
    view to stay on after another file.
  * After a reload with lines added above, the same screen is asked
    for, not only the same line.
* **Points:** probably 5, not 3 (a contract field, pathlamp-core and
  pathlamp-tui). No split proposed.
* No existing test was changed. The whole tui suite was not run.

## Settled by the orchestrator (2026-12-24)

* P107: `top_row` and `cursor_row`, optional, in a location's `view` and in
  `nav.update`. The contract text is in `docs/architecture.md` and
  `docs/command-signatures.md`.
* The cursor mode may stay off after Back, as a jump leaves it; turned on, the
  cursor is on the character left.
* After a reload that only added lines above, the whole screen is the one
  left, as the tests ask.

## Implementer's notes (2026-12-24)

* **How:** `crates/pathlamp-tui/src/place.rs`. The view tells `top_row` and
  `cursor_row` with the lines; Back, Forward and `nav.jump` show the rows
  (`DocView::show_left`) while they show the location's line, else the line
  itself, on the screen. While only rows differ, `nav.update` is sent without
  the cursor's line, so that the session keeps its column (`n` goes on from
  it).
* **In the cursor mode no `cursor_row` is told:** the character says the row,
  on any screen, and its absence says that the mode begins there again.
* **A small memory in the client after all** (`Screens`, 1 000 places): the
  numbers do not say what screen they were counted on. It is found by path and
  numbers, not by history entry, so merged and removed entries do not concern
  it. It is needed for a top past the last full screen (a step to the last
  heading) and for a place picked while the history pane makes the text
  narrower. Forgotten, the numbers are hints.
* **What it could replace:** `held.rs` nothing: it finds the text again in
  another layout, which row numbers cannot. `away.rs`: closing the help on the
  same screen now goes the same way; the rest (a resize or a reload while the
  help or the directory pane is open) needs the text and stays. The search's
  `Origin`: its `past_end` is the same problem, but it is counted over
  reloads and relayouts while typing; left. `ViewState::restore` (Escape from
  `:`) still goes by lines; it belongs to command-prompt-keeps-column.
* **Two tests of `back_keeps_place.rs` cannot pass,** at the red commit
  neither: their premises are wrong.
  `a_later_row_of_a_wrapped_line_under_an_uncut_top`: three rows down scroll
  the view (`walk(2, 0)` and cursor row 2 is meant).
  `view_follow_on_a_hit_and_nav_back_returns_to_the_entry`: eight entries down
  leave an uncut top (`walk(7, 0)` cuts it). So corrected, both pass.
* **One property fails now and then:**
  `any_place_keeps_its_line_on_a_screen_of_another_size`, for a cursor on a
  space where the line breaks at the other width: it is not drawn there, and
  the cursor is on the next character. With that allowed, 4 000 cases pass.
* **Older tests changed,** all because Back now gives the screen left:
  `pane_close_place_cases.rs` (over the help: the screen left, not the first
  row of the line), `reload_then_move.rs` (Back and Forward together move
  nothing), `search_origin.rs` (on a lower screen the cursor is on the
  session's line). The oracle of the window tests has the change of
  meaning too, in rows of the whole layout (its `show_rows`), and the
  properties compare the two numbers.
* **Remaining, by a probe of random places** (15 of 7 120 on the same screen,
  where the branch point had about 4 of 10): the cursor mode begun again after
  the directory pane, which is no Back; a help made again for another width; a
  top past the end that opening the directory pane had moved; the divider of a
  table in the cursor mode.
* **After the review (2026-12-24):**
  * On a screen that is not the one left, Back goes to the text left, not to a
    row number: `Screens` keeps where in its line the cursor's row began and
    ended. The session's offset wins when that row showed it (a match), else
    the start of the row. The session is told nothing of this, so `n` still
    goes on from the match. On a screen not known (a script told the place,
    the file changed above it) the offset decides unless it is the start of
    its line; only then are the numbers hints.
  * A place without `cursor_row` is read by its offset; `top_row` 0 is the
    same as left out.
  * Rows alone are told only while the session holds the lines the view told
    it last, so what a script told is left as it is.
  * The cursor mode begins on the character left after Back (and the help)
    only, and once: not after a search aborted with the mode turned off.
  * Older, found by the runs, on `main` too: `[view.cursor col, pane.open]`
    in one request leaves the end of the cursor mode untold until the next
    turn, so that Back has the column or not by chance; and after a search and
    `view.wrap` off in a line of several pieces, `view.column` can show the
    last row of the screen blank.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed; full `xtask ci`
passed. The orchestrator corrected three tests (two starting places that were
not what they said, a space that is not drawn). The first full run failed in a
window property: the frozen oracle had the old Back, and learned the new rule
in a commit of its own. An opus review found Back on unrelated text in one-line
JSON on another screen, and two small faults for scripts: fixed, red tests
first. Back shows the screen left in 99.8% of random returns, 58% before.
