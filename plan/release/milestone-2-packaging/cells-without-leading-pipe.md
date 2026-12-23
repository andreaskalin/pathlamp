# Cells of a table without leading pipes have their places

As a reader
I want a table written without outer pipes shown like any other
so that its cells are not raw source.

## Refinement

* **Found 2026-12-23** by the test writer of escaped-pipe-above-table; both
  older and rare.
* A body row indented more than the header: `x | y` / `--|--` /
  `  a *c* | d` shows the first cell as raw source.
* In a quote, a row with no space after `>`: `> h | i` / `> --|--` /
  `>k *l* | *m*` gives the emphasis the source `l* `.

## Acceptance criteria

- [ ] In both, and in lists and footnotes, each cell's spans have their own
      source and the cell is shown rendered.
- [ ] The parser's range properties hold with such rows among their pieces.

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100). After
  escaped-pipe-above-table.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
