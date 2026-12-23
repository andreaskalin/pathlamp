# The parser gives inline text its place in cells, tabbed lists and beside a NUL

As a reader
I want links in a table cell shown as links, and hits at the right place
so that a rare character before them does not matter.

## Refinement

* **Found 2026-12-23** by the second implementer of align-older-losses; older.
  Three faults in the places `crates/pathlamp-markdown/src/inlines.rs` gives:
  * **A table cell with escaped pipes before a wide character:** the places
    after them are wrong, and `| \|\|世[x](v) |` is shown as raw source. The
    one a reader can see.
  * **A lone NUL between markup:** `anchor_literal` takes it for a later
    space. A three-line fix was tried: keep comrak's range when its source,
    with NUL read as a space, equals the text. It changes `doc.links` in
    documents with a NUL (a reference had been reported as an autolink); all
    the changes looked at were corrections.
  * **A line that starts with `](u)` in a nested list indented with a tab:**
    `line_shift` reads the shift from the wrong node.
* **Also seen by inline-markup-quadratic (2026-12-23), kept as they were:**
  * A cell with both wide characters and escaped pipes, in either order:
    ``| a | `a\|b` a\|b 日本 *a* |`` starts the emphasis a byte late, and
    `| a | a\|b [*日* a\|b](u "t") |` ends a text past its link. The cell
    property in `tests/span_places.rs` leaves the mix out; put it in.
  * After a link over two lines, then a code span over two lines, comrak's
    columns are off by any length: ``[](\n)xxx`\n`*a* `` (`\n` a line
    ending). A fourth fault; if it is not small, file it by itself.

## Acceptance criteria

- [x] In each of the three, the spans after the unusual part have their own
      source, and the cell shows a link.
- [x] The parser's range properties hold with these among their pieces.

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100). After
  inline-markup-quadratic, which works on the same functions.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

comrak's columns are byte columns (inclusive end). What it reports,
what we give, and what is right:

| input | comrak | we give | right |
|---|---|---|---|
| cell `\|\|世[x](v)` | columns of the cell with each `\|` as one byte, which is what `unescape_pipes` expects | one raw text span: the source is shown | text `\|\|世`, then the link `[x](v)` |
| cell `\|世[x](v)` | the same | link source `x](v)`, kind autolink | link `[x](v)`, explicit |
| `*a*`, NUL, `*b*` `c` | a text `" "` at the NUL's column (the NUL is parsed as a space) | the text takes the next real space; all after it is empty; a cell is shown raw | the text `" "` has the NUL as its source |
| `1. - [a`, then tab `](u)*b*` | columns of line 2 one byte too far | link ends after `*`, emphasis is `b* ` | link ends at `)`, emphasis `*b*` |
| `- - [a`, then tab `]b *c*` | right | every column of line 2 one byte too early (link without `]`, emphasis `*c`) | comrak's columns |

* **Escaped pipes.** comrak is right. `Ctx::offsets` moves a reduced
  byte column onto a character boundary of the unreduced source, and
  `unescape_pipes` adds the pipes after that. So any character of
  several bytes will do (`é` too), not only a wide one.
* **NUL.** comrak is right; `anchor_literal` compares the text with the
  source, where the NUL is not yet a space.
* **Closing line.** `line_shift` takes the first node after the break
  to start right after the line's indent. After `]`, `](u)` or `][r]`
  it does not: a true shift is missed or one is made up. The shift is
  comrak's (bytes).
* **Fourth fault: left out of the tests**, not small and wider than
  noted: no code span is needed. comrak does not count a line ending
  inside the `(…)` or `[label]` that closes a link or image
  (``[a](`` / ``u)b *c*``): every later position stays on the earlier
  line, its column counting on in bytes of the joined content, and every
  later line of the block is one too low. All spans after it are empty
  or misplaced, and a link among them can get the wrong kind. It needs
  a story of its own.
