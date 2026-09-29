# Pane framework

As a keyboard user
I want one toggle, open, close and focus behaviour shared by every
side pane
so that the table of contents, the directory pane, and any pane added
later all work the same way.

## Refinement

* `pane.toggle name=<name>` opens and focuses a closed pane, and
  closes it when it is already open and focused — one command handles
  both directions. This fixes markless's `B`-vs-`t`/`T` inconsistency
  (`prompt.md`); markless has no general pane abstraction at all, it
  reuses the table-of-contents pane for the directory view
  (`research/markless.md`, section 4).
* `pane.open name=<name>` and `pane.close name=<name>` are the
  non-toggling primitives `pane.toggle` is built from. A second
  binding can open a pane without taking focus via `pane.open
  focus=false`.
* `pane.focus name=<name>` moves focus to an already-open pane without
  opening or closing anything; `name=document` moves focus to the
  document view itself. `pane.focus direction=next|prev` cycles focus
  between the open panes and the document view instead of naming one.
  `pane.list` returns the open panes and which one has focus, for
  tests and for a focus indicator.
* A pane opens 32 columns wide, and never wider than 40 % of the
  terminal. Both figures are options.
* `pane.resize name=<name> width=<n>` sets a pane's width. Panes share
  the terminal width with the document view, so the document
  viewport's reported width (`view.info`) shrinks accordingly.
* Focus cycles between open panes and the document view with one
  binding, dispatching `pane.focus direction=next|prev` (`ctrl-w w` /
  `ctrl-w h`/`ctrl-w l` vi-style, `ctrl-x o` emacs, per
  `research/web-and-navigator-ux.md`, B4); cycling never lands on a
  closed pane.
* Panes are client (`codeless-tui`) state, not session state. Closing
  a pane does not by itself restore its prior scroll position on
  reopen unless a specific pane's story adds that.
* Out of scope: what a pane draws (the toc and dir stories) and
  per-pane filtering (`pane-filter`); this story is the open/close/
  focus/resize mechanics only, exercised with a generic test pane.

## Acceptance criteria

- [ ] `dispatch("pane.toggle", {name:"toc"})` twice returns the pane
      to closed, verified via `pane.list` before, between and after.
- [ ] `pane.toggle name="toc"` when the pane is open but unfocused
      focuses it rather than closing it; toggle only closes when the
      pane is both open and focused.
- [ ] `pane.open name="toc" focus=false` opens the pane without
      changing `pane.list`'s reported focus.
- [ ] `pane.resize name="toc" width=30` changes both `pane.list`'s
      reported width for that pane and `view.info`'s document viewport
      width by a corresponding amount.
- [ ] Cycling focus (`keys.feed keys="ctrl-w w"`) with one pane open
      alternates focus between the pane and the document, never
      landing on a closed pane.
- [ ] `dispatch("pane.focus", {direction:"next"})` with a pane open
      and the document focused moves focus to the pane; `pane.focus
      name="document"` afterward returns focus to the document view.

## Execution notes

* **Crates:** codeless-tui, codeless-core (pane.* command plumbing).
* **Commands:** pane.toggle, pane.open, pane.close, pane.focus,
  pane.list, pane.resize.
* **Depends on:** tui/milestone-2.
* **Model:** sonnet.
