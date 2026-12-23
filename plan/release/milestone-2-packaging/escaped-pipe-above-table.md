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

- [x] After `\|` and after `\\|` in such a paragraph, of one and of several
      lines, every span has its own source.
- [x] A table with a header only has its whole source in a footnote, a quote
      and a list.
- [x] A code span over two lines has the same text with CRLF as with LF.
- [x] The parser's range properties hold with both among their pieces.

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

## Implementer's notes (2026-12-23)

All in `crates/pathlamp-markdown`; no contract, no dependency. The
acceptance tests are unchanged.

* **`\|` above a table:** `Joined` (`joined.rs`) joins such lines with each
  `\|` as `|`, as comrak does, and keeps where a backslash was taken out. One
  search per place finds how many to count. A one-line paragraph above a
  table goes the same way.
* **Tables:** `Ctx::end_tables` (`blocks.rs`) ends a table with its last line,
  in comrak's tree, and the blocks that end with it reach it. `cover_rows`,
  which stretched the end to the last cell, changed nothing any more and is
  gone.
* **Code with CRLF** is read again from the joined text: from comrak's text
  alone it cannot be told whether a space was stripped.
* **Byte order mark:** the walk over a line's prefix passes over it on line 1.
* **`anchor_literal`'s search, `code_end` and `places.rs` are kept:** they are
  still reached. In paragraphs they change a place only for `&nGt;`, `&nLt;`
  and `&ngE;` followed by the same characters (for the worse), and in the
  paragraphs with an underline after definitions, whose places are wrong
  anyway. In cells they matter where a body row starts at another byte than
  the header, mostly without a leading pipe.

**For cells-without-leading-pipe:** its cause is wider than its title. comrak
counts every row from the header's start, so rows with leading pipes are hit
as well: header behind two spaces and a row behind a tab in a list, or a
table on the first line after a byte order mark, show their body cells as raw
source (`*b*`). A cell that starts with a wide character can even get wrong
places. With that put right, the search and `code_end` can go.

**Left:** definitions and an underline above a table, as before. After a byte
order mark such a paragraph now keeps comrak's places too, as without one.

A probe (not committed) compared the parser of `main` with this one on random
documents, with LF, CRLF, lone CR and all three mixed, one in ten after a byte
order mark. "Differ" is documents.

| input | documents | differ |
|---|---|---|
| paragraphs above tables, in containers | 2,551,360 | 1,838,740 |
| definitions | 2,579,377 | 382,912 |
| mixed markdown | 1,645,984 | 279,883 |
| tabbed lists | 7,779,697 | 68,839 |
| 781 markdown files, as they are and with LF, CRLF and CR | 3,124 | 76 |

Every difference is one of the four parts. One document had more misplaced
spans than before: a byte order mark, definitions and an underline above a
table. In the files, 19 of them, tables in lists get their last ` |`, and the
items and the list that end with them their last `|`.

Fuzzed for panics through the whole `parse`, overflow checks and debug
assertions on, two minutes: 5,844,674 documents of the pieces, 25,592,381 of
random bytes and characters, 5,574,243 cut and joined from the repository's
markdown. No panic; one block of 81 million kept comrak's places.

Release, one `parse`, 100 kB to 1 MB, all in proportion and about as on
`main`: one line of `\|` 2 to 26 ms, one line of markup with `\|` 36 to
655 ms, many lines 16 to 428 ms, tables that end 90 nested items 43 to 502 ms.

**Verified (orchestrator, 2026-12-24):** `xtask red` 2 of 2; full `xtask ci`
passed. The acceptance tests are unchanged by the implementer; the diff was
read by the orchestrator. `anchor_literal`'s search and `code_end` stay until
cells-without-leading-pipe: the probe counted what still reaches them.
