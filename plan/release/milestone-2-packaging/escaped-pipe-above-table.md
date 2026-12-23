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
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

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

## Test writer's notes (2026-12-23)

**What comrak reports** (0.55).

* **`\|` above a table:** the paragraph's content has each `\|` as `|`
  (`\\|` stays; `\\\|` loses one byte), and inline columns count that text,
  per line. So on every line each place after a `\|` is one byte short per
  earlier `\|` of that line: in text, code, tags, autolinks, alt text,
  destinations and titles. A one-line paragraph too, which we do not
  repair today. The paragraph's own end counts the source. Texts, code
  literals, tags, targets and titles are the reduced ones, and stay so.
  With definitions first, comrak leaves them in the text.
* **Cells of a table without a leading pipe:** right with `\|`.
* **A table with a header only:** its end column does not count the prefix
  of the quote, list item or footnote, when anything follows. The list
  item and the list can end on the header's line too. A body row in a
  container is cut in the same way (see the report; not tested).
* **Code span with CRLF:** the `\r` stays in the literal, so comrak does
  not see the space at the start to strip it: `"\r b\r "` for `"b"`. The
  image's title (the alt text) has the same, with the `\r` in it.
* **Byte order mark:** columns count its three bytes. The first joined line
  keeps the mark, so no definition is seen, and what follows is placed one
  line early. In a quote or a list too.

**Tests:** `tests/escaped_pipe_places.rs` (markdown and layout); in
`table_paragraph_places.rs` the pieces, tables without leading pipes,
header-only tables with their end; `tests/common/mod.rs` has
`verify_ranges_above_table`, and its oracle now gives comrak LF for CRLF
(it had the same fault: ``"`\r\n`` `"``). Guards in `rare_places_guard.rs`
(`\\|`), `table_paragraph_budget.rs` and `props.rs`. No older test pins a
wrong place.

**Seen to pass** with a rough fix, not committed (all tests of both crates;
the table properties with 60,000 cases). Its per-place count of the pipes
taken out of a line failed the one-line budget: count in proportion. The
places taken out of a line start after the spaces of a split tab.

## Settled by the orchestrator (2026-12-23)

* A table with body rows in a quote, a list or a footnote is cut at its end by
  the same cause (`| b` without its last ` |`), and that is common: it is part
  of this story, with a test added by the orchestrator.
* Front matter after a byte order mark, and two faults of tables without a
  leading pipe, are stories of their own.
