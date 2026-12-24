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

- [ ] After Escape from the `:` prompt, the file finder and the heading
      finder, `n`, `N`, `g d` and a mark set at once are from where the
      session was, cursor mode on and off; not after a reload that changed
      the line.
- [ ] `v` after `n` and `N` puts the column cursor on the match gone to.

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
