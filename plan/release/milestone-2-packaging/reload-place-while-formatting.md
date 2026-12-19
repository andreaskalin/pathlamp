# A reload keeps the place in a document formatted by a job

As a reader of a large formatted JSON file
I want a reload to keep my place there too
so that large files behave as small ones.

## Refinement

* **Found 2026-12-19** by reload-keeps-screen. JSON and XML over 256 KiB
  (`INLINE_BYTES`, `crates/pathlamp-core/src/format.rs`) are formatted by
  a job. After a reload the view shows the text as written until the
  job ends, and `set_document_format` (`crates/pathlamp-tui/src/view.rs`)
  then goes back to the place in the text as written, not to the one the
  reader had before the reload.
* Measured with 4000 records, the top at layout line 2700, after a
  `doc.reload` of the unchanged file:
  * many source lines: the top is 2698 (the same before
    reload-keeps-screen);
  * one source line, with `format.max_line` raised above its default of
    64 KiB: the top is 6923, another record altogether (0 before
    reload-keeps-screen).
* **Fix:** the place held before the reload (`Held`) is kept until the
  plan is there, and dropped when the reader moves meanwhile.

## Acceptance criteria

- [x] Both cases above: after the job ends, cursor, top and screen are
      as before the reload.
- [x] A motion while the job runs wins over the held place.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet.

## As built (2026-12-19)

* **What a reload of an unchanged large JSON file does.** Observed with
  the job held: `format.reason` is `pending` right after the reload; the
  plan is not reused. `doc.reload` calls `cancel_formatting`
  (`crates/pathlamp-core/src/commands/doc.rs`), which drops what
  `Formats` made for the path and cancels its job, so `Formats::of`
  starts a new job for the new revision, as it does for a changed file.
  The writer's observation came from a test that did not assert
  `pending` in the unchanged case. The place was wrong all the same
  because the view shows the text as written while the job runs, and
  `set_document_format` then took the place from that view (cursor on
  the first row of its source line, top at the cursor): the screen row
  was lost, and for one source line the cursor row too. No separate bug,
  but a possible saving left alone: an unchanged text makes a new plan
  (a job) at every reload.
* **Approach.** `DocView::pending_held` (`crates/pathlamp-tui/src/view.rs`)
  keeps the `Held` of `follow` together with an `Anchor` (global
  cursor, global top, horizontal scroll and the column cursor's offset) taken after the reload laid
  the as-written view out, while a job is pending. A further reload
  keeps the original `Held` when the view still stands on the anchor,
  and takes a new one from the text as written otherwise. At the end of
  the job `format::refresh` calls the new
  `ViewState::resume_document_format`, which puts the cursor on its row
  of the source line and its screen row with `show_held` when the view
  still stands on the anchor; `set_document_format` (`view.format` by
  the reader, `format.auto`) is as it was. Any motion changes the
  anchor, so it wins; the column cursor was left out of the anchor at
  first, and a motion of it along its row went unseen (unit test
  `the_column_cursor_moving_along_its_row_changes_where_the_view_stands`).
  The anchor is taken at the end of `follow`, after the column cursor of
  a reloaded document is placed again. The held place ends with `clear_format`: another
  document, formatting turned off, an invalid text, a new job.
* Tests: `crates/pathlamp-tui/tests/reload_place_repeated.rs` (three
  reloads with a record appended each time, many lines and one line; a
  scroll after two reloads wins).
* Tested through the dispatcher but not red before the fix: a column
  cursor moved along its row while the job runs, and a column cursor on
  before the reload that is not moved (both keep the column cursor on
  the screen and the session cursor where it is). They hold with and
  without the column in the anchor, because the column offset itself
  survives the layout; the unit test is the red one.

## Verified (2026-12-19)

Orchestrator: `xtask red`: c6e01e97, 182802c5 and 9607b5f1 red;
`ci --affected` passed. Merged and ticked.
