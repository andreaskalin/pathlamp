# A search accepted while selecting marks the same below a link definition

As a reader who selects from a search
I want the same text marked wherever the paragraph begins
so that I copy what I see marked.

## Refinement

* Found 2026-12-28 by the implementer of screen-full-of-pictures, with 300 cases of `a_definition_right_above_a_formula_changes_nothing_that_is_seen`
  (`pictured_paragraph_twins`), which has 24 in the suite. It is older than that story.
* The steps: `search.start` with the regex `x`, `V`, `search.accept`. In a paragraph that begins with a formula, one viewer marks `x` alone and the other, with `[a]: b` right above the formula, the whole line.
* To find out first: which of the two is right. `V` selects whole lines, so the whole line should be; whether it takes a formula at all; and whether `V` is typed into the search or taken as a key.

* **2026-12-29:** the cause was that a search accepted by a command counted as a jump, which ended the cursor mode. With that mended an older fault is seen: in the cursor mode, a match on a blank line of a table has the cursor on the row below, and opening the search prompt moves the location there, where an abort leaves it.

## Acceptance criteria

- [x] A search given up gives back the location it began at, also when the cursor stands beside the match because the match has no row.
- [x] The steps mark the same with and without a definition above the formula, and the marks are those that `V` gives in ordinary text.
- [x] The property holds with 5,000 cases, and the case found is a test by name.

## Execution notes

* **Crates:** pathlamp-tui; perhaps pathlamp-core.
* **Depends on:** nothing.
* **Commands:** none new.
* **Points:** 1.
* **One implementer**, test-first (P129).
* **Model:** sonnet: a fault with its steps.

## As built

* A search that is accepted, by a key or a command, is known as one by the session (`Session::search_accepted`), so the cursor mode and the selection stay. The whole line is right, as in ordinary text.
* Opening the search prompt leaves the location where it is when the reader has not moved the cursor; a new search then begins at the last match, also a hidden one, as `n` does and as in vim.

**Verified** 2026-12-29 by the orchestrator: the diff read; reviewed by a fresh agent, which found the record view lost by an abort, mended test-first; `red` proven (7947d8c2b, 53c9a05d7, 6de5bb42b); 5,000 cases by the implementer; the shared `ci --affected`, 14,324 passed.
