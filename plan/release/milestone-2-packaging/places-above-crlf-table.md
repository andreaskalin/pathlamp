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
