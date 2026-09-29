# Moving between links

As a keyboard user
I want to move focus between the links visible in the document and
follow the focused one
so that I can navigate without leaving the keyboard or counting to
nine.

## Refinement

* Link focus is view state, so it is expressed the same way heading
  motion is in milestone 1: `view.goto target=link
  direction=next|prev`, rather than a new namespace — link focus is
  "which link, among the visible ones, currently has focus", not a
  session concept.
* Following the focused link is `view.follow` (new command, layer 3,
  owned by this story): it takes no parameters, follows the link
  currently focused in the calling client by calling the existing
  `nav.follow link=<id>` with that link's id, and returns error 1002
  when no link is focused.
* Only links with a visible source range, per `codeless-layout`'s
  position map, are candidates — a link scrolled off-screen is skipped
  until the user scrolls to it, so focus movement stays predictable.
* `tab` / `shift-tab` and `enter` are bindings in both the vi and
  emacs profiles (`research/web-and-navigator-ux.md`, B4). `tab` and
  `ctrl-i` are the same byte without the kitty keyboard protocol, and
  `shift-tab` does not survive every terminal, so each profile also
  binds an unmodified alternative for "previous link" alongside
  `shift-tab`.
* The focused link is drawn with a style distinct from an ordinary
  link, reusing the `link` class with a focused modifier — not a new
  theme class.
* Focus stops at the last visible link rather than wrapping to the
  first; it is a linear scan of the visible set, not a ring.
* Out of scope: hint labels (next story) and back/forward (its own
  story); this story only moves and follows one link at a time.

## Acceptance criteria

- [ ] `dispatch("view.goto", {target:"link", direction:"next"})` on a
      fixture with three visible links moves focus 1 → 2 → 3 and stops
      at the third rather than wrapping.
- [ ] `keys.feed keys="tab"` then `keys.feed keys="enter"` follows the
      focused link, observed as a call to `view.follow` (which calls
      `nav.follow link=<id>` with that link's id) and a changed
      `doc.info` location.
- [ ] `dispatch("view.follow")` with a link focused calls `nav.follow
      link=<id>` for that link and returns the changed location;
      called with no link focused, it returns error 1002.
- [ ] A link outside the current viewport is not selected by next/prev
      focus, checked against `doc.links` filtered by the viewport's
      source range.
- [ ] `view.render` shows the focused link in a visually distinct
      style from unfocused links, in an insta snapshot.

## Execution notes

* **Crates:** codeless-core, codeless-tui, codeless-keymap.
* **Commands:** view.goto (extended with target=link), view.follow
  (new).
* **Depends on:** tui/milestone-1.
* **Model:** sonnet.
