# Mermaid diagrams are drawn as text

As a reader of design documents
I want a `mermaid` code block shown as its diagram
so that I need no browser to understand it.

## Refinement

* First in the order of wishes. `docs/research/diagrams-maths-images.md`
  shows that text is the shorter path (Andreas's condition of
  2026-10-27): no picture support, font or cell size is needed. It also
  works over mosh and in tmux.
* New pure crate `pathlamp-draw`. Its first function takes the source of
  a diagram, a width and a glyph set, and gives rows of runs with a role
  each, or a reason why not. It wraps `vt-mermaid` 0.6; nobody else
  depends on that crate.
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
* **Contract (the orchestrator, before dispatch):** the crate
  `pathlamp-draw`; drawings in the layout options; `doc.draw path block
  as=text width?`; the option `view.draw` (default true); the classes
  `diagram.node`, `diagram.edge`, `diagram.label`, `diagram.group`; the
  minimum Rust version 1.92 (today 1.88).

## Acceptance criteria

- [ ] `doc.draw` of a flowchart, a sequence, class, state, ER and gantt
      diagram returns rows no wider than `width`; with the glyph set
      `ascii`, only ASCII outside the labels.
- [ ] `doc.draw` of a wrong, unknown or too large diagram returns a
      reason and no rows; it never panics (property test on arbitrary
      text).
- [ ] `view.render` shows the diagram in its frame when the drawing is
      ready, and the source before that and when it fails.
- [ ] While a diagram that takes 300 ms is drawn, a key is answered in
      the next frame.
- [ ] A label with an escape sequence or a bidi character reaches the
      screen sanitised.
- [ ] `pathlamp render` draws the diagram; with `view.draw` false it
      gives the source, byte for byte as before this story.

## Execution notes

* **Crates:** pathlamp-draw (new), pathlamp-layout, pathlamp-core,
  pathlamp-theme, pathlamp-tui.
* **Depends on:** drawing-study.
* **Commands:** `doc.draw`.
* **Split roles** (P100).
* **Model:** opus.
