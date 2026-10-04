# Table of contents pane

As a reader
I want a table of contents pane that follows my reading position
so that I always see where I am in the document's structure and can
jump anywhere in it.

## Refinement

* `pane.toggle name="toc"` opens and closes it (pane-framework); its
  content is `doc.outline`'s heading list, one entry per heading,
  indented by level.
* The pane follows the reading position: as the document's cursor
  line moves, the pane's selection tracks the nearest preceding
  heading, without the user scrolling it manually.
* Selecting an entry (`enter`) moves the document to that heading via
  the same mechanism as milestone 1's `] ]`/`[ [` — `view.goto
  target=heading` — one code path for "go to this heading" regardless
  of how it was invoked.
* Collapse and expand work in this pane. In markless the equivalent
  keys act only in the directory view ("browse mode"), despite its
  documentation (`research/markless.md`, section 4; confirmed in its
  source, where the effect is guarded by `model.browse_mode`).
* Collapse and expand are the commands `toc.collapse` and
  `toc.expand` (`slug?`, default the heading under the pane's cursor;
  signatures, tui 3), bound to the pane's keys.
* Collapsing a heading hides its descendant headings from the pane's
  list without altering the document; collapse state is toc-pane
  client state, not part of `doc.outline`.
* Out of scope: filtering or searching the pane's entries (the
  `pane-filter` story) and the directory pane's own tree, which is a
  separate, flat model.

## Acceptance criteria

- [x] `pane.toggle name="toc"` shows all headings from `doc.outline`
      for the open document, indented by level, in an insta snapshot.
- [x] Moving the document cursor under heading 3 (via `view.goto`) and
      re-rendering the pane shows heading 3 selected, without any
      direct toc command being called.
- [x] Selecting a toc entry (moving to it, then `enter` while the pane
      is focused) moves the document viewport to that heading, matching
      `view.goto target=heading`.
- [x] `toc.collapse` on a heading with children hides its descendant entries
      from the rendered pane; `toc.expand` restores them, verified with
      `view.render` snapshots before and after.
- [x] Closing and reopening the pane on the same document preserves
      the collapse state set before closing.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** toc.expand, toc.collapse (uses pane.*, doc.outline,
  view.goto).
* **Depends on:** pane-framework.
* **Model:** sonnet.
