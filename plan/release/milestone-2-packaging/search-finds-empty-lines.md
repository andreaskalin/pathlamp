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

- [x] `^$` and `^\s*$` go to empty lines, with `n`, `N`, a count and wrapping, with
      LF and CRLF, and the reader sees where the cursor is.
- [x] `text.search`, `search.filter_lines` and the tree search give those lines; the
      descriptions say so.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-core, pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-25)

Red tests: `matches_of_no_character.rs` (pathlamp-search: the list and every
answer against a model that splits lines itself, also in texts of many pieces),
`search_blank_lines.rs` (pathlamp-core: the commands; pathlamp-tui: the screen) and
`search_blank_lines_described.rs` (the descriptions). Guards:
`matches_of_no_character_guards.rs`.

For the implementer:

* The `find_iter` of the `regex` crate gives no empty match where the match before
  it ends. `foo\n|^$` must still find the empty line after `foo`.
* The descriptions of `text.search`, `search.filter_lines` and `search.tree` have to
  hold the words "empty line", and no description "non-empty match".
* `search.filter_lines` loses the link of the last line when that line is empty
  (`results_document`): a test has it.
* The sentence in `docs/user-guide.md` that `^$` finds nothing yet is to be changed.
* `space_at_the_end_of_a_line_stops_there` (`pattern_within_a_line.rs`) pins the old
  answer for `\s*$`: the empty line of its text is now a match too. The
  orchestrator's to change.

## Settled by the orchestrator after the tests (2026-12-25)

* With `word=true` an empty line is not found, as today: there is no word on it.
* A match of no character at the place `p` belongs to the bytes `a..b` when `a <= p < b`, or
  when `a` and `b` are both `p`. So bytes that begin between the CR and the LF do not hold it.
* The rows between blocks of rendered markdown get no mark; an empty line in a code block does.
* The orchestrator changed `space_at_the_end_of_a_line_stops_there`, which pinned the old rule,
  and after the implementation the rule in `the_matches_are_those_of_the_full_list_that_have_to_do_with_a_range`.

## Implementer's notes (2026-12-25)

* `matches` in `pathlamp-search/src/shown.rs` alone decides which matches of no
  character count; `find`, the piecewise functions and the tree search all go through
  it. It runs the engine from place to place itself, because of `foo\n|^$`; that is
  one run for each place, where `find_iter` made two.
* The view asks for the line end of each empty line it shows, and marks the cell where
  the column cursor stands on an empty line (`DocView::empty_line`, `empty_cell`).
* A blank row stands for an empty source line also between blocks of markdown. It is
  told from a real one by the document: the place is in a block that has no blocks in
  it. So the empty lines of an HTML block are marked, as those of a code block are.
* Formatted JSON Lines have a blank row above each line. For an empty line only the
  second of the two rows is marked.
* A `results` document whose last entry is empty ends with a line end, so that the
  entry is a line.
* A match with a character in it, such as `\n`, still marks nothing on an empty row.
* After the review: the position map lists the lines that show source
  (`PositionMap::drawn_above`, `drawn_below`), so that a run of empty lines in a code
  block, however long, is gone over at one step, by the marks and by the cursor. Without
  a search the view asks for no matches (`Session::may_have_matches`).

## Review before the merge (2026-12-25)

An opus review: 257,000 random steps compared with `main` for patterns that need a character,
28,000 sequences by rules of its own for the others, and 56,000 searches of the engine: the same,
and right. Its two findings:

1. **A long run of empty lines in a code block made every key slow**, also without a search
   (10,000 lines: 50 ms, 200,000: 2 s). Corrected, red tests first: about 1 ms whatever the length.
2. **An empty entry in the results of `search.filter_lines` cannot be opened.** Older; a story of
   its own, empty-entry-opens.

**Left as they are:** a file that begins with a byte order mark has no empty first line for `^$`;
a million empty lines are a million results for a script; empty lines at the end of a code block
without its closing fence have no row in rendered markdown, so they are counted and not marked.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed, 12 of 12. Full `xtask ci`: 982 of
982 groups of tests and every step. The orchestrator changed two older tests that pinned the old
rule; the writer's are unchanged.
