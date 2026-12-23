# Text after a mark that joins as shown still maps to its source

As a reader of text with combining marks
I want links, search hits, the selection and the cursor to be at the right
place in the rest of the paragraph
so that one unusual character does not lose it.

## Refinement

* **Found 2026-12-23** by map-compact-oracle-code; older.
* `align` in `crates/pathlamp-layout/src/inline.rs` looks each grapheme of
  the shown text up in the source. Where a mark joins another character as
  shown than in the source, the grapheme is not there, and all that follows
  in the span maps to one place (offset 0 in the probes).
* Two inputs, shown by the strict round-trip law of `tests/map_compact.rs`:
  `U+0600` before an escape (`U+0600` then `\_bcd`), and U+09CB at the
  start of the second line of a code span, where the newline is shown as a
  space.
* The property's strict generator (`paragraphs`) leaves the marks U+0600,
  U+09CB, U+1933 and U+11D93 out because of this; the oracle has the same
  fault, so the comparison passes.

## Acceptance criteria

- [ ] In both inputs, and with an entity in place of the escape, the text
      after the mark maps to its own source.
- [ ] The strict round-trip law holds with the four marks among the
      characters of `paragraphs`.

## Execution notes

* **Crates:** pathlamp-layout (the oracle too). **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

* **Tests:** `tests/align_joined_marks.rs` (source of every cell, and the
  cell of every offset in a grapheme's source), with guards without the
  mark. In `tests/map_compact.rs`, the four marks moved from `nasty` to
  `paragraphish` (which `nasty` includes), and fixed cases run the strict
  law at width 1. At width 80 the law holds even when all that follows
  maps to offset 0; only wrapping shows it.
* **The marked cell.** Its grapheme is made of several source pieces
  (mark and `\_`, mark and entity, newline and mark). It is one unit
  whose range runs from the first piece to the end of the last: its
  cells map to the start, every offset inside maps to it. This is what an
  entity (one unit over the whole entity) and CRLF shown as a space (both
  bytes) do. A backslash after the mark is inside the range, not a
  separate thing that renders nothing.
* **More inputs with the same fault**, each with a test:
  * `` `\n U+09CB bcd` `` (no space): the newline opens the code span.
    The opening step of `align` strips it, because it asks for the first
    grapheme to be exactly a space; here it is the space and the mark.
  * `` `  \n U+09CB bcd ` ``: the one space stripped before the text is
    not seen as stripped when the text starts with a space too, so the
    search for the cluster starts one byte early and does not find it.
  * Source skipped between the newline and the mark: `` `a\n\t U+09CB` ``
    (indentation the parser strips) and `` > `a\n> U+09CB` `` written
    with no space after the `>` of the second line. The cluster's two pieces are not
    adjacent; the unit covers what is between them.
* **`&amp;bcd`** maps `bcd` rightly today, by the search forward; only
  the marked cell's range is short. The tests use `&copy;bcd` and
  `&amp;amp`, which fail.
* **Checked for other causes:** a throwaway fix of `align` (and the
  oracle's), outside the worktree, passed all the tests here and then
  ran the strict `paragraphs` property for some 9 minutes with no
  failure. It is not committed and is no model for the implementation.