* **Also seen, not tested:** the same shift is unread on a line that a
  code span runs onto (``1. - x `a``, then tab `` `*b* ``: emphasis is
  `b*`), as no break precedes its first node.
* **Changed tests**, both pinned a wrong place:
  `span_places.rs::escaped_pipes_in_cells` (the text in the bold of
  `日\|日 **日**` took the closing `*`); `links.rs`, the image in a cell
  whose alt pieces had no places, renamed
  `an_image_in_a_table_cell_after_escaped_pipes_has_pieces_with_their_source`.
  The cell property of `span_places.rs` now mixes wide characters and
  escaped pipes. `tests/common/mod.rs` reads a NUL as a space and allows
  the indent before a closing `]`.
* **New:** `tests/rare_places.rs` (markdown and layout),
  `tests/rare_places_guard.rs` (right today). The tests were seen to
  pass together with a rough fix, not committed.

## Implementer's notes (2026-12-23)

All in `crates/pathlamp-markdown`; no contract, no dependency. The
acceptance tests are unchanged.

* **Escaped pipes:** the `\|` are put back (`unescape_pipes`) before a place
  is moved onto a character boundary, not after.
* **NUL:** `Ctx::read` is the text as comrak reads it, byte for byte, and
  `anchor_literal` compares and searches in that. A text that is a space has
  the NUL as its source.
* **Closing line:** `line_shifts` no longer looks at comrak's nodes. It
  works the shift out from the line's indent and the widths of the items and
  footnotes around the block: only a lazy continuation line is shifted, by
  what is left of the tab that a block further out splits. This covers the
  line that a code span or an HTML tag runs onto (`tests/tab_shift_run_on.rs`,
  red first), and takes away a shift that was made up after a tab and a quote
  marker (`- > a` / tab `> b *c*`: the emphasis was `*`).
* **Added, found by the probe:** a pipe after an escaped backslash (`\\|`)
  is not an escaped pipe to comrak, but was counted as one, so in
  `| \\| *b* c |` the emphasis was `b* `. Red test first
  (`tests/escaped_backslash_cell.rs`).
* **The fallback for an alt text without places** can still be reached, in a
  paragraph and in a cell: ``![&nGt;*a*≫⃒](u)``, where the entity is taken for
  the same character further on. `tests/alt_text_fallback.rs`.
* **A fifth fault, older, not fixed:** in a paragraph that starts with a link
  reference definition and goes on with text on the next line (`[z]: /z` /
  `b *c* d`), comrak gives every place on too early a line, as it does not
  count the lines of the definition. All spans of the paragraph are
  misplaced. It needs a story of its own.

A probe (not committed) compared the parser before with this one. Every
difference was put in a class, and a span whose source plainly is not its own
was counted. Random documents, mixed: 2,000,000, of which 521,194 differ
(NULs and escaped pipes are in most of them). Random tabbed lists: 6,000,000,
of which 123,966 differ. The 729 markdown files of the repository: none
differs; of 145,800 pieces of them changed at random, 18 do. Without the
fourth and fifth faults, every difference is one of the above, and in the
tabbed lists no document has more misplaced spans than before. In paragraphs
with the fourth or fifth fault, misplaced spans are misplaced differently:
fewer in all, more in some documents.

Release, one `parse`, milliseconds at 100 kB / 200 kB / 400 kB / 1 MB:
NULs between emphasis 56 / 62 / 123 / 322, in a cell 19 / 51 / 120 / 330;
`\|世[x](v)` in a cell 9 / 20 / 44 / 120; lines in a tabbed list
14 / 32 / 74 / 234, each closing a link 12 / 25 / 58 / 173, under 90 items
28 / 57 / 196 / 662.

**Verified (orchestrator, 2026-12-23):** `xtask red` 4 of 4; full `xtask ci`
passed. The acceptance tests are unchanged by the implementer; the diff was
read by the orchestrator. The pipe after an escaped backslash is accepted as
part of the story. The fourth and fifth faults are places-after-multiline-link
and places-after-definition.
