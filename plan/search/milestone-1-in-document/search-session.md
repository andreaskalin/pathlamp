# Incremental search session

As a reader
I want to search incrementally within the open document
so that I can try a pattern without losing my place if I change my mind.

## Refinement

* `search.start pattern=... mode= case= word= direction=forward|backward`
  begins a session: the command handler in `codeless-core` captures
  the current `Location` and view (via `codeless-nav`) as the point to
  return to, then runs the pattern through the `matcher` story's
  function, looking for the first match in the given `direction` from
  the cursor.
* `direction` defaults to `forward`. It picks which match counts as
  "first" (the nearest match after the cursor, or the nearest match
  before it); it is unrelated to `view.goto`'s `direction=next|prev`,
  which steps between things of a kind rather than searching.
* `search.update pattern=...` re-runs the search as the pattern
  changes, on every call, without pushing navigation history — only
  `search.accept` does that.
* `search.accept` turns the current match into an ordinary jump
  (pushes history through the same path as `nav.goto`) and ends the
  session.
* `search.abort` restores the location and view captured at
  `search.start`, exactly, and discards the session. This is search's
  own undo, separate from `nav.back`.
* Search session state (pattern, options, current match index) is
  `codeless-search`'s own state slot; the captured start `Location` is
  held by the `codeless-core` command handler, since `codeless-search`
  cannot depend on `codeless-nav` (crate dependency table).
* An invalid pattern during `search.update` is not an error, per the
  milestone design note: the previous valid pattern's matches stay in
  effect, and the response reports `pattern_valid: false`.
* `search.start` while a session is already active on the document
  aborts the previous session first, then starts the new one.
* `search.accept` with no current match returns error 1002 (nothing to
  do).

## Acceptance criteria

- [x] `search.start pattern=markless` on a document containing it
      returns the first match's location.
- [x] `search.start pattern=markless direction=backward` from a cursor
      positioned after two occurrences returns the nearer one before
      the cursor, not the one `direction=forward` would return.
- [x] `search.update pattern='('` with `mode=regex` leaves the
      previous valid match set unchanged and reports
      `pattern_valid: false`.
- [x] `search.abort` restores the exact position, top line and
      horizontal scroll that were in effect before `search.start`.
- [x] `search.accept` pushes a history entry: `nav.back` after it
      returns to the pre-search location.
- [x] Property test: any sequence of `search.update` calls followed by
      `search.abort` leaves the location and view identical to before
      `search.start`.
- [x] Calling `search.start` while a session is active aborts the
      first session's state before starting the second (verified at
      the dispatcher level).

## Execution notes

* **Crates:** codeless-search (session state), codeless-nav (Location,
  view), codeless-core (command handlers, composition)
* **Commands:** `search.start` (`direction=forward|backward`),
  `search.update`, `search.accept`, `search.abort` (new)
* **Depends on:** matcher
* **Model:** opus
