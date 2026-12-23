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
