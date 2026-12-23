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

- [ ] After one and after several definitions, also with a title or a
      destination on its own line, in paragraphs, quotes and lists, with LF
      and CRLF, every span has its own source and `doc.links` the right kinds.
- [ ] The parser's range properties hold with such paragraphs among their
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
