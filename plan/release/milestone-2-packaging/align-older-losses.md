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

- [x] In each of the four the text after the unusual part maps to its own
      source, and the entity's characters to the whole entity.
- [x] The strict round-trip law of `tests/map_compact.rs` holds with these
      among the pieces of `paragraphs`.
- [x] The link in alt text above maps as it did before align-joined-marks.
- [x] A property builds inline markdown piece by piece with the source offset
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

* **The parser hands the places over.** An image's `children` are the
  leaves of its alt text (`text`, `code`, `break`), each with its source;
  containers in it are dropped, and so is a footnote reference, as before.
  The layout lays them out as a link's children, all with the image's class
  and link. The reader of alt text in the layout is gone, here and in the
  oracle: 294 lines of code for 682 in the layout crate, 18 more in the
  parser crate.
* **A line ending in an alt text ends the line**, joined or not, as it did.
* **One piece where there are no places:** nested deeper than 16 levels, or
  where the parser's positions leave a piece without a source, the alt text
  is one `text` leaf with the image's range, and is searched. Without this a
  table cell lost its image (an escaped pipe before a wide character).
* **The outline** takes an image's text from its link's `title`, so that a
  heading's text and slug are as before. No other reader of spans changed.
* **Shown otherwise:** a CRLF in a code span in alt text is one space, not
  `^M` and a space. A combining mark right after markup in alt text is a
  unit of its own, as after markup in a link's text, so a word broken in
  the middle can break before it.
* **Other text** keeps the search as the last resort. An entity of two
  graphemes is the source of both; a NUL is the source of its space, in
  text too; the blank stripped from a code span is found by the parser's
  own rule; the indent and quote markers of a span's next line are skipped
  as such.
* **Older faults found and mended besides:** `&amp;amp;` (shown as `&amp;`)
  misplaced what follows; a `>` shown first on a line of a code span in a
  quote mapped to the quote's marker.
* **Compared with the reader** on 2 million random documents full of alt
  text: links, outline and shown text the same but for those two. Cells that
  are misplaced or lost went down in all kinds of documents, by half or more
  in paragraphs, quotes and headings without a NUL. In 0.1 % of the
  documents some are worse, nearly all from positions that are as wrong in
  text outside an image:
  * after an escaped pipe and a wide character in a table cell. Outside an
    image such a cell can be shown as its raw source
    (`| \|\|世[x](v) |`), which is so on `main` too;
  * on a line in a nested list with a tab for indent that starts with the
    end of a link or an image (`](u)`): its shift is read from the wrong
    node (`line_shift`);
  * a NUL alone between markup, which is taken for a space further on
    (`anchor_literal`).
* **Time** (release, medians): 1.8 MB dense, parsed and laid out, 329 ms
  after 330 on `main`; prose the same. 1.4 MB of images with markup 315 ms
  after 182. Markup in the alt text on a line of 100 000 bytes costs what it
  does outside an image, which grows with the square of the line: 0.5 s,
  8 s in a table cell.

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

**Verified (orchestrator, 2026-12-23):** every red commit red; full `xtask
ci` with `main` and file-named-dash merged in passed (744 test binaries).
The diff was read by the orchestrator; it goes to the next daily review
(a change of the document model, and of parser and layout).
