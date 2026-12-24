# `/^$` goes to the empty lines

As a reader used to `less` and vim
I want `/^$` to find empty lines
so that a pattern does what it does there.

## Refinement

* **Found 2026-12-24** by the review of search-takes-a-pattern: matches of no
  character are dropped (`ranges` in `crates/pathlamp-search/src/lib.rs`), so `^$`
  finds nothing and `^\s*$` only lines with blanks. `less` 668 and vim 9.1 go to
  the empty line.
* Settled by the orchestrator: a match of no character counts on an empty line, and
  there only: `/^`, `/$` and `/x*` would else match everywhere.
* To find out: how such a match is highlighted, and what `n` does from it.

## Acceptance criteria

- [ ] `^$` and `^\s*$` go to empty lines, with `n`, `N`, a count and wrapping, with
      LF and CRLF, and the reader sees where the cursor is.
- [ ] `text.search`, `search.filter_lines` and the tree search give those lines; the
      descriptions say so.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-core, pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
