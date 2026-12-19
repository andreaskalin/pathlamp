# A reload keeps the cursor and the screen where they were

As a reader of a file that an agent is writing
I want a reload to leave my cursor and my screen where they are
so that I do not lose my place every time the file is saved.

## Refinement

* **Found 2026-12-19** in GitHub run 50473976074 on `main` (c2c480c2),
  job `linux-musl`: `crates/pathlamp-tui/tests/format_jsonl.rs`
  `an_appended_line_is_formatted_after_a_reload` (line 153): after
  `view.goto` line 5 the screen showed records 3 and 4.
* **Reproduced every time** with a sleep of 400 ms after that test's
  `view.goto`: the watcher's own reload (revision 3, same text) then
  comes after the jump, and the cursor goes from line 5 to 4 and the top
  from layout line 70 to 49. With plain text of six lines that each wrap
  to many rows, a `doc.reload` of the unchanged file keeps the cursor on
  line 6 but moves the top from 88 to 84.
* **Cause:** the place kept over a reload holds the top as a source
  line (`top_line`). `follow` puts the top on the first row of that line
  (`DocView::show_line` and `show_place`, `crates/pathlamp-tui/src/view.rs`,
  about line 904), though it was in the middle of it. The cursor can then
  be below the screen, and `settle_at` pulls the cursor up to the screen
  instead of the screen down to the cursor.
* **Wanted:** on a reload of the document shown, the cursor stays on its
  source line (as re-anchored), and on the same row of the screen as
  before where the document allows it. With unchanged text nothing
  moves. Opening, `nav.back` and the other callers of `show_line` are
  not changed, but for one rule: the cursor is never moved to fit the
  top.

## Acceptance criteria

- [x] Formatted JSON Lines, the cursor on the last record and the top in
      the middle of another: after a `doc.reload` of the unchanged file
      `view.info` has the same `cursor` and `top`.
- [x] The same for plain text with wrapped lines, with the cursor in
      the middle of the screen too.
- [x] A line appended to the file: cursor and top are unchanged.
- [x] Lines inserted above the place: the cursor is on the same text, on
      the same row of the screen.
- [x] `an_appended_line_is_formatted_after_a_reload` passes with the
      watcher's reload arriving after the jump.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-19)

* `follow` (`crates/pathlamp-tui/src/view.rs`), in its branch for the
  same document at another revision, now takes `DocView::held_place`
  from the old layout before it is replaced: the cursor's row within its
  source line and its row on the screen. After the layout,
  `DocView::show_held` puts the cursor on that row of the line (kept
  within the line's rows) and the top that many rows above it, then
  settles; the cursor is never moved to fit the top. Other callers of
  `show_line` and `show_place` are unchanged.
* The offset of the location is used only where a later source line of a
  joined paragraph starts no row of its own; otherwise it would put a
  formatted record's cursor on the wrong row.
* The rows are found through `locate_from`, which slides the window.
  As built here this measured the whole of a last source line, however
  long (the line after it was asked for, and there is none); since
  reload-place-regressions a reload measures down to the cursor's row
  and the screen, for a last line as for any other.

## Verified (2026-12-19)

* Orchestrator: `xtask red`: 3da452da and 19ccbbd5 red; `ci --affected`
  passed. Merged and ticked. The fifth criterion is tested without the
  timing, by `a_second_reload_of_the_unchanged_file_keeps_the_jump_to_a_line`.
* A JSON Lines file of 12 000 records keeps its place too: its plan is
  always made on the spot. A JSON file whose plan is made by a job does
  not: reload-place-while-formatting.

## Review (2026-12-19)

The day's review found two regressions from this story (a jump after a
reload; the cost of a long last line, so "no whole-document measure" does
not hold there): reload-place-regressions. Markdown was not covered:
reload-place-markdown. Change marks undo the place: relayout-keeps-place.
