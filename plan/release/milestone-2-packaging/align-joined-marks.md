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
