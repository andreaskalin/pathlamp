# History stack

As a reader
I want to jump to a location and come straight back
so that I can follow a train of thought without losing my place.

## Refinement

* A per-session `HistoryStack`: an ordered list of `Location`
  entries plus a current index, capped at 1000 (default), evicting
  the oldest entry once the cap is exceeded.
* `HistoryStack::push(location)` is the shared entry point every jump
  source calls; this story is the only caller (`nav.goto`), but later
  milestones' link-following, search-accept and mark-jump stories
  call the same function rather than reimplementing the rule.
* Before pushing, the *current* location — with its view — is what
  gets pushed, per "before a jump, the current location is recorded".
  The destination becomes current; it is not pushed until the session
  jumps away from it.
* `nav.goto { path, line?, col?, offset? }`: opens the document if it
  is not already open (the same machinery `doc.open` uses), moves the
  session to the given position, and pushes history.
* `nav.back { count: u32 = 1 }` / `nav.forward { count: u32 = 1 }`:
  move the current index back or forward by `count`, clamped to the
  stack's bounds. Moving past the end (nothing to go back or forward
  to) is error 1002, `data.kind = "nav.no_history"`.
* Browser semantics (vim's `jumpoptions=stack`,
  `docs/research/web-and-navigator-ux.md` B2): a new jump made after
  `nav.back` discards every entry ahead of the current index before
  pushing. `nav.forward` after that returns error 1002.
* Consecutive identical locations (by the `locations` story's
  equality) are stored once: pushing a location equal to the current
  top of the stack is a no-op.
* Out of scope: link following, mark jumping, search-accept jumps,
  and `nav.jump index=N` — the `history-list` story.

## Acceptance criteria

- [ ] `nav.goto path=… line=N` pushes the location the session was at
      before the call, then moves the session to the new location,
      observed via `nav.history`.
- [ ] `nav.back` returns to the previous location; `nav.back` then
      `nav.forward` returns to the location `nav.goto` had reached,
      both observed through the command dispatcher.
- [ ] `nav.back count=2` moves back two entries in one call; calling
      it again when fewer entries remain than `count` returns error
      1002 with `data.kind = "nav.no_history"`.
- [ ] A `nav.goto` call made after `nav.back` discards the forward
      entries: `nav.forward` afterwards returns error 1002.
- [ ] Pushing the same path and line twice in a row leaves the stack
      with one entry for it, not two.
- [ ] Pushing more than 1000 entries evicts the oldest; the 1000 most
      recent remain.
- [ ] Property test: for any sequence of `nav.goto`/`nav.back`/
      `nav.forward` calls within bounds, `nav.back` followed by the
      same number of `nav.forward` calls returns to the location held
      before those calls, and any `nav.goto` after a `nav.back`
      discards every entry ahead of it.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** nav.goto, nav.back, nav.forward.
* **Depends on:** locations.
* **Model:** opus.
