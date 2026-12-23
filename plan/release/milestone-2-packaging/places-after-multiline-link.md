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

- [x] Every span after such a link has its own source, in paragraphs and
      headings, also in quotes and lists, with LF and CRLF; `doc.links` gives
      the right kinds.
- [x] The parser's range properties hold with such links, and code spans over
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

## Implementer's notes (2026-12-23)

All in `crates/pathlamp-markdown`; no contract, no dependency. The
acceptance tests are unchanged.

* **One map per block** (new `joined.rs`): the lines of a paragraph or setext
  heading of more than one line are joined as comrak joins them, and the
  places of its nodes put right in comrak's tree before spans are made. It
  covers definitions, split tabs, uncounted line endings and the ends of code
  spans and tags over lines, and replaces the code for each of them.
* **Uncounted line endings are not searched for.** Every ending comrak counts
  is in a node of the tree (a break, a code span, a tag), so the next counted
  line is the one after the line that node is on. No look-alike in the source
  can fool it, as the source is not read for it.
* **The `)` of a link** is read (`closing_end` in `definitions.rs`, sharing
  the readers of destinations and titles), from the `]` behind the last node
  in the link's text, and only taken when the destination ends where comrak
  ends the link. A property holds it against comrak: 1,000,000 cases.
* **Left as they are:** `anchor_literal`'s search and `code_end`. Outside
  cells they now only matter after a `\|` above a table, so
  escaped-pipe-above-table can look at removing them. The search does harm in
  one case: the text of `&nGt;` is longer than its source and is taken from a
  later place with the same characters.

**Older faults seen, not fixed:** definitions, then `===` or `---` as text,
then more text right above a table (`[z]: /z` / `===` / `a` / `| h |` /
`|---|`): comrak names too early a line for the paragraph's end and for the
table as well. Such a paragraph keeps comrak's places.

Likewise a file that starts with a byte order mark and then a definition: its
lines are not taken for one, so what follows is on too early a line.

**Places that do not fit** (asked for in review): the places of a block are
all worked out before any is written. If a line or a column does not fit the
joined text, `Joined::byte` says so and the whole block keeps comrak's places.
A place inside a character does fit: `\|` above a table gives such places in
sound files, and falling back there misplaced more than before. The text is
only read by its bytes from them, and `on_characters` moves them out, as
before. Fuzzed for panics through the whole `parse`, overflow checks on, two
minutes: 10,031,181 documents of the pieces, 37,261,642 of random bytes and
characters, 6,660,463 cut and joined from the repository's markdown. No panic;
the fallback was taken twice, both for a byte order mark, a definition and an
underline above a table.

A probe (not committed) compared the parser of `main` with this one on random
documents with LF, CRLF, lone CR and all three mixed, links and images over
lines among the pieces, and counted spans whose source plainly is not theirs.

| input | documents | differ |
|---|---|---|
| definitions | 3,653,019 | 2,558,520 |
| paragraphs and tags in containers, most above a table | 3,491,727 | 2,358,557 |
| mixed markdown | 1,316,977 | 745,185 |
| tabbed lists | 6,473,897 | 1,235,443 |
| 779 markdown files, as they are and with LF, CRLF and CR | 3,116 | 0 |

Every difference is in a block with a link or an image over lines (some in an
image's alt text), or in a paragraph above a table with a `\|`. Some 130
documents have more misplaced spans than before, all with a `\|` above a
table: the whole image or link is found now, and the `\|` shifts what is in
it.

Release, one `parse`, milliseconds at 100 kB / 200 kB / 400 kB / 1 MB: many
links in one paragraph 23 / 50 / 102 / 257; images nested in each other
7 / 38 / 56 / 251; `[a](` never closed 14 / 34 / 74 / 380; one title over
lines 2 / 4 / 7 / 18; a title of `\"` 0 / 1 / 2 / 4. `main` takes about the
same. Slower is a paragraph of lazy lines in 45 nested tasks, 64 / 129 / 259 /
651 against 5 / 9 / 20 / 54: its prefixes are now always worked out.

**Verified (orchestrator, 2026-12-23):** `xtask red` passed; full `xtask ci`
passed. The acceptance tests are unchanged by the implementer; the diff was
read by the orchestrator, who asked for `Joined::put_right` to hold for any
place comrak may give: a block whose places do not fit keeps comrak's. 54
million random and hostile documents: no panic. What is left is in
escaped-pipe-above-table.
