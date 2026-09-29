# Back and forward

As a keyboard user
I want back and forward through my navigation history
so that following a link is never a one-way trip.

## Refinement

* Calls the existing `nav.back` and `nav.forward` (already catalogued,
  built in `nav/milestone-2`). This story is the key bindings and the
  view-restoring behaviour, not history storage.
* Going back restores the view recorded in the location's `view` field
  (top line, horizontal scroll), not just the cursor
  (`docs/architecture.md`, "Positions": "`view` records what the
  client showed … so 'back' restores the screen and not just the
  cursor").
* Bindings: `H`/`L` and `ctrl-o`/`ctrl-i` in the vi profile, mirroring
  vim's jump list; the emacs profile's equivalents
  (`research/web-and-navigator-ux.md`, B4).
* Out of scope: the history list view (its own story) and how "nothing
  to go back to" is shown (the `messages` story); this story only
  needs `nav.back` to return its existing error, code 1002, when
  history is empty.

## Acceptance criteria

- [ ] After `nav.follow` changes the location and the viewport is then
      scrolled, `nav.back` restores both the document and the exact
      view (top line, horizontal scroll) recorded before the follow,
      verified via `view.info`.
- [ ] `nav.forward` after a `nav.back` returns to the location and view
      that was left, round-tripping exactly.
- [ ] `keys.feed keys="H"` and `keys.feed keys="ctrl-o"` both invoke
      `nav.back` in the vi profile, producing identical resulting
      locations.
- [ ] Calling `nav.back` with empty history returns error code 1002
      (`data.kind` `nav.no_history`), not a panic or a silent no-op.

## Execution notes

* **Crates:** codeless-tui, codeless-keymap.
* **Commands:** none new (binds the existing nav.back, nav.forward).
* **Depends on:** link-hints; nav/milestone-2.
* **Model:** sonnet.
