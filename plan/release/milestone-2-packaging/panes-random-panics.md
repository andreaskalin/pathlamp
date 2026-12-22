# Panes, reloads and a narrow screen do not end the program

As a reader
I want no order of panes, reloads and formats to end pathlamp
so that I do not lose my place and my session.

## Refinement

* **Found 2026-12-20** by the review of reload-while-typing: 116 of 2400
  random runs with panes and reloads panic in a debug build, the same on
  `main`:
  * an index out of range at `crates/pathlamp-tui/src/window.rs`, about line
    854 (81 runs); one case had a JSON file shown formatted, then the help
    and the directory pane;
  * `size.width - left` overflows at `crates/pathlamp-tui/src/view.rs`, about
    line 2462 (30 runs); one case was a screen of 33 columns when `-` opened
    the directory pane;
  * the assertion in `crates/pathlamp-core/src/commands/open.rs`, about line
    484 (5 runs): history-pane-stale-entry.
* No minimal steps yet. The index out of range ends a release build too; what
  the overflow does there is not known.

## Acceptance criteria

- [x] Minimal steps for the first two, each a test that fails before its fix.
- [x] A property over panes, the help, resizes down to 1 column, reloads and
      `view.format` never panics, in 2000 cases.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  reload-while-typing and history-pane-stale-entry.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-22)

Tests: `crates/pathlamp-tui/tests/panes_random_panics.rs`. All four fail on
the current code.

* **Index out of range** (`window.rs`, `&self.layout.lines[..(found + 1) - base]`),
  test `closing_the_directory_pane_after_a_resize_with_the_cursor_in_a_wrapped_line_does_not_panic`.
  Minimal steps, on a 40-line text file with long wrapping lines, screen
  40x12: open the directory pane (`pane.toggle dir`); `view.cursor` to line
  28, column 60 (this switches on the column cursor); `view.resize` to
  30x12; close the pane (`pane.toggle dir`). With column 1 instead of 60
  there is no panic. A JSON file shown formatted was not needed: the
  random search found the same panic on text, markdown and JSON.
* **`size.width - left` overflow** (`view.rs`, `render_body`): with line
  numbers on, a screen narrower than the line-number gutter. Test
  `a_screen_narrower_than_the_line_number_gutter_does_not_panic`: line
  numbers on, `view.resize` to 2 columns (text file). Test
  `opening_the_directory_pane_on_a_narrow_screen_with_line_numbers_does_not_panic`:
  resize to 3 columns, open the directory pane (`-`... via `pane.toggle`),
  line numbers on. A 33-column screen alone did not reproduce it; widths
  1 to 3 do, for text and JSON.
* **Property** `panes_the_help_resizes_reloads_and_formatting_never_panic`:
  2000 cases, 1 to 7 steps each, on a text, markdown or JSON file; steps
  are keys (`-`, F1, q, esc, j, tab, enter), pane open/close/toggle, help,
  `view.format`, line numbers, wrap, join lines, column cursor,
  `view.cursor`, scroll, `nav.back`, reloads after the file changed, and
  resizes down to 1x1. It fails on current code in 11 s (the overflow is
  found first, then it shrinks). Runtime when it passes is not known: a
  copy that swallowed the panics ran its 2000 cases in about 234 s in a
  debug build (many cases end early at a panic), so a green run may take
  4 minutes or more; the fix may want fewer cases or lighter documents.
  No persistence file for failures is written.

## As built (2026-12-22)

* **Index out of range** (`window.rs`, `DocView::row_of_text`). The
  directory pane's view was put back on its place after the pane had
  closed. Closing the pane lays its view out with no width, so it has no
  rows; putting a place back in it looked for the row of a character in
  that empty layout. The stale state was the place itself, not `found` or
  `base`. Only the column cursor on a character (column 60) takes that
  path; from a line's start (column 1) the lookup already copes with no
  rows. Fix: `DocView::show_held` (`held.rs`) does not look for the row
  of a character in a layout with no rows; it takes the line's start, as
  from column 1. The view is still put on the place and keeps it held, so
  the pane opened again shows the listing where it was left. Not a clamp.
  (A first fix skipped the closed pane's view in `ViewState::show_again`;
  it lost that held place, see the review follow-up below.)
* **`size.width - left` overflow** (`view.rs`, `render_body`). With line
  numbers on, a screen narrower than the gutter left no room for the text.
  The text was already laid out one column wide then, as for any narrow
  screen; only the room drawn in was counted without a floor. It is now
  `saturating_sub`: the gutter is drawn as far as it fits and no text,
  clipped at the screen's edge like the rest. The sibling sums nearby (the
  pane widths, the search marks, the selection and the column cursor)
  already saturate.
* **No further panics:** with both fixes the property passed its 2000
  cases, on text, markdown and JSON, in 251 s in a debug build.

**Orchestrator, 2026-12-22: the property's case count.** 2000 cases took
251 s in a debug build, too long for every run of the suite. The property
runs 64 cases unless `PROPTEST_CASES` says otherwise, as `heights.rs` in
pathlamp-layout does; the 2000 cases were run with `PROPTEST_CASES=2000`
before the merge.

## Review follow-up (2026-12-22)

A review found a regression from the first fix (`ViewState::show_again`
skips the directory pane's view while the pane is closed): the pane
forgets its place when it is closed and opened again. With the cursor on
`f14.txt` and the listing starting at `f12.txt`, `pane.close dir` then
`pane.open {"name":"dir","focus":false}` shows the cursor on the first
entry at the top; on main the listing comes back as it was. The same
when the help is shown in the area while the pane opens.

Failing tests, in `crates/pathlamp-tui/tests/panes_random_panics.rs`:

* `the_directory_pane_opened_again_unfocused_is_where_it_was_left`
* `the_directory_pane_opened_again_while_the_help_shows_is_where_it_was_left`

Both pass with the `show_again` edit reverted, and fail with it.

Fixed (2026-12-22): the `show_again` edit is reverted, and `show_held`
skips the lookup by character on a layout with no rows instead (As built,
first point). Both tests pass, with the first four.
