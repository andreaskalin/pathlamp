# Text after a link definition in the same paragraph has its own source

As a reader
I want markup and links right under a line such as `[z]: /z` shown as such
so that a missing blank line does not spoil a paragraph.

## Refinement

* **Found 2026-12-23** by the implementer of inline-places-parser; older. It
  needs no rare character.
* A paragraph that starts with one or more link reference definitions and goes
  on with text on the next line: `[z]: /z` / `b *c* d`. comrak takes the
  definitions out and does not count their lines, so every place in the
  paragraph is on too early a line, and all its spans are misplaced.
* The same root as places-after-multiline-link (line endings comrak does not
  count). Here the lines are missing at the start of the block only, which is
  simpler: do this first, in a way the other can build on.

## Acceptance criteria

- [ ] After one and after several definitions, also with a title or a
      destination on its own line, in paragraphs, quotes and lists, with LF
      and CRLF, every span has its own source and `doc.links` the right kinds.
- [ ] The parser's range properties hold with such paragraphs among their
      pieces.

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100). After
  inline-places-parser.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
