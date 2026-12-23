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

## Acceptance criteria

- [ ] After Back and Forward, and `nav.jump`, the cursor is on the line it
      was on, and visible, whatever row of a wrapped line was at the top
      (property over random documents and views, in text and in lists).
- [ ] Where the view has not changed size the screen is the same as before.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core (what a history place
  holds). **Split roles** (P100). Reviewed before its merge.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
