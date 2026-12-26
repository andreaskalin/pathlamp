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

- [x] A flowchart, a sequence, class, state, ER and gantt diagram give rows
      no wider than the width asked for, when the diagram fits it; one that
      does not says which width it needs.
- [x] With ASCII glyphs there is only ASCII outside the labels.
- [x] A wrong, unknown (pie, mind map) or too large diagram gives a reason
      and no rows. Property test: arbitrary text and arbitrary changes to
      real diagrams never panic, and no row holds a control character.
- [x] The same input gives the same rows.
- [x] The crate is in the crate table, `THIRD-PARTY.md` and the list of
      crates to publish.

## Execution notes

* **Crates:** pathlamp-draw (new).
* **Depends on:** drawing-study.
* **Split roles** (P100).
* **Model:** opus.

## As built (2026-12-26)

* `mermaid.rs` alone names the library; `stand_in.rs` guards the labels.
  The library drops accents, joiners and selectors, so such a grapheme
  goes in as one character of its width and is put back afterwards. A
  control character shows as its caret form.
* **`needs` is always a width the diagram was drawn at.** The library's
  own number is a guess (one or two cells short in many samples, up to
  six). At most two guesses are tried, then its widest, 1000 cells: up to
  four drawings more.
* **Time**, release: ordinary diagrams 0.1–2 ms, large real ones 5–85 ms,
  the hardest found (150 edges, 100 nodes) 0.2 s, and 0.4 s when it has
  to find `needs`. A debug build takes 4 s and 13 s for those. It cannot
  be cancelled, so it runs in a job.
* **Limits:** 64 KiB of source, 200 nodes, 150 edges, 50 participants,
  1000 messages or tasks. More than 200 `subgraph` words are refused
  before the library: nested thousands deep in an ER diagram they used up
  a thread's stack, which ends the program.
* **Panics:** none in 1.7 million changed diagrams with overflow checks
  on. The crate catches none itself; a job does.
* `TooLarge` also means that a line found no way at this width. A wider
  window can help, so a client asks again when its width changes.
* **Not drawn:** pie, mind map and the other types the library refuses,
  and the colours, links and emphasis of a source. In Unicode the bars of
  a gantt chart look alike whether done, active or critical; in ASCII
  they differ, but a milestone is `?`.
* **Two test sources were not mermaid** and were corrected by the
  orchestrator, the expectations unchanged: in an ER diagram `one` and
  `many` are reserved words, and an alias has a statement of its own
  (mermaid's `erDiagram.jison`).
* Mermaid's own licence is in `THIRD-PARTY.md`, since the library's
  grammars follow mermaid's.
* **unicode-width is 0.2.3** in the whole workspace, asked for by
  vt-canvas. Of all characters 1,029 have another width: 990 went from
  one cell to two and 37 from one to none, all newer than Unicode 16; the
  half-width katakana sound marks U+FF9E and U+FF9F went from none to one.

**Verified** (the orchestrator, 2026-12-26): the code and the tests read;
the drawings of nine types looked at; `xtask red` on the test writer's 7
commits and the implementer's 3; the full `cargo xtask ci`, 10,404 tests;
the build with Rust 1.92.
