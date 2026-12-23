# Text after a link definition in the same paragraph has its own source

As a reader
I want markup and links right under a line such as `[z]: /z` shown as such
so that a missing blank line does not spoil a paragraph.

## Refinement

* **Found 2026-12-23** by the implementer of inline-places-parser; older. It
  needs no rare character.
* A paragraph that starts with one or more link reference definitions and goes
  on with text on the next line: `[z]: /z` / `b *c* d`. comrak takes the
  definitions out and does not count their lines, so every place in the
  paragraph is on too early a line, and all its spans are misplaced.
* The same root as places-after-multiline-link (line endings comrak does not
  count). Here the lines are missing at the start of the block only, which is
  simpler: do this first, in a way the other can build on.

## Acceptance criteria

- [x] After one and after several definitions, also with a title or a
      destination on its own line, in paragraphs, quotes and lists, with LF
      and CRLF, every span has its own source and `doc.links` the right kinds.
- [x] The parser's range properties hold with such paragraphs among their
      pieces.

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100). After
  inline-places-parser.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

**What comrak reports** (0.55). The paragraph keeps the lines of the
definitions: it starts at the first one and ends at the last line of
text. It takes the definitions out of the content and then reports line
`k` of what is left on line `start + k`, and its column with what was
stripped from line `k` of the paragraph, not from line `start + k + n`
(`n`: the lines of the definitions). So for a text position `(L, C)` the
source is on line `L + n`, at column
`C - stripped(L) + stripped(L + n)`; `stripped` of the first line is the
paragraph's start column, of a later one its prefix and indent (then the
tab shift of `line_shifts`, of line `L + n`).

| paragraph | comrak |
|---|---|
| one or several definitions; destination, title or label over two lines; LF or CRLF; quote, list, footnote, lazy lines | as above |
| an invalid definition after valid ones | the valid ones go, the rest is text; same fault |
| setext heading (`===`, `---`) | the heading keeps the lines; same fault |
| only definitions, then `===` or `---` | the underline line is the first line of text; same fault |
| before a table header | the definitions stay text and define nothing; right today |
| after a task marker | the same; right today |
| a tab that a list takes a part of, on the first line of text | the rest of the tab is spaces at the start of the text (`" b "`, not shifted back) |
| the same on a later definition line | that definition is text |

* **Block range:** it holds the definitions' lines, as today. They have
  no block of their own, no rule says the range is wrong, and the guard
  pins it. The first span starts where the text does.
* **Tests:** `tests/definition_places.rs` (markdown and layout),
  `definition_places_guard.rs` and `definition_lines_budget.rs` (right
  today). They ask that the spaces left of a split tab are no text. The
  property leaves tabs off definition lines (the last row of the table)
  and has no link over two lines. No older test pins a wrong place.
* **Seen to pass** with a rough fix, not committed (40,000 property
  cases; all tests of both crates but the cost of many definitions, which
  the rough fix, quadratic, was not run on).

## Settled by the orchestrator (2026-12-23)

* The block's range keeps the definitions' lines, as today.
* The rest of a split tab that comrak puts as a space at the start of the
  first text line is dropped, as the tests have it.
* comrak keeping definitions as text before a table or with a tab split on a
  later definition line is comrak's reading; not ours to repair.

## Implementer's notes (2026-12-23)

All in `crates/pathlamp-markdown`; no contract, no dependency. The
acceptance tests are unchanged.

* **How many lines the definitions take** is read from the source again
  (new `definitions.rs`), by comrak's own rules and in the text comrak had
  (the lines without their prefixes, a NUL as a space, the line endings as
  they are). Counting comrak's lines fails after a link over two lines, and
  matching the first text fails when the text looks like a definition. A
  property holds the reader against comrak itself, which keeps the
  definitions as text above a table: 4,000,000 texts of pieces of
  definitions, none read otherwise. Nothing is moved where comrak keeps them:
  above a table, after a task marker, in a `#` heading.
* **Prefixes** (new `prefix.rs`): what the quotes, items and footnotes around
  a paragraph take off each of its lines, walked as comrak does. A place is
  mapped by (line, bytes counted as prefix, bytes of the real prefix), so
  places-after-multiline-link can add its lines to the same map. It replaces
  the older code for the shift of a split tab.
* **Indent of a lazy first line of text** (`> [z]: /z` / two spaces, `b`):
  comrak keeps it as text; it is dropped, spaces as well as a split tab.
* **Two things more**, red tests first (`tests/definition_lazy_lines.rs`):
  * A last line `>` that is lazy text was cut off the blocks around it, as
    their end was checked against the last inline node, which is on too early
    a line. The paragraph's own end is used. This also corrects such blocks
    after a link over two lines.
  * **Outside the story's paragraphs:** a tab split *behind* a quote's marker
    (`> 1. - - a` / `>`, space, two tabs, `*b* c`: the emphasis was `b* `).
    The walk over the prefixes gets it right; the old code did not look there.
* **Older faults seen, not fixed:** the end of an HTML tag over two lines when
  the lines' prefixes differ in length (comrak takes the wrong line's); a
  paragraph right above a table, with CRLF, can end too early; the block of a
  task whose marker comes after a definition starts inside the definition.

A probe (not committed) compared the parser of `main` with this one, and
counted spans whose source plainly is not their own.

| input | differ | of these outside a paragraph with definitions |
|---|---|---|
| 2,000,000 documents made of definitions and near-definitions | 1,434,405 | about 19,000: a tab behind a quote marker, or the block end above |
| 6,000,000 mixed documents, hardly any definition | 65 | the block end above |
| 6,000,000 tabbed lists, some with a definition | 339,127 | about 4,300, the same two |
| 732 markdown files of the repository | 0 | |
| 146,400 pieces of them changed at random | 6 | 0 |

More misplaced spans than before only in documents with a link over two lines
(places-after-multiline-link): 1,847 documents, against some 600,000 with
fewer. Second check: 3,100,000 paragraphs have the spans they have when their
definitions are blanked out, but for 42 whose text opens a code fence when
nothing is above it.

Release, one `parse`, milliseconds at 100 kB / 200 kB / 400 kB / 1 MB:
definitions, then as many lines 24 / 29 / 57 / 159; the same with lazy lines
in 40 lists 11 / 25 / 59 / 213; paragraphs of a definition and a line
8 / 16 / 33 / 112; a title over many lines 2 / 3 / 7 / 18; a title that never
ends 16 / 46 / 103 / 313; a label that is too long 20 / 54 / 113 / 302;
tabbed lines under 90 items 24 / 57 / 190 / 669 (as before).

**Verified (orchestrator, 2026-12-23):** `xtask red` 3 of 3; full `xtask ci`
passed. The acceptance tests are unchanged by the implementer; the diff was
read by the orchestrator. The two corrections outside paragraphs with
definitions (a last lazy `>` line, a tab split behind a quote marker) are
accepted. "Every span" has one exception, an HTML tag over two lines, which is
in places-above-crlf-table.
