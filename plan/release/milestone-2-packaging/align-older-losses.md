# Entities in alt text, and rare characters in code spans, keep their place

As a reader
I want links, search hits and the cursor at the right place also after an
entity in an image's alt text
so that the rest of the text is not lost.

## Refinement

* **Found 2026-12-23** by the implementer of align-joined-marks; older, and
  without joining marks. All in `align` (`crates/pathlamp-layout/src/inline.rs`):
  * **An entity in an image's alt text**, `![&copy;x](y)`, loses every place
    in the alt text. The most likely one to be met.
  * **`&fjlig;`** is shown as two graphemes (`fj`), and what follows it is
    misplaced; so is what follows **`&ThickSpace;`**. No other named entity
    has the fault (all were tried).
  * **In a code span, a lone CR, or a NUL before a newline,** loses the rest
    of the span.
  * **A code span with two spaces before its text**, two backquoted spaces
    then `a`: the space shown maps to the one stripped.

* **From the review of 2026-12-23's layout merges:**
  * **New with align-joined-marks:** `![[s](eaU+0301bcd)eU+0301bcd](y)`, a
    link in an image's alt text, with decomposed accents in both its target
    and the text. The shown `e` with its accent, `b`, `c`, `d` map to 6, 10,
    11, 12, inside the target; before, to 14, 17, 18, 19. `cluster` finds the
    letter and its mark one at a time in skipped source. A grapheme whole
    further on should be found before one pieced together from skipped
    source.
  * **The tests do not see such a fault.** The oracle's `align` is the
    product's word for word, and the round-trip law accepts a wrong place
    that is unique and in order. A property is needed that knows each
    character's source offset because it built the text.

## Acceptance criteria

- [ ] In each of the four the text after the unusual part maps to its own
      source, and the entity's characters to the whole entity.
- [ ] The strict round-trip law of `tests/map_compact.rs` holds with these
      among the pieces of `paragraphs`.
- [ ] The link in alt text above maps as it did before align-joined-marks.
- [ ] A property builds inline markdown piece by piece with the source offset
      of every shown character (text, escapes, entities, code spans, links,
      images with links and entities in their alt text, joining marks), and
      every cell maps to its own.

## Execution notes

* **Crates:** pathlamp-layout (the oracle too). **Split roles** (P100).
* **Points:** 5 (3 before the review's findings). **Model:** sonnet (writer), opus (implementer).
