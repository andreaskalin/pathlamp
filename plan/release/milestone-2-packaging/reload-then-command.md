# Commands after a reload in one request see the new text

As a script author
I want a command after `doc.reload` or `doc.open` in the same request to
work on the text just read
so that I do not need a second request to be right.

## Refinement

* **Found 2026-12-19** by reload-place-regressions; older than that day.
* The view catches up with the session once per request. So after
  `doc.reload`, `view.goto` with `target` `line` counts in the text still
  shown: with two lines inserted above, 20 goes to the old line 20, now
  22. (Before reload-place-regressions the motion was lost.)
* `doc.close` and `doc.open` of a changed file in one request show the
  old text (reproduced): path and revision are the same, so the view
  keeps its layout.
* From the code: a reload while a search is typed in the cursor mode
  leaves the row to come back to (`Moves::row`,
  `crates/pathlamp-tui/src/search_mode.rs`) counted in the old text.
* The tests of reload-place-regressions that state the old-text line
  numbers change with this story.

## Acceptance criteria

- [ ] `doc.reload` then `view.goto`, `view.cursor` or `view.scroll` in one
      request does what they do in two.
- [ ] `doc.close` then `doc.open` of a changed file in one request shows
      the new text.
- [ ] Leaving a search begun before a reload goes back to the text the
      cursor was on.

## Execution notes

* **Crates:** pathlamp-tui, maybe pathlamp-core. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
