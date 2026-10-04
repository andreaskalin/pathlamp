# Back and forward

As a keyboard user
I want back and forward through my navigation history
so that following a link is never a one-way trip.

## Refinement

* Calls `nav.back` and `nav.forward` (nav 1). This story is the key
  bindings and the client side of view restoring; history storage is
  nav 1's and the view showing the session's current document is core
  2's (decisions P1, P3).
* Before every jump the client reports its cursor and top line with
  `nav.update`, so the location left carries the view. After a jump the
  loop sees the changed generation and shows the document at the
  location, with its top line (`Location.view.top_line`, a 1-based
  source line, P2).
* Going back restores the view recorded in the location's `view` field
  (top line only; horizontal scroll arrives with tui 6), not just the
  cursor
  (`docs/architecture.md`, "Positions": "`view` records what the
  client showed … so 'back' restores the screen and not just the
  cursor").
* Bindings: `H`/`L` in the vi profile (unmodified), with `ctrl-o` and
  `ctrl-i` as aliases; `ctrl-i` is `tab` without the kitty protocol, so
  `L` is the real key for forward. Emacs and less profiles bind an
  unmodified key too (hard rule), in keys 2's data; the emacs profile's equivalents
  (`research/web-and-navigator-ux.md`, B4).
* Out of scope: the history list view (its own story) and how "nothing
  to go back to" is shown (the `messages` story); this story only
  needs `nav.back` to return its existing error, code 1002, when
  history is empty.

## Acceptance criteria

- [x] After `nav.follow` changes the location and the viewport is then
      scrolled, `nav.back` restores both the document and the
      view (top line) recorded before the follow,
      verified via `view.info` (top line).
- [x] `nav.forward` after a `nav.back` returns to the location and view
      that was left, round-tripping exactly.
- [x] `keys.feed keys="H"` and `keys.feed keys="ctrl-o"` both invoke
      `nav.back` in the vi profile (`ctrl-o` is an alias of `H`), producing identical resulting
      locations.
- [x] Calling `nav.back` with empty history returns error code 1002
      (`data.kind` `nav.no_history`), not a panic or a silent no-op.

## Execution notes

* **Crates:** codeless-tui (the `nav.update` report before a jump).
  Bindings are keys 2's profile data.
* **Commands:** none new (binds the existing nav.back, nav.forward).
* **Depends on:** link-focus; core/milestone-2 (view follows the
  session); nav/milestone-1 (history, `nav.update`); keys/milestone-2.
* **Model:** sonnet.
