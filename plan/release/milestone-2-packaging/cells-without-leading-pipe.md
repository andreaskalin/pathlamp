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
