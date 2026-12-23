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

- [ ] In each of the three, the spans after the unusual part have their own
      source, and the cell shows a link.
- [ ] The parser's range properties hold with these among their pieces.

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
