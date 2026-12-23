# Cells of a row that starts elsewhere than the header have their places

As a reader
I want a table whose rows are indented differently shown like any other
so that its cells are not raw source.

## Refinement

* **Found 2026-12-23** by the test writer of escaped-pipe-above-table; both
  older and rare.
* A body row indented more than the header: `x | y` / `--|--` /
  `  a *c* | d` shows the first cell as raw source.
* In a quote, a row with no space after `>`: `> h | i` / `> --|--` /
  `>k *l* | *m*` gives the emphasis the source `l* `.
* **Wider than first thought** (the implementer of escaped-pipe-above-table):
  comrak counts the columns of every row from where the header starts, so rows
  with leading pipes are hit too when they start at another byte:
  * a table in a list with spaces before the header and a tab before a body
    row shows `*b*` raw;
  * a table on the first line after a byte order mark shows all its body cells
    raw;
  * a cell that starts with a wide character can get wrong places.
* When cells have their places, nothing known but the entities `&nGt;`,
  `&nLt;` and `&ngE;` (which it makes worse) needs `anchor_literal`'s search
  and `code_end`: take both out, with `places.rs`, if a probe agrees.

## Acceptance criteria

- [ ] In all of these, in lists, quotes and footnotes, each cell's spans have their own
      source and the cell is shown rendered.
- [ ] The parser's range properties hold with such rows among their pieces.

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100). After
  escaped-pipe-above-table.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

**What comrak reports** (0.55). Let T be the column where it takes the table
to start: where the header's paragraph starts on that line. The column of a
cell of **every** row is T plus the place of the cell (just after its pipe,
or the start of the row) counted from the row's own first byte that is no
space, tab or quote or list prefix. The inline columns follow the cell's:
past its leading spaces, then in the text with `\|` as `|`. The true column
has the row's own start in the place of T. So a whole row is off by (row's
start - T) bytes. That difference comes from:

* another indent, a quote marker without its space, tabs (they are one byte
  each), in quotes, lists and footnotes;
* a byte order mark: it counts in T on line 1 and in no later row;
* a lazy header line with an indent: T is where the block starts, and comrak
  trims the indent off the first cell without counting it. Only that cell of
  the header is off.

CRLF and CR give the same columns as LF. Wide characters change nothing in
the columns; a shifted place can fall inside one. A body row cannot be lazy,
and one indented four columns past its block ends the table.

`rows` in `blocks.rs` accepts comrak's places when they happen to lie in the
cell (a cell without a leading pipe), so some rows get wrong places (the
source `l* ` for `l`) and not only raw source. `cell_bounds` takes a byte
order mark for text of the first cell; this shows only if comrak's places are
corrected.

**Tests:** `tests/cell_places.rs` (markdown and layout). In
`table_paragraph_places.rs` the property no longer indents rows without a
leading pipe as the header is (where the pieces kept them out). Guards:
`cells_budget.rs`, new pieces in `props.rs`. No older test pins a wrong place.

**Seen to pass** with a rough fix, not committed (move the columns of a
cell's nodes by the difference between the cell's start and comrak's; all
tests of the three crates, both table properties with 40,000 cases).

**Left to the implementer:** taking out `anchor_literal`'s search,
`code_end` and `places.rs` if a probe agrees; no test asks for it.

## Settled by the orchestrator (2026-12-24)

* A lazy header line with an indent is part of the story, as the tests have it.
* A header on a task item's line losing its checkbox is comrak's reading: left.
