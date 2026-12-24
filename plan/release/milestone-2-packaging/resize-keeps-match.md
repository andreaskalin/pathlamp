# After a resize the session is still on the match

As a reader who resizes the terminal after a search
I want `n` and `N` to go on from the match
so that none is skipped or repeated.

## Refinement

* **Found 2026-12-24** by the review of search-repeats-as-less, on `main` before
  it too: after a resize of the terminal the session's cursor sometimes moves
  from the match to the start of its line, and `n` or `N` starts from there.
  About 2,200 of 16,100 random runs on a loaded machine: it depends on timing.
* The cause is not known. Find it first (superpowers:systematic-debugging).

## Acceptance criteria

- [x] The cause is named here, and a test that does not depend on timing is red
      before the correction.
- [x] After a resize the session's offset is that of the match, with the cursor
      mode on and off.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** opus.

## Cause (2026-12-24)

* **Where:** `report_view` in `crates/pathlamp-tui/src/front_end.rs`. With the
  cursor mode off the view knows only a line, not an offset. The session's
  place in its line is left alone only when both the cursor's line and the
  *line at the top* are as last told (`Position::same_lines`, `place.rs`).
  Otherwise `nav.update` is sent with `line`, which is the start of the line.
  A resize that puts another line at the top, on the last page for example,
  moves the offset so, though the cursor stands still.
* **The timing:** a resize itself tells the session nothing. The next key,
  command or finished job does, after it has run. `n` right after the resize
  therefore starts from the match and is right; when a job finishes (outline,
  colours, links) or a command comes in between, `n` starts from the start of
  the line. No debounce is involved, and the same turn or a later one makes no
  difference: only the order does. A new width is not needed, a higher screen
  is enough.
* **Shortest sequence:** cursor mode off, `/word` Enter to a match on the last
  page that is not at the start of its line, one more row, `JobFinished`.
* With the cursor mode on, the offset is reported, and stays.
* **A second place with the same fault:** a reload before the session has
  heard of the resize. `follow` in `view.rs` takes the other top line for a
  motion it has not told (`untold`) and forgets what was told, so the whole
  place is reported, by its line.

### Suggested correction

* `report_view`: with no offset to report (mode off) and the cursor where it
  was told (`!stepped`), send `rows_params` also when the top line is another,
  if the session is still at the place told (`is_held`). Not with the mode on:
  `a_character_typed_after_the_same_text_is_read_goes_on_from_the_screen_shown`
  (`reload_while_typing_cases.rs`) needs the offset sent there.
* `follow`: `untold` only when the cursor was moved; when only the top line is
  another, `rows_untold`, so that the rows are told and the place is not.
* Tried and taken back: all tests of pathlamp-tui pass with both, and the red
  tests pass.

### Other ways it shows

* `view.wrap`, `view.join_lines`, `view.resize` and a side pane opened or
  closed, mode off: also new layouts. The same correction covers them.
* Scrolling (`view.scroll`, the wheel), mode off, when the cursor's line stays
  and the top line does not: the match is lost today, and kept with the
  correction, as in vim. No test here says so.
* By reading only: `tell_place` in `link.rs` also reports a line without an
  offset before a link is followed.

### To decide: a lower screen that no longer shows the match

A screen made lower at the same width keeps its top and brings the cursor up
onto the last row (`ViewState::attach`), so view and session both leave the
match, in both modes, and `n` goes on from there. It is another thing than the
fault above: it does not depend on timing, the view shows it, and
`reload_while_typing_cases.rs` relies on it ("a lower screen takes the cursor
along"). But the second criterion, read literally, does not hold there. vim
scrolls instead and keeps the cursor. There is no test for it here.

## Settled by the orchestrator (2026-12-24)

* The correction as suggested: `report_view` and `follow`, cursor mode off only.
  That a scroll which leaves the cursor's line where it is keeps the match too is
  wanted, and gets a test.
* Criterion 2 is about a match that stays on the screen. When the screen is made
  lower and the match falls off it, the view takes the cursor along to its last
  row, as `ViewState::attach` says. vim scrolls and keeps the cursor: a story of
  its own.
* `tell_place` in `crates/pathlamp-tui/src/link.rs`: the implementer looks whether
  following a link after a resize loses the place, and corrects it if it does.

## Implementer's notes (2026-12-24)

* One rule, `Position::same_place` in `place.rs`: with the cursor mode off the
  session's place in its line holds while the cursor's line is as told, whatever
  line is at the top and however far the view is scrolled sideways.
  `report_view` and `tell_place` in `link.rs` both ask it, through
  `ViewState::place_to_tell`; `follow` asks it for a reload.
* Sideways is more than was suggested: `view.hscroll`, and a wider screen that
  takes scroll back, lost the match in the same way
  (`tests/scroll_keeps_match.rs`).
* `tell_place` in `link.rs` did lose the place, also without a resize:
  `nav.back` came back to the start of the line (`tests/link_keeps_match.rs`).
* The other callers of `nav.update`: the search prompt tells the line on
  purpose and gives the offset back on Escape; `prompt/origin.rs` and
  `search_mode.rs` tell an offset.
* Left as they are, and older than this story: `dir_pane::leave` goes to the
  line, so focus back from the directory pane loses the match, cursor mode off;
  opening the outline in the cursor mode ends the mode and tells the start of
  the line.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 4 of 4; full `xtask ci` passed; an opus review before the merge
found nothing to stop it. In a reload of a changed file `nav.back` can land on the
match and not on the row left: back-to-the-row-in-a-changed-file. A screen made so
low that the match falls off it: lower-screen-keeps-cursor.
