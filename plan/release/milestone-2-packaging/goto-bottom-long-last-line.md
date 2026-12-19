# Going to the bottom keeps the cursor on the screen

As a reader of a file whose last line wraps to many rows
I want `view.goto` `target=bottom` to put the cursor where I look
so that the next motion or reload does not move the screen.

## Refinement

* **Found 2026-12-19** by reload-place-regressions (reproduced): the top
  goes to the end of the line, the cursor to its first row, off the
  screen. A reload then goes to the cursor.

## Acceptance criteria

- [x] After `target=bottom` the cursor is on a row of the screen, for a
      last line longer than the screen, wrapped, and formatted.
- [x] A file whose last line has one row behaves as before.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-19)

* **`target=bottom` puts the cursor on the document's last row**, with the
  top at the last full screen (`go_to_bottom` in
  `crates/pathlamp-tui/src/motion.rs`), whatever that row shows: the end
  of a wrapped line, the last row of a formatted document, the bottom of a
  code block's frame, a rule, a blank line, the last row of a wrapped
  table row. The line reported is the last source line the row shows, so
  for joined lines not the first of the row
  (`DocView::place_at_last_line_shown` in `held.rs`). The column cursor is
  on a character of the row, or on the row when it draws none.
* **The place kept** over a reload or a new layout is the text of the last
  row, not the start of the line.
* **`G`** (`target=line` with no value) is unchanged: the last row of the
  last source line. It cannot leave the cursor off the screen: its top is
  the lower of that row and the last full screen. The two keys differ
  where the last source line is not drawn last (a link definition at the
  end), and in the line reported for a row of joined lines: `G` says the
  first one the row shows.
* **A step down at the bottom of a directory that wraps** stays where it
  is. It went up to the first row of the last entry and could move the
  screen; `G` then `j` did so before, and `end` would have from now on.
* **The cost.** The cursor at the start of the line and the top at its end
  made the window hold the whole line. Now every height is measured and
  only the pieces near the screen are laid out. The first
  `view.goto target=bottom`, last line of 16 MiB, 100x30, in ms (one run
  each, with other work on the machine):

  | | before | after |
  |---|---|---|
  | ASCII, debug | 8977 | 16 |
  | ASCII, release | 1404 | 12 |
  | not ASCII, release | 3095 | 2664 |
  | not ASCII, debug | not measured | 12441 |

* **Left: a long line that is not ASCII is slow to measure.** The time is
  the height pass over the line: `heights_pieces` in
  `crates/pathlamp-layout/src/pieces.rs` counts the rows of printable
  ASCII, and lays out every other piece to measure it. `G` has it too
  (release 1537 before, 2854 after, the code the same). A reload with the cursor at the bottom
  measures down to it again: release 2924, where it was 75 while the
  cursor went to the start of the line; after `G` it was 1612 before.
* Tests of this step: `crates/pathlamp-tui/src/window_tests/bottom.rs`, and
  one in `crates/pathlamp-tui/tests/dir_wrap.rs`.

## Verified (2026-12-19)

Orchestrator: every red commit red; `ci --affected` passed. Decided: the
cursor goes to the document's last row. Merged and ticked. What is left
for a line that is not ASCII: long-line-not-ascii-heights.
