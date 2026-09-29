# Current line

As a keyboard user
I want a current line, separate from the viewport, that scrolls with a
margin
so that I always know where I am without the cursor touching the
screen edge.

## Refinement

* `view.cursor` gets and sets the current line, independent of
  `view.scroll`'s viewport top — the cursor line is client state
  (`docs/architecture.md`, "View state belongs to a client").
* A scroll margin keeps the cursor line away from the top and bottom
  edge of the viewport: moving the cursor past the margin scrolls the
  viewport too, instead of letting the cursor reach the edge. The
  margin size is a client option, default 2 lines.
* The current line is indicated with a distinct style resolved through
  the theme's class-based degradation, the same path document-view
  uses — this story does not invent a second styling mechanism.
* Every `view.*` motion (line, page, paragraph, heading) updates the
  cursor line to stay consistent, so cursor-line and motions never
  disagree about where the user is.
* Out of scope: the selection cursor from milestone 5. This story is
  only the single current-line indicator used for reading position
  and the status line.

## Acceptance criteria

- [x] `dispatch("view.cursor", {line:5})` then `view.info` reports
      cursor line 5.
- [x] With a scroll margin of 3 and the cursor at the viewport's top
      edge, `view.scroll unit=line count=-1` scrolls the viewport up,
      verified by `view.info`'s top line changing rather than staying
      fixed.
- [x] `view.render` on the virtual client shows the current line with
      the current-line style class, distinguishable from surrounding
      lines in an insta snapshot.
- [x] After `view.goto target=bottom`, `view.cursor` reports the last
      line as current.

## Execution notes

* **Crates:** codeless-core, codeless-tui, codeless-theme (consumes).
* **Commands:** view.cursor.
* **Depends on:** motions.
* **Model:** sonnet.
