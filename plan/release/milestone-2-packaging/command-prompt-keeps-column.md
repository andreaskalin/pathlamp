# Escape from the `:` prompt leaves the session's cursor where it was

As a reader who opened `:` and thought better of it
I want `n` to go to the next match, not to the one I am on
so that Escape changes nothing.

## Refinement

* **Found 2026-12-24** by the review of search-prompt-gives-back; older.
* `/zz` Enter, `prompt.open kind=command`, Escape, `n`: the same match again.
  Opening the `:` prompt or the file finder has the session go to the start of
  the line shown. The same fault that search-prompt-gives-back corrects for
  `/`, with its column (`Took::col` in `search_mode.rs`).
* Also when `:` is opened over an open `/`.
* Beside it, older, from the implementer of search-prompt-gives-back: `/zz`
  Enter, `n` to a second match in the same line, then `v`: the column cursor
  is on the match before, not on the one `n` went to.

## Acceptance criteria

- [x] After Escape from the `:` prompt, the file finder and the heading
      finder, `n`, `N`, `g d` and a mark set at once are from where the
      session was, cursor mode on and off; not after a reload that changed
      the line.
- [x] `v` after `n` and `N` puts the column cursor on the match gone to.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-prompt-gives-back.
* **Points:** 2. **Model:** sonnet.

## Test writer's notes (2026-12-24)

* **Tests** (`crates/pathlamp-tui/tests/`): `prompt_keeps_column.rs` (red),
  `prompt_keeps_column_guards.rs` (pass today), shared viewer in
  `prompt_keeps_column_common/`.
* **Cause, Escape:** `prompt.abort` in `prompt.rs` puts back the view only
  (`ViewState::restore`), which sets `reported` to `None`; the next
  catch-up then tells the session the start of the line. `Origin::location`
  has the offset and it is not used. Outside the cursor mode the view has
  no offset to tell.
* **Cause, cut line:** `ViewState::restore` goes by `top_line` and drops
  `top_row`.
* **Cause, `v`:** `n` moves the session only within a line outside the
  cursor mode; the column then begins on the first search mark of the
  cursor line (`column_on`, `first_mark`), not where the session is.
* **Seen with a prototype** (restore the offset after `view.restore`): not
  enough. Over an open `/`, `session.info` right after `search.abort` in
  `record_origin` is not yet where the session was (`give_back` puts the
  column later). After a script's `nav.goto` the way back is `nav.jump`,
  which needs the column too. A reload that changed the line must not get
  the old offset (the guard catches it).
* **Read into the criteria:** after a script moved the session
  (`nav.update`, `nav.goto`), Escape gives the place from before the prompt,
  as the description of `prompt.abort` says. In the cursor mode the mode
  stays off after Escape, as today; only the session's place is asked.
* No existing test was changed.

## Settled by the orchestrator (2026-12-24)

* The test writer's readings hold: Escape gives back the place from before the
  prompt, also when a script moved the session meanwhile; the end of the
  cursor mode tells the start of the line, as `view.column` off does; the mode
  stays off after Escape from `:`; `project`, `find` and `filter` hold no
  place.

## Implementer's notes (2026-12-24)

* **Escape:** `crates/pathlamp-tui/src/prompt/origin.rs`. The place is taken
  and shown as a search does it with the place it began at (`Origin` in
  `search_mode.rs`), so it is kept over new layouts and reloads and has the
  exact rows. Over an open `/` it is the very place that search began at, with
  its column. The session's cursor is told last, found again by its text after
  a reload.
* **Shown at the catch-up,** not in the command: after a `nav.jump` the view
  has first to follow to the document. So there is one way, whether the
  session moved or not.
* **Gone:** `ViewState::restore`, `began`, `reanchor_origin` and the view
  position in `Took`.
* **Better than asked, by the same way:** after a scroll and then a reload,
  Escape goes to the place from before the prompt (it stayed at the scrolled
  one); a record view that a script's jump closed is back.
* **`v`:** `view.column` begins on the search mark the session is at, else on
  the first of the line, as before.
* **Older test changed:** `prompt_origin_entry.rs` expected line 40, which a
  script's `nav.update` had told while the prompt was open; as settled above it
  is line 30, from before the prompt.
* **Left:** the focus of the directory pane over another document, when a
  script's jump takes it while the prompt is open, is not given back.
* **Seen, not changed:** in a layout made anew while a prompt is open, the
  session without a prompt goes to the start of its line; Escape gives the
  column back. The two therefore differ, the prompt being the better.
* **Twin probe** (two viewers, one opens a prompt, types and presses Escape):
  no difference right after Escape in 1,883 random rounds, two in what came
  next. With the cursor mode on, nine in 1,446, most about the row of two
  joined lines. Before the change most
  sequences differed.
* **After the review (2026-12-24):** a prompt opened over the search prompt,
  after a script left the document searched, takes the place shown, and the
  session is told an offset only with a place that was shown. The record view
  that the search prompt closed comes back too; one that a command turned off
  stays off. `v` does not begin on a match that begins above the screen and
  wraps onto it (older).
* **Accepted:** the old text is held while a prompt is open over a reload.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 3 of 3; full
`xtask ci` passed on the branch with `main` merged in. The opus review before
the merge found three things, corrected red tests first: a prompt opened over a
search after a script had left the document searched, a record view that the
search had closed, and `v` on a match that begins above the screen. The
corrections were read by the orchestrator, with one guard added (Escape after a
search in the record view, no script); they had no second opus review.
