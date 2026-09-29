# Layout core and position map

As an implementer of a later story
I want a pure `layout` function that produces lines and a two-way
position map
so that every other layout story, and later the terminal UI, can
render a document and map screen cells back to source text.

## Refinement

* Define `Layout { lines: Vec<Line>, map: PositionMap }`,
  `Line { runs: Vec<Run>, source: Range, block: BlockId }`,
  `Run { text, class, link? }`, exactly as shown in
  `docs/architecture.md`'s "Layout" section.
* `layout(document, width, options, glyphs) -> Layout` performs no
  I/O, opens no terminal, and resolves no colour — a `Run`'s `class`
  passes an inline span's class through unchanged; theme and
  terminal degradation are later stages, owned by other crates.
* `PositionMap` holds both directions: source offset to
  `(line, column)`, and `(line, column)` back to source offset. This
  is the gap markless left open (its `RenderedLine.source_range`
  exists but is never set) and is what link hit-testing, selection,
  search highlighting and reload re-anchoring all build on later.
* This story lays out the `paragraph` block kind end to end,
  including run-splitting for nested inline spans; the greedy
  word-wrap algorithm itself (breaking a paragraph across lines at a
  given width) is the `wrapping` story, layered on top.
* Incremental by block: `layout` accepts an optional previously
  computed `Layout` plus the set of blocks that changed or are
  currently visible, and only recomputes those — so a resize can lay
  out the visible blocks first.
* `layout` is deterministic: the same document, width, options and
  glyphs always produce byte-identical output.

## Acceptance criteria

- [ ] `layout` on a single-paragraph document returns a `Layout`
      whose `Run`s concatenate to the paragraph's plain text.
- [ ] Property test: for a corpus of paragraph fixtures, every source
      offset inside a rendered run maps through `PositionMap` to a
      `(line, column)` cell, and that cell maps back to the same
      source offset.
- [ ] Calling `layout` twice on the same document, width, options and
      glyphs produces identical output.
- [ ] Laying out only a subset of blocks (incremental mode) for a
      multi-block document produces the same `Line`s for those
      blocks as laying out the whole document.
- [ ] `layout` on an empty document returns an empty `Layout` without
      panicking, and performs no I/O (verified by a test double that
      fails on any file-system or network call).

## Execution notes

* **Crates:** codeless-layout, codeless-model, codeless-text.
* **Commands:** none.
* **Depends on:** markdown/milestone-1.
* **Model:** opus.
