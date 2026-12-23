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

## Test writer's notes (2026-12-23)

**What comrak reports** (0.55). It joins the lines of a paragraph or setext
heading, without their prefixes but with their line endings, into one text,
and counts a line when it passes an ending as a break, in a code span or in a
tag. Endings inside the `(...)` or `[label]` that closes a link or image are
not counted. A position `(L, C)` then is:

* `k = L - start` indexes comrak's prefix lengths (`off[k]`), and the text is
  in the line that the `k`th **counted** ending leads into (the first line:
  `k = 0`), which is later in the source than line `L`;
* byte `C - 1 - off[k]` from the start of that line **in the joined text**,
  across any uncounted endings (a CRLF is two bytes), is the place; an end
  column is the last byte. Its source is that byte's line, behind its own
  prefix (and less the spaces of a split tab);
* after definitions, `k` counts the lines from the block's start as comrak
  names them, and the text starts after the definitions, as
  places-after-definition has it.

So the next counted ending puts columns right and leaves every later line one
too low per uncounted ending. Start and end of a node are each read this way.

| case | comrak |
|---|---|
| line ending before the destination (`[a](` / `u)`) | the link ends at its `)` |
| line ending between the destination and `)` (a title on its own line or over lines, `u` / `)`) | the link ends at the **last byte of the destination** (`<v>`: its `>`), so the `)` must be searched for, past a title that may hold `)` and `\"` |
| `[a][` / `r]`, `[a][r` / `]`, `[a][` / `]` | ends at the `]`, by the rule |
| `[a` / `b][]`, `[a` / `b]` | counted; right today |
| image, image in a link, several links | the same; the misses add up |
| code span or HTML tag over lines, after a miss | the end's column takes `off[n]`, `n` the endings in the node, not `off[k]` (the fault `tag_end` and `code_end` repair today) |
| `[a](` and a blank line | no link |

Quotes, alerts, lists (tab-indented, lazy), tasks, footnotes, above a table,
LF, CRLF and CR: all by the rule. The kind is wrong because `links::link`
reads it from the cut source (`[a](u` is taken for a reference).

* **Tests:** `tests/multiline_link_places.rs` (markdown and layout),
  `multiline_link_budget.rs`, and links over two lines among the pieces of
  `definition_places.rs`, `table_paragraph_places.rs`, `props.rs` and
  `inline_props.rs` (validity only). No older test pins a wrong place.
* In `table_paragraph_places.rs` the sample now ends in a definition, behind
  a line of one space (an empty line ended with LF after CR would be one
  CRLF), and `shape` writes the endings in a link's title as `\n`.
* **Seen to pass** with a rough fix, not committed (the three place files and
  the layout test; 20,000 to 40,000 property cases).
* **Kept out of the properties:** a line that is only a tag (on a lazy line
  comrak starts an HTML block), and `\|` above a table
  (escaped-pipe-above-table).


## Settled by the orchestrator (2026-12-23)

* A link's source holds the prefixes of its later lines, as a code span's.
* A title over two lines keeps the file's line ending, as inline HTML does:
  it is what the file says.
