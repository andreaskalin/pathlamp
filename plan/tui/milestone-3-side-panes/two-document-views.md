# Two document views

As a developer of the terminal client
I want the per-document view state held in one value the client can
have twice
so that the directory pane can draw the current directory while the
document area keeps showing the last file.

## Refinement

* Added by `docs/decisions.md`, P29. A refactor with no change of
  behaviour.
* Extract `ViewState`'s per-document fields (the document, its layout,
  source lines, top, cursor, path) into a `DocView`. `ViewState` holds
  two: the document area's and the directory pane's. `ViewState::active()`
  returns the one that shows the session's current document; until the
  dir-pane story, that is always the area's.
* Motions, the cursor, links, hints, `view.info` and the front end's
  view report (`report_view`) go through `active()`. The table of
  contents, the status line and the document area's drawing read
  `area()`: the outline belongs to the area's file, whichever view is
  active.
* `doc.outline` for the table of contents is read only when the area's
  document changes.
* Out of scope: drawing anything in the directory pane (dir-pane).

## Acceptance criteria

- [x] The full suite passes unchanged: no snapshot, `view.info` or
      `view.render` output changes.
- [x] A unit test lays out a second `DocView` at a pane's width while
      the area's view keeps its own layout, top and cursor.
- [x] No per-document field remains directly on `ViewState`.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none.
* **Depends on:** pane-framework, toc-pane.
* **Model:** opus (cross-cutting refactor of the client's view state).
