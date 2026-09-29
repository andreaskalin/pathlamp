# Help screen

As a keyboard user
I want a help screen that lists exactly what is bound and what it does
so that I can find the key I need without leaving the document or
trusting a document that might be stale.

## Refinement

* The help screen is a pane, `pane.toggle name=help`, opening and
  closing exactly the way the table of contents and directory panes do
  (`tui/milestone-3`'s "Consistent panes" stance) — not a new
  namespace or a special-cased overlay.
* Content is generated, never hand-maintained: `keys.effective`
  (`keys/milestone-1`) supplies every binding, its context and its
  origin (base, profile or user); `rpc.discover` (`core/milestone-1`)
  supplies each command's description. The pane joins the two by
  command name.
* Grouped by context (`document`, `toc`, `dir`, `results`, `prompt`,
  `hints`, `select`), matching the grouping `keys/milestone-3`'s
  generated cheat sheet uses for the on-disk documentation, so the
  live help screen and the generated reference never disagree in
  structure.
* `/` inside the help pane searches the pane's own text, the same rule
  as any other pane (`tui/milestone-3`'s design note: "`/` in a pane
  searches the pane, not the document").
* This story adds the `f1` and `g ?` (vi) / `f1` and `ctrl-h m` (emacs)
  bindings to `pane.toggle name=help`, since `f1` is reserved as a safe
  key by the base layer (`keys/milestone-2`) but was not yet bound to
  anything.
* Out of scope: a printable or exportable form of the cheat sheet —
  that is `keys/milestone-3`'s `keymap-docs` story, which produces the
  on-disk markdown this pane's content structurally matches.

## Acceptance criteria

- [ ] `dispatch("pane.toggle", {name:"help"})` opens the pane; a
      second call with the same name closes it, matching the toc and
      dir panes' own toggle behaviour.
- [ ] The pane's rendered content, via `view.render`, includes an entry
      for every command that `keys.effective` binds in the active
      profile, with its key sequence and its `rpc.discover` summary.
- [ ] A command bound in the profile but missing from `rpc.discover` (a
      fixture gap) is never silently omitted from the pane; the test
      asserts it is either shown or the build fails the underlying
      consistency check, not both silently passing.
- [ ] `keys.feed keys="f1"` and `keys.feed keys="g ?"` both open the
      help pane in the vi profile.
- [ ] `keys.feed keys="/"` while the help pane is focused searches the
      pane's text, leaving the underlying document's search state
      untouched, verified via `search.matches` on the document.

## Execution notes

* **Crates:** codeless-core (assembling the pane's content model from
  `keys.effective` and `rpc.discover`), codeless-tui (the pane).
* **Commands:** none new (pane.toggle name=help; reads keys.effective,
  rpc.discover).
* **Depends on:** tui/milestone-3 (pane framework); keys/milestone-1;
  core/milestone-1.
* **Model:** sonnet.
