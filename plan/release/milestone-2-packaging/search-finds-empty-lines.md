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
* **Settled by the orchestrator, 2026-12-25**, after trying vim 9.1 and `less` 668:
  * The match is the place where the empty line starts: `start` and `end` are equal.
    vim draws one cell reversed there, and `n` goes to the next empty line; so do we.
    A row that shows an empty line of the source gets one marked cell, in its first
    text column.
  * An empty line is one with nothing before its LF, CRLF or lone CR. What follows the
    last line end of a text is not a line, and an empty text has none. The place
    between a CR and its LF is never a match.
  * Every pattern that can match no character finds the empty lines, `x*` too; on a
    line with text such a match is dropped, as today.
  * A blank line that has no row of its own (markdown draws its own space between
    blocks) is a match all the same: it is counted, and the cursor goes where it goes
    today for a match in source that is not drawn.
  * A match of no character belongs to a range of bytes that holds the line's end, or
    that is the empty place itself (`search.matches`, `overlapping`).
  * Plain search, and an empty pattern, find what they do today.

## Acceptance criteria

- [ ] `^$` and `^\s*$` go to empty lines, with `n`, `N`, a count and wrapping, with
      LF and CRLF, and the reader sees where the cursor is.
- [ ] `text.search`, `search.filter_lines` and the tree search give those lines; the
      descriptions say so.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-core, pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
