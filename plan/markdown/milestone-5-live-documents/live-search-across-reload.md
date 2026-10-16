# A live search across a reload

As a reader
I want a search I am typing to survive the file being rewritten under
it, and Escape and Enter to go where they would have gone
so that an agent's save in the middle of my search does not throw me
to an old line number.

Written 2026-10-15 from reload-in-the-viewer's "As built": with the
search prompt open across a reload the prompt stays open with its text,
as specified, but `prompt.abort` returns to the line the search began at
in the *old* text, and `prompt.accept` jumps to the match line of the
old text. The command prompt's `prompt.abort` restores the position
recorded before the reload the same way. The places a reload moves are
the current location, the history and the marks (re-anchor); the live
search's start and the prompt's origin were left out.

## Refinement

* *What exists.* `Open.search: Option<LiveSearch { session:
  codeless_search::Session, start: Location }>`
  (`commands/open.rs`), set at `search.start` with the location then;
  `search.abort` restores `start` (`search.rs::restore`), `search.accept`
  moves the cursor to `start` and jumps to the session's current match
  (`accept`), so the history gets the start as the entry to come back
  to. `codeless_search::Session` keeps the query, the direction, the
  matches (ranges in the text it searched) and the current one;
  `update(&text, pattern)` searches a text again from the start offset.
  `Open::reload` re-anchors the location, the history and the marks
  with `codeless_nav::re_anchor_location`. In the client, `prompt.rs`
  records an `Origin { index, position }` when a prompt opens (the
  history index and the view's `Position`: cursor line, column offset,
  top line, hscroll), and `prompt.abort` restores the position when the
  history index is unchanged, else `nav.jump`s to the entry; for a
  search prompt it dispatches `search.abort` first. `reload.rs::refresh`
  runs in `dispatched` after every command and sees `doc.reloaded` for
  the current document.
* *Core.* `Open::reload` re-anchors the live search when its `start` is
  in the reloaded document: `start` as a location
  (`re_anchor_location`, so the view's top line comes along), and the
  session's matches by searching the new text again from the
  re-anchored start offset (`Session::update` with the current pattern,
  or a `restart` of the same shape; `codeless-search` gains nothing
  unless `update` cannot be given a new text, in which case a pure
  function of the same name takes it). The highlights of the path are
  set to the new matches as `show` does, so the marks on screen are of
  the new revision at once. The current match: the one at or after the
  re-anchored offset of the old current match, in the search's
  direction, as `first_from` picks; none when the pattern no longer
  matches. The session's `wrapped` is reset.
* *Client.* The prompt's origin is a view position of the old
  revision. On `doc.reloaded` for the current document while a prompt
  is open (`refresh` sees it): for a **search prompt** the origin's
  position is dropped, since `search.abort` restores the re-anchored
  start in core and the client's restore must not override it (today
  it does, with the old position); for the **command prompt** the
  origin's position is replaced by the view's position after `follow`
  has shown the re-anchored location, which is the re-anchored origin,
  because the command prompt does not move the view while it is open
  (the wheel can; then the reader stays where they scrolled, a limit
  stated in the docs, since the client cannot re-anchor a position by
  itself and no command does it for an arbitrary one). The origin's
  history index needs nothing: `Open::reload` re-anchored the entries.
* *Prompt text, matches and `search.next`* are as reload-in-the-viewer
  left them: the prompt stays open with its text; the highlights are
  of the new revision; `search.next` searches the new text.
* No key, no command, no option; no contract change.

## Acceptance criteria

- [x] With `search.start` done at line 40 of a 200-line file and the
      file rewritten with 20 lines inserted above, `doc.reload` then
      `search.abort` leaves the cursor on the text of old line 40 (now
      line 60), with `view.top_line` moved by the same 20 lines.
- [x] The same, then `search.accept`: the cursor is on the match in the
      new text (the old match's text, 20 lines down), and the history
      entry below it is the re-anchored start.
- [x] After the reload, `search.matches` are offsets in the new text
      (every one holds the pattern), and `search.next` from the
      re-anchored place finds the next of them; a pattern the new text
      no longer holds leaves no current match and `search.accept` says
      `search.no_match`.
- [x] On the virtual client, with the search prompt open across a
      posted `doc.reload`, Escape shows the frame of the re-anchored
      start (the same text at the same row as before the reload), and
      Enter the frame of the re-anchored match.
- [x] With the command prompt open across a posted `doc.reload`,
      Escape leaves the view on the re-anchored place, not on the old
      line number.
- [x] Property test (`codeless-core`): for any text, any pattern that
      occurs in it, any start offset and any edit that leaves the
      start's line and its 64 bytes of context untouched, after
      `doc.reload` the live search's start is on the same text and
      every match is an occurrence of the pattern in the new text.

## Execution notes

* **Crates:** codeless-core (`commands/open.rs`: `Open::reload`
  re-anchors `search`; `commands/search.rs`: the re-search shared with
  `update`), codeless-search only if `Session::update` cannot take a
  new text, codeless-tui (`prompt.rs`: the origin on a reload;
  `reload.rs`: tells the prompt). Tests: `crates/codeless-core/tests/
  reload.rs` (the cases and the property; `proptest` is a
  dev-dependency there already), `crates/codeless-tui/tests/
  reload_viewer.rs` (the frames).
* **Commands:** none new; `doc.reload`, `search.abort`,
  `search.accept`, `search.next`, `prompt.abort` serve it.
* **Depends on:** re-anchor, reload-in-the-viewer (done). Independent
  of reload-stage; parallel with it if both are open (disjoint files
  but `reload.rs` and `tests/reload.rs`; the second to merge rebases).
* **Model:** sonnet.
* **Points:** 3.
* **Split roles:** no: a command and the prompt; not the main loop,
  not sanitising, not layout.

## As built

* `Open::reload` (`commands/open.rs`) takes the live search when its
  start is in the reloaded document, re-anchors `start` with
  `re_anchor_location`, and starts a new `codeless_search::Session` on
  the new text with the session's last valid query and direction from
  the re-anchored start offset (`research`). `codeless-search` gained
  nothing; a new `Session::start` is the "restart of the same shape".
  The current match is thus `first_from` the re-anchored start, which
  is what the old session held (its origin is always the start), and
  `wrapped` is computed afresh. The highlights are set to the new
  matches at once. A search in another document is left alone.
* Client: `prompt::reanchor_origin`, called by `reload::refresh` when
  the current document was reloaded, replaces the open command
  prompt's origin position by the position the view shows (after
  `follow`). A search prompt needed nothing: `search::open` already
  records no origin, and `search.abort` restores the re-anchored start
  in core; the refinement's "drop the position" was already so.
* The wheel limit is stated in `docs/configuration.md` ("Files that
  change").
* Tests: five cases and one property test in
  `crates/codeless-core/tests/reload.rs`; three frames in
  `crates/codeless-tui/tests/reload_viewer.rs`. The search-prompt frames
  went green with the core change alone; the command-prompt one needed
  the client change.
* Verified by the orchestrator (2026-10-16): red check 2 of 2,
  `cargo xtask ci` passed. Mutants: 8 tested, 6 caught, 1 unviable,
  1 missed and equivalent: `&&` to `||` in `reanchor_origin` lets it
  touch the origin of a closed command prompt, which is never read
  (every opening records a new one; accept and abort take it).
