# A typed line number and a jump go to the same row for a blank line

As a reader of rendered markdown or a table
I want `10G` and a link to line 10 to put me in the same place
so that a line number means one thing.

## Refinement

* **Found 2026-12-28** by blank-last-line-after-reload; older. A blank line in rendered markdown or in a table often has no row. `nav.goto`,
  `nav.back` and a reload give the first row after it, or the last row (settled there). `view.goto target=line` (`10G`) and
  `view.cursor line=10` give the row before it, by another lookup (`locate` beside `locate_from` in `crates/pathlamp-tui/src/window.rs`);
  `view.cursor line=10 col=1` gives the row after.
* **Settled:** the row after, as for a jump, for all of them. Look for what else uses `locate` first: a mark, a click, the outline's place
  and the percentage may want the row that holds a line and not the next one.
* Beside it, if it is the same place: a link definition or a comment has no row either, and is not blank. There the view and the session name different
  lines after a jump, as before.
* **Settled 2026-12-28, after the tests:** only a blank line that is named by its number changes. A percentage is not a line number and keeps the row
  before; so do the switch from source to rendered, and a typed number of a link definition or a comment.

## Acceptance criteria

- [x] `view.goto target=line`, `view.cursor line=` with and without `col`, and `nav.goto` give one row for each blank line of a markdown
      file and a table; with and without the cursor mode (property).
- [x] What goes by the row that holds a line is as before.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After blank-last-line-after-reload.
* **Points:** 1. **Model:** sonnet (writer), opus (implementer).

**Verified 2026-12-28:** 6 red tests proven, one of them the property. One rule, `locate_named` in `window.rs`, for `view.goto target=line` and `view.cursor`; a percentage and the switch between source and rendered use `locate` as before. The property found one
more fault, mended: from a link definition the cursor could be on the row already, and the session was not told. Full `ci` of the two joined (12d750c5): passed, 13,752 tests.
