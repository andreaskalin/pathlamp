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

- [x] In all of these, in lists, quotes and footnotes, each cell's spans have their own
      source and the cell is shown rendered.
- [x] The parser's range properties hold with such rows among their pieces.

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

## Implementer's notes (2026-12-23)

All in `crates/pathlamp-markdown`; no contract, no dependency. The
acceptance tests are unchanged.

* **Per row** (`Ctx::row` in `blocks.rs`): the row's own start comes from the
  prefix its blocks give it (`prefix.rs`, as for paragraphs), and all its
  columns are moved by the difference to where comrak starts the table. A cell
  whose moved start is not just after its pipe stays raw source, as before.
  A lazy header counts its indent for every cell but the first.
* A pipe behind the indent of a lazy header ends an empty cell, as comrak
  reads it (the cells were one column off). A NUL is a space here too.
* The row's line is the one comrak names; the guess for another is gone.
* **The search in `anchor_literal`, `code_end` and `places.rs` are kept.**
  Besides the three entities, one thing still reaches them: a paragraph above
  a table with definitions and then an underline (`[z]: /z` / `===` / `a` /
  `| h |` / `|---|`), and that table's header, which comrak puts on too early
  a line. Nothing else changes a place. In 1.2 million documents of
  definitions a parser without them had more wrong spans in 41, all of this
  kind (the search finds the same text on the wrong line), and fewer in 66.
* **A way to take them out, not tried:** by comrak's code the header is on the
  line two above the first body row, or one above the table's end when it has
  none. With that put right in `Ctx::end_tables` the paragraph could be read
  as any other.

A probe (not committed) compared the parser of `main` with this one, with LF,
CRLF, CR and mixed, one in ten after a byte order mark:

| input | documents | differ |
|---|---|---|
| tables whose rows start anywhere | 1,690,411 | 779,047 |
| mixed markdown | 1,260,220 | 46,322 |
| definitions | 1,949,499 | 838 |
| paragraphs above tables | 2,337,718 | 344,190 |
| tabbed lists | 8,962,994 | 0 |
| 737 markdown files, as they are and with LF, CRLF and CR | 2,948 | 0 |
| the same after a byte order mark | 2,948 | 3 (front matter) |

Every cell that differs is what `main` gives for the same source in a table
where nothing is indented, but in 24 documents with one of the entities and
its characters written out, and in about 840 with the underline above: there
the source is wrong before and after.
The rest that differs follows from it: column widths and link numbers; and
front matter after a mark.

No panic in 31 million documents in two minutes, overflow checks and debug
assertions on. Release, 100 kB to 1 MB, in proportion: rows that start
elsewhere 26 to 297 ms (13 to 170 on `main`, where the cells were raw), one
row of many cells 22 to 287 ms, tables 90 items deep 6 to 116 ms.

**Verified (orchestrator, 2026-12-24):** one branch with its neighbours
(cells-without-leading-pipe, front-matter-after-bom, smoke-test-busy): `xtask
red` passed; full `xtask ci` passed. The acceptance tests are unchanged by the
implementer; the diff was read by the orchestrator. `anchor_literal`'s search
and `code_end` stay: a paragraph above a table with definitions and then an
underline still reaches them.
