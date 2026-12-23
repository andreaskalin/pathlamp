# Markup after a link written over two lines has its own source

As a reader
I want the markup after a link written over two lines shown, and its links right
so that a wrapped URL or title does not spoil the rest of the paragraph.

## Refinement

* **Found 2026-12-23** by the test writer of inline-places-parser; older.
* A line ending inside the `(...)` or `[label]` that closes a link or an
  image: ``[a](`` / ``u)b *c*``, a title on the next line, ``[a][`` / ``r]``.
  comrak does not count it: later places stay on the earlier line, with
  columns counted on in bytes of the joined content (without the prefixes of
  quotes and lists), and each later line of the block is one too low. We give
  empty or misplaced spans, and a later link can get the wrong kind.
* The repair finds each such closing part in the source, then maps comrak's
  line and column back through the lines' prefixes. Several such links add
  up. It stays in proportion to the length (inline-markup-quadratic).

## Acceptance criteria

- [ ] Every span after such a link has its own source, in paragraphs and
      headings, also in quotes and lists, with LF and CRLF; `doc.links` gives
      the right kinds.
- [ ] The parser's range properties hold with such links, and code spans over
      two lines after them, among their pieces.

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100). After
  inline-places-parser.
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
