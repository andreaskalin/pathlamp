# Mermaid diagrams are drawn as text

As a reader of design documents
I want a `mermaid` code block shown as its diagram
so that I need no browser to understand it.

## Refinement

* First in the order of wishes. `docs/research/diagrams-maths-images.md`
  shows that text is the shorter path (Andreas's condition of
  2026-10-27): no picture support, font or cell size is needed. It also
  works over mosh and in tmux.
* The rows come from `pathlamp-draw` (diagram-text-crate).
* Drawing runs on a worker: a hard diagram took 390 ms. The client asks
  with its width and keeps the answers by block, revision and width.
  Until one comes the source is shown.
* Layout takes the finished drawings in its options, by block id, as it
  takes the plan of formatted data. Every row of a drawing has the code
  block's source range. The frame and the label `mermaid` stay.
* A diagram wider than the frame allows is asked for at the width it
  needs and scrolls sideways, as a wide code block does.
* A type the crate does not draw (pie, mind map) shows its source, as
  today, with no error on the screen.
* Labels are sanitised like all text of a file.
* **Contract** (the orchestrator, 2026-12-26), in `docs/architecture.md`
  (crate table, Layout) and `docs/command-signatures.md` (`doc.draw`):
  * `LayoutOptions::drawings`, by block id, as `LayoutOptions::format` is
    the plan of formatted data. Part of what makes a layout reusable.
  * `doc.draw` is always a job. The viewer uses the same worker and store,
    not the command: one drawing by document, source text of the block, width
    and glyph set. (Changed by the orchestrator, 2026-12-26: it was by
    revision and block, and every save of the file made each diagram its
    source for a moment.) A reload keeps the answers and the jobs of the
    texts that are still in the document, and drops the others. A new
    width makes the old job's answer unwanted, not wrong.
  * The option `view.draw`, default true.
  * The classes `diagram.node`, `diagram.edge`, `diagram.label` and
    `diagram.group`, for both themes, told apart without colour by shape.
* **What the crate says** (diagram-text-crate, "As built"): a debug build is
  slow on a hard diagram (4 to 13 s), a job cannot be cancelled within a
  drawing, and `too_large` can depend on the width, so a resize asks
  again. At most one drawing of a block is under way; while a window is
  dragged only the last width is asked for.
* How a row wider than the screen scrolls is decided by
  `DocView::shown_columns` in the viewer (table-padding-cost).
* A drawing that comes must not move what the reader looks at: the view
  stays on its place, as when a plan of formatted data comes.

## Acceptance criteria

- [x] `doc.draw` of a flowchart, a sequence, class, state, ER and gantt
      diagram returns rows no wider than `width`; with the glyph set
      `ascii`, only ASCII outside the labels.
- [x] `doc.draw` of a wrong, unknown or too large diagram returns a
      reason and no rows; it never panics (property test on arbitrary
      text).
- [x] `view.render` shows the diagram in its frame when the drawing is
      ready, and the source before that and when it fails.
- [x] While a diagram that takes 300 ms is drawn, a key is answered in
      the next frame.
- [x] A label with an escape sequence or a bidi character reaches the
      screen sanitised.
- [x] `pathlamp render` draws the diagram; with `view.draw` false it
      gives the source, byte for byte as before this story.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-core,
  pathlamp-theme, pathlamp-tui.
* **Depends on:** diagram-text-crate.
* **Commands:** `doc.draw`.
* **Split roles** (P100).
* **Model:** opus.

## As built

* Core `draw.rs` holds the store and the workers, for `doc.draw` and the
  viewer alike; the viewer's side is `drawings.rs` in pathlamp-tui. At most
  four threads draw, those of cancelled jobs included; the diagrams on the
  screen come first.
* A drawing belongs to the text of its block: a save changes only the
  diagrams that were edited.
* A turn of the loop takes the drawings that have come once, and a frame is
  shown between: with 200 diagrams in one list the longest turn is 14 ms in
  a release build (605 before the review).
* The jobs the viewer starts for itself are counted apart in the job table:
  they push out no result that a script waits for.
* A match of a search in a drawn diagram is not marked, and copying one gives
  its code without the fences: mermaid-source and mermaid-copy.

**Verified** 2026-12-26 by the orchestrator: the diff read; `xtask red` 16 of
16; two opus reviews, seven defects, all mended, and no difference from
`main` for documents without diagrams in 1,870 random walks; the full `ci` at
`a63f0950`; tried in tmux.
