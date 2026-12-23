# An escaped pipe in the lines above a table does not shift what follows

As a reader
I want the markup after `\|` right in a paragraph above a table too
so that its links and emphasis are what I see.

## Refinement

* **Found 2026-12-23** by the test writer of places-above-crlf-table; both
  older, and with every line ending.
* In a paragraph right above a table, no blank line between, comrak reduces
  `\|` to `|` before it places the inline nodes, as in a cell:
  `a \| b *c* [d](u)` / `| a |` / `|---|` gives the emphasis `" *c"` and the
  link `"[d](u"`. `Columns::cell` and `unescape_pipes` in
  `crates/pathlamp-markdown/src/inlines.rs` do it for cells.
* A table with a header only, in a footnote, ends too early: `[^1]: x` /
  `    | a |` / `    |---|`, with a reference to it, has the source
  `| a |` / `    |`.
* From the implementer of places-above-crlf-table, older: a code span with a
  line ending just inside its backticks keeps its spaces with CRLF: `" b "`
  where LF gives `"b"`.
* Left as they are, as no program writes such files now: with a lone CR a
  footnote ends at its first blank line, and front matter is not found.

## Acceptance criteria

- [ ] After `\|` and after `\\|` in such a paragraph, of one and of several
      lines, every span has its own source.
- [ ] A table with a header only has its whole source in a footnote, a quote
      and a list.
- [ ] A code span over two lines has the same text with CRLF as with LF.
- [ ] The parser's range properties hold with both among their pieces.

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100). After
  places-above-crlf-table.
* **Points:** 3 (2 before what was added). **Model:** sonnet (writer), opus
  (implementer).

## Added by places-after-multiline-link (2026-12-23)

* The search in `anchor_literal` and `code_end` are now reached almost only
  after `\|` above a table and in some cells without a leading pipe. When this
  story gives those their places, take both out if a probe shows that nothing
  reaches them; that also corrects `&nGt;` followed by the same characters
  written out.
* Older, rare, and left: definitions, then `===` as text, then text right
  above a table (`[z]: /z` / `===` / `a` / `| h |` / `|---|`): comrak puts the
  table too on too early a line. Such a paragraph keeps comrak's places.
* Older: in a file that starts with a byte order mark and then a link
  definition (`[z]: /z` / `*b* c`), what follows the definition is placed one
  line too early. Correct it here if it is small.
