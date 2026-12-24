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

- [ ] After Back and Forward, and `nav.jump`, the cursor is on the line it
      was on, and visible, whatever row of a wrapped line was at the top
      (property over random documents and views, in text and in lists).
- [ ] Where the view has not changed size the screen is the same as before.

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
