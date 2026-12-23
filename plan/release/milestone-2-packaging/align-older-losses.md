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
* **Points:** 8 (5 before the parser handed the places over; 3 before the
  review's findings). **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

* **Tests** in `crates/pathlamp-layout/tests/`: `align_older_losses.rs`
  (fixed cases, the source of every cell), `align_known_places.rs` (the
  property) and `map_compact.rs` (new pieces in `paragraphish`, and
  wrapped fixed cases). The oracle is left to the implementer.
* **The strict law cannot hold as it was for an entity of two
  graphemes.** `&fjlig;` wrapped at width 1 puts `j` on the line after
  `f`, and both come from the whole entity, so `j` maps back to the
  line above. `round_trips` now allows exactly that, for `&fjlig;` and
  `&ThickSpace;`. The "same line" sentence of the module documentation
  of `src/map.rs` needs the same exception.
* **Two spaces.** CommonMark strips one space from each end of a span
  that has both, so in two spaces, `a`, one space, the first space is
  stripped and the second is shown. Without the trailing space nothing
  is stripped and both are shown (a guard). A space, then a newline,
  then `a `, is the same fault: the newline is what is shown.
* **Found by the property and tested**, as criterion 4 covers it: a
  character in alt text found earlier in skipped markup, a link's
  target (`![[a](u)u](y)`) or the backslash of an escape (`![\\a](y)`).
* **Found, outside the story, not tested:**
  * A newline in a code span in alt text loses what follows
    (``![a `b\nc` d](y)``). The generator puts no code span in alt text.
  * A NUL in text before an escape loses the rest of the span (`a`,
    NUL, `\&amp;`). `paragraphish` therefore has the NUL only before a
    newline in a code span; a NUL alone stays in `nasty`.
  * An image in an image's alt text finds letters in the inner target
    (`![![x](x)x](y)`). The generator nests no image.
* **The tests can pass:** a throwaway fix of `align` and the oracle,
  outside the worktree, passed the fixed cases, 400 000 cases of the
  property and 300 000 of the strict `paragraphs` law. It is not
  committed and is no model for the implementation.

**Orchestrator, 2026-12-23, on the writer's questions:**

* The exception in the strict law for `&fjlig;` and `&ThickSpace;` is
  accepted: one entity shown as two graphemes can be on two rows, and maps
  back to the first. The module doc of `map.rs` says so too.
* Taken into the story, as the same cause (alt text and skipped markup are
  searched, not read): a newline in a code span in alt text, a NUL in plain
  text before an escape, and an image inside alt text. The implementer
  writes their tests.

## As built (2026-12-23)

* **Alt text is read, not searched** (`crates/pathlamp-layout/src/alt.rs`).
  Its brackets are paired as the parser pairs them (targets with titles,
  no link in a link, images in it), its code spans and autolinks are found,
  and the shown characters are read in order past what is hidden. What the
  source does not tell is taken from the shown text: which `*`, `_`, `~`
  are emphasis, and whether a reference's label is defined. If the reading
  does not give the shown text (markup in a tag's attribute, a link around
  a reference), the image is searched as before, from its alt text on.
* **The parser cannot hand the places over** without a change to the
  document model: an image is a leaf with one text and one range.
* **Other text** keeps the search as the last resort. An entity of two
  graphemes is the source of both; a NUL is the source of its space, in
  text too; the blank stripped from a code span is found by the parser's
  own rule; the indent and quote markers of a span's next line are skipped
  as such.
* **Older faults found and mended besides:** `&amp;amp;` (shown as `&amp;`)
  misplaced what follows; a `>` shown first on a line of a code span or an
  alt text in a quote mapped to the quote's marker; an escaped delimiter
  after emphasis in alt text (`![**\*&copy;a**](y)`) lost what follows.
* **Compared with the old `align`** on random documents: without the
  story's inputs 277 of 1 million differ, all of them with a code span that
  opens with two blanks. In 400 000 full of alt text 2 938 differ; cells
  whose source does not hold what they show went from 4 230 to 29, the rest
  in three documents where the parser gives a span the wrong range (`[x](`,
  a newline and `)`).
* **Time** (release, whole layout, old and new alternating): prose 1.6 MB
  about 270 ms, no difference; 1.5 MB dense, 114 ms after 111 (3 %), as one
  line per paragraph 3 to 4 %. Hostile alt texts of 100 000 and 200 000
  bytes (open brackets, unclosed targets and titles, code spans) take twice
  the time for twice the length.
* **Left:** where only some of a run of `*` are hidden, the first ones are
  taken to be shown, so the one left of `*a**` in alt text can be a byte
  off. Containers nested deeper than 16 levels, flattened to text, are still
  searched. A CRLF in a code span in alt text is shown as `^M` and a space:
  the parser crate drops the CR in code spans, not in alt text.

## Orchestrator's decision (2026-12-23): the parser hands the places over

The reading above works and passes every test, but it is a second markdown
parser of 400 lines in the layout crate, and once more in the oracle, for
what comrak has already found: each piece of an alt text is a node with a
place. So the document model is changed (`docs/architecture.md`, "Spans
nest"): an `image` is a container as a `link` is. Its children are the
pieces of its alt text as leaf spans, each with its source; its own `text`
is empty; the alt text as a whole stays the `title` of its link.

* `alt.rs` goes, here and in the oracle, with what serves only it. The rest
  of the work on `inline.rs` stays: entities of two graphemes, NUL, CR, the
  stripped blank, the prefix of a following line.
* A link in an alt text is not a link of the document: `doc.links`, hints
  and link ids are as before, and no implicit link is found in an alt text.
* What an image shows, its class, its hit box and its outline text are as
  before. A CRLF in a code span in alt text is shown as in any code span.
* **Points:** 8 with this.
