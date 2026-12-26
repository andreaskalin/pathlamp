# A mermaid diagram becomes rows of text

As a client of pathlamp
I want the source of a mermaid diagram turned into rows of text
so that every client can show it.

## Refinement

* Split from mermaid-diagrams on 2026-12-26: the pure half.
* New pure crate `pathlamp-draw`. One function takes the source of a
  diagram, a width and a glyph set, and gives rows of runs with a role
  each (node, edge, label, group), or a reason why not. It wraps
  `vt-mermaid` 0.6.1; no other crate of ours names it, so it can be
  replaced (`docs/research/diagrams-maths-images.md`).
* The library's own limits stay on, and ours come before them: a source
  over 64 KiB is refused unread.
* It gives back plain characters. Control and bidi characters of a label
  never come out of it.
* ⚠️ Andreas: a new crate, the 24th, is published by hand the first time
  and gets trusted publishing of its own (`docs/releasing.md`). The next
  release from `main` waits for that once this is merged, 0.3 included.

## Acceptance criteria

- [ ] A flowchart, a sequence, class, state, ER and gantt diagram give rows
      no wider than the width asked for, when the diagram fits it; one that
      does not says which width it needs.
- [ ] With ASCII glyphs there is only ASCII outside the labels.
- [ ] A wrong, unknown (pie, mind map) or too large diagram gives a reason
      and no rows. Property test: arbitrary text and arbitrary changes to
      real diagrams never panic, and no row holds a control character.
- [ ] The same input gives the same rows.
- [ ] The crate is in the crate table, `THIRD-PARTY.md` and the list of
      crates to publish.

## Execution notes

* **Crates:** pathlamp-draw (new).
* **Depends on:** drawing-study.
* **Split roles** (P100).
* **Model:** opus.
