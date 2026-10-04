# History stack

As a reader
I want to jump to a location and come straight back
so that I can follow a train of thought without losing my place.

## Refinement

* This story creates `codeless-nav` (workspace member, `deny` and CI
  wiring) and a per-session `HistoryStack`.
* The **current location** (P1) — the current document with the cursor
  `pos` and the `view`, in source terms, plus a generation counter — is
  created by core 2's session-state story, and `doc.open` already sets
  it. Here every command that moves (`nav.*`, later `mark.jump`,
  `dir.enter`, `dir.up`) sets it and raises the generation. The
  client-side half belongs to core 2's "view follows the session"
  story and to tui 2, not to this one.
* `doc.open` (core 2) seeds the history with the location it set when
  the history is empty. It pushes nothing otherwise: opening is not
  yet a jump. This story adds that call to `doc.open`; it is the only
  edit to core 2's command.
* `nav.update { line?, col?, offset?, top_line?, hscroll? }`: the
  client reports where its cursor and view are. The terminal client
  sends `offset` (P22), so a cursor on a wrapped row returns to it. It stores them in the
  current location, pushes nothing, does not raise the generation and
  returns `{}`. Position parameters follow `codeless_text::PosSpec`
  (offset and line must agree, else `-32602`). With no current
  document it is error 1001, `data.kind = "nav.no_document"`.
* `HistoryStack`: an ordered list of `Location` entries and a current
  index. **The entries include the current one, at `index`.** Capped
  at 1000 (a constant until core 3), evicting the oldest.
* `HistoryStack::push(destination)` is the shared entry point every
  jump source calls; this story is the only caller (`nav.goto`), but
  later milestones' link-following, search-accept and mark-jump
  stories call the same function. It rewrites `entries[index]` with
  the location being left (cursor and view as last reported by
  `nav.update`), discards every entry after `index`, appends the
  destination and moves `index` to it.
* `nav.goto { path, line?, col?, offset? }`: opens the document if it
  is not already open (the same machinery `doc.open` uses), sets the
  current location, and pushes. Returns the location.
* `nav.back { count: int = 1 }` / `nav.forward { count: int = 1 }`
  (signed, as in the signatures; a negative count goes the other way)
  move the index by `count` and set the current location to that
  entry. Before moving, the entry at `index` is rewritten with the
  location being left. If fewer than `count` entries remain in that
  direction, nothing moves and it is error 1002, `data.kind =
  "nav.no_history"`. Returns the location.
* Browser semantics (vim's `jumpoptions=stack`,
  `docs/research/web-and-navigator-ux.md` B2): a new jump made after
  `nav.back` discards every entry ahead of the current index before
  appending. `nav.forward` after that returns error 1002.
* Consecutive identical locations (`same_place`, from `locations`)
  are stored once: pushing a destination equal to the current entry
  only updates it.
* Out of scope: link following, mark jumping, search-accept jumps,
  and `nav.jump index=N` — the `history-list` story.

## Acceptance criteria

- [x] `nav.goto path=… line=N` leaves the location it came from in
      the history and moves the session to the new location,
      observed via `nav.history`.
- [x] `nav.back` returns to the previous location; `nav.back` then
      `nav.forward` returns to the location `nav.goto` had reached,
      both observed through the command dispatcher.
- [x] `nav.update line=30 top_line=25` followed by `nav.goto`: a later
      `nav.back` returns to line 30 with `view.top_line = 25`.
- [x] `nav.update` pushes no history entry and does not change the
      generation; with no document open it returns 1001.
- [x] After `doc.open path=a.md`, `nav.goto path=b.md`, `nav.back`
      returns `a.md` (the demo), so `doc.open` has seeded the history.
- [x] `nav.back count=2` moves back two entries in one call; calling
      it when fewer entries remain than `count` returns error 1002
      with `data.kind = "nav.no_history"` and moves nothing.
- [x] A `nav.goto` call made after `nav.back` discards the forward
      entries: `nav.forward` afterwards returns error 1002.
- [x] Pushing the same path and line twice in a row leaves the stack
      with one entry for it, not two.
- [x] Pushing more than 1000 entries evicts the oldest; the 1000 most
      recent remain.
- [x] Property test: for any sequence of `nav.goto`/`nav.back`/
      `nav.forward` calls within bounds, `nav.back` followed by the
      same number of `nav.forward` calls returns to the location held
      before those calls, and any `nav.goto` after a `nav.back`
      discards every entry ahead of it.

## Execution notes

* **Crates:** codeless-nav (new), codeless-core.
* **Commands:** nav.goto, nav.back, nav.forward, nav.update.
* **Depends on:** locations; core/milestone-2 (session-state).
* **Model:** opus. Re-estimated 5 → 6: the new crate, `nav.update`
  and the `doc.open` seeding are on top of the stack (core 2 created
  the current location).
