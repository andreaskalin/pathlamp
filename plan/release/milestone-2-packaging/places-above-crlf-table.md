# A paragraph right above a table has its places in a file with CRLF

As a reader of a file written on Windows
I want links, search and positions to work in the lines above a table
so that a file's line endings do not matter.

## Refinement

* **Found 2026-12-23** by the implementer of places-after-definition; older.
* `para *x* one` right above `| a |` / `|---|` / `| b |`, no blank line
  between, each line ended with CRLF: the paragraph and all its spans have
  the range 0..0. With LF they are right. comrak splits the paragraph off the
  table's header and ends it too early; how far with several lines, and in a
  quote or a list, is to be found out.
* `content_end` in `crates/pathlamp-markdown/src/blocks.rs` has an exception
  for such a paragraph: it should go with this.
* **Beside it, smaller:** an HTML tag over two lines ends at the wrong place
  when the prefixes of the two lines differ in length (`> <a` / `b>`).

## Acceptance criteria

- [ ] A paragraph of one and of several lines right above a table has the
      range and the spans with CRLF, and with a lone CR, that it has with LF;
      in quotes and lists too.
- [ ] An HTML tag over two lines has its own source whatever the prefixes.
- [ ] The parser's range properties hold with both among their pieces, with
      all three line endings.

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100). After
  places-after-definition.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

**What comrak reports** (0.55) for the lines right above a table. It makes
the paragraph in `try_inserting_table_header_paragraph`: the end column is
the prefix of the last line plus the bytes of that line, counted back over
the last line ending one byte at a time.

| the paragraph's last line ends in | reported |
|---|---|
| LF or CR | right |
| CRLF | the end column counts nothing of the line: `(last line, prefix)`; one line gives 0..0, more give an end right after the last line's prefix |
| CRLF, last line lazy in a list item | the end line is wrong too (`1:3` for a paragraph of two or three lines) |

* Only the ending of that one line matters; earlier and later ones do not.
  The same in quotes, alerts, lists (also tab-indented), tasks, footnotes.
* The inline nodes are right where the paragraph's end is put right. Our
  block range ends too early, and the spans are clamped into it, so later
  lines are empty and `doc.links` calls every link an autolink. The tab
  shift (`shifted_lines`) reads the node's end line, so it must see the
  right one.
* The table's range and cells are right, except a header-only table in a
  footnote (below).

**An HTML tag over several lines.** The end column takes the prefix of
paragraph line `n` (`n`: the line endings in the tag) in place of the tag's
last line. So a tag on the paragraph's **first line is right**, also
`> <a` / `b>` as in the refinement; it is wrong from the second line on
(`> x` / `> <a` / `b>`), too far or too short. comrak puts spaces in the
tag's literal for the rest of a split tab.

* **Tests:** `tests/table_paragraph_places.rs` (markdown and layout),
  `html_tag_lines.rs`, `table_paragraph_budget.rs` and more pieces in
  `props.rs`. No older test pins a wrong place. `tests/common/mod.rs` is
  loosened for tags: a later line of a tag's source can have a prefix that
  its text has not.
* **Seen to pass** with a rough fix, not committed (all tests of both
  crates; 200,000 property cases).
* **Kept out of the properties** (other faults): `\|` in a paragraph above a
  table, header-only tables in footnotes, links over two lines.

## Settled by the orchestrator (2026-12-23)

* The HTML tag fails from the paragraph's second line on, as the notes say;
  the refinement's example was wrong.
* An inline HTML span's text keeps the file's line ending: it is the source.
* The two other faults found are escaped-pipe-above-table.
