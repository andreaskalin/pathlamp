# History view

As a keyboard user
I want a view listing my full navigation history
so that I can jump back to any earlier place, not only the one
immediately before it.

## Refinement

* The history view is a pane, named `history`, opened and closed with
  `pane.toggle name=history` like every other pane.
* It lists the entries of `nav.history` in the order that command
  returns them, with the current entry marked. The list is the
  client's, reloaded whenever the session's generation changes, and
  has a client cursor (`docs/decisions.md`, P29) that starts on the
  current entry.
* `pane.move direction=next|prev count=N` (or `index=N`) moves the
  cursor; `pane.pick` acts on it. Both take `name?`, default the
  focused pane, and are new here; `pane.pick` also covers `dir`
  (`dir.enter`) and `toc` (focus to the document), and is error 1002
  for `help`. On `toc` and `dir`, `pane.move` is error 1002
  `pane.no_cursor`.
* `enter` (`pane.pick`) on an entry calls `nav.jump index=<N>` and restores the view
  from the returned location, the same way `nav.back` does in the
  back-and-forward story: the session's generation changes and the loop
  shows the document at the location (core 2).
* Bound in each profile: `g h` in vi and an unmodified key in emacs (keys 2's data decides it;
  vi's `H` is back). In the keymap the pane uses the `results` context
  until a contract adds `history` (open gap). `esc` closes the
  pane without navigating.
* Distinct from the breadcrumbs bar: this shows the whole history, not
  the chain to the current document. The pane imposes no cap beyond
  what `nav.history` returns.
* In the `results` context `down`/`up`/`home`/`end`/`enter`/`esc` go in
  the base profile, `j`/`k` in vi and emacs. Filter
  and find work in it as in the other panes once pane-filter is in; no
  acceptance criterion here depends on them.

## Acceptance criteria

- [ ] `dispatch("pane.toggle", {name:"history"})` opens the pane; its
      rows correspond one to one to `nav.history`'s entries, in order.
- [ ] Selecting an entry (moving to it with `keys.feed`, then `enter`)
      calls `nav.jump index=<N>` with that entry's index and restores
      the view from the returned location, verified via `view.info`
      matching the entry's stored view.
- [ ] `keys.feed keys="g h"` opens the history pane in the vi profile;
      `keys.feed keys="esc"` closes it without changing the current
      location.
- [ ] `view.render` with the history pane open, for a fixture history
      of 5 locations, matches an insta snapshot listing all 5.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** pane.move, pane.pick (new); uses pane.toggle,
  nav.history, nav.jump.
* **Depends on:** pane-framework, tui/milestone-2; nav/milestone-1
  (`nav.history`, `nav.jump`); keys/milestone-2. Filter and find come
  free from pane-filter if it is done, but are not required here.
* **Model:** sonnet. Re-estimated 3 → 5: the pane cursor and its two
  commands (P29).
