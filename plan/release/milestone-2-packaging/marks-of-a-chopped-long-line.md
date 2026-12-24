# The marks of a very long line with wrapping off cost what is on the screen

As a reader of a long line that is not wrapped
I want highlighting to cost what I see
so that a dot does not take half a second and gigabytes.

## Refinement

* **Found 2026-12-24** by search-only-what-is-shown. With wrapping off the visible
  layout line is the whole source line, and the viewer asks for the marks of all of
  it: `.` on one line of 1 MB 0.6 s and 1.9 GB, as before that story.
* Why it was left: `v` begins the column cursor on a match of the line, also one off
  the screen, and reads the marks for that.
* Directions: the range is that of the cells drawn (the layout's position map has it);
  `v` asks for the nearest match of its line by itself.

## Acceptance criteria

- [x] A key typed with `.` on one line of 1 MB, wrapping off, costs a small part of the
      full list, in time and in memory; also after a sideways scroll to the middle.
- [x] `v` begins where it does today; the marks on the screen are the same.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core, pathlamp-search. **Split roles** (P100). Before 0.2.0, before or after
  keys-never-wait-for-a-search.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

**The premise above is not quite right.** A plain file's long line is cut in pieces of
16 KiB, a row each also with wrapping off (P98). The viewer asks for the marks from the
first shown piece to the last: 160 kB on a 12-row screen, 620 kB on a 40-row one. One
source line is one row only in a block that is not cut, such as a code block that does not
wrap, and there the whole line is asked for.

**Red**, in pathlamp-tui, each `.` typed into `/` (debug build, 60 columns, one line of 1 MB):

| Test | Fixture | Today | Allowed |
|---|---|---|---|
| `search_chopped_code_cost` | unwrapped code block: from the start, scrolled to column 30,000 | 4.7 s and 5.0 s more than `~`; full list 1.6 s | full / 4 |
| `search_chopped_key_cost` | plain file, one document row: from the start, row scrolled to its middle (8,192) | 48 and 95 ms more than `~`; full list 1.6 s | full / 100 |
| `search_chopped_memory` | plain file, ten rows, start and middle; code block | 449, 449 and 2,893 MB; full list 2,843 MB | full / 20 |

`~`, which matches nothing, is measured in the same test. The full list is
`search.matches index=false` over the whole document. After the fix the no-match key
allocates under 1 MB, so the memory bound has room.

**Guards:** `search_chopped_marks` (the reversed cells against the full list at any
sideways scroll: tabs, wide characters, pieces, a table with its first column kept, a
chopped code block, markup) and `search_chopped_column` (where `v` begins).

**Where `v` begins today:** on a match that starts on the cursor's source line, not above
the top row's start and among the rows shown: the one the session is at, else the first.
Sideways position does not count, and the view does not scroll to it. From a lower row of
a long line it goes up to such a match on a higher row. Without one, on the first
character of the cursor's row.

**Open, not decided here.** `search.matches` takes one `range`, and the cells drawn on
several pieces are several ranges. A request for each row reads from the start of the
line each time (the core's, for a line-bound pattern), so it grows with the square of the
rows: on ten rows it measured as slow as today in a debug build. No time test asks for a
screen of several pieces; the memory test does, and a request for each row passes it. A
`ranges` parameter (a contract row) or a core that goes on from where it was would be
the cure.

**Not tested:** the time on a plain file with more than one row; a release build; a
sideways scroll past column 65,535, where a row that is not cut is drawn blank today
(the reversed cells of matches are still painted): a bug of its own.

## Settled by the orchestrator after the tests (2026-12-24)

* The premise was partly wrong: a plain file's long line is in pieces of 16 KiB, a row
  each, also with wrapping off. The viewer asks from the first cell of the first row to
  the last of the last; what is drawn are several ranges.
* So the contract row of `search.matches` gets `ranges`, for `index=false` only: in
  order and apart, else 1003 `doc.invalid_range`; with `range` or with an index, 1003.
  One request looks through a line once for all its ranges, never from the start of the
  line for each. Red tests for the command are the implementer's own.
* `v` keeps its rule as pinned: it asks for its own match when it is pressed, not the
  marks of the screen.
* Painting visits the cells shown, not every column of the row.
* The blank row past column 65,535 is a bug of its own: blank-past-column-65535.

## Implementer's notes

* **What is asked for.** After each turn the viewer takes, of each row on the screen,
  the visible columns and the frozen ones, and from the position map the source they
  show (`PositionMap::sources`, new in pathlamp-layout: a stretch of plain text is cut
  at the columns, not gone through). Sorted and joined where they touch, these are the
  `ranges` of `search.matches`. They are made anew each turn, so a scroll, a reload and
  wrapping change them; the core looks again only when query, text or ranges differ.
* **A resize** asked for no marks until the next key. Before, that showed on new rows
  only; with this story it would have on new columns too. It asks now
  (`search_chopped_resize`).
* **One pass.** `Matcher::overlapping_any` takes ranges that share a line together, and
  ends at the first match after the last of them. It does read a line from its start,
  as the rule for what is a match demands: on 40 rows of 16 KiB that is 620 kB.
* **Painting** goes through the columns shown (`DocView::shown_columns`) for the search
  marks, the token colours, the selection and the column cursor alike. Whether a row
  is wider than the screen is found without its whole width, also for the frame of a
  code block, which is as long as its line.
* **`v`** asks the core for one match (`highlight_starting_in`, for command handlers
  only, as `repeat_search` is): the one the session is at, else the first that starts
  on the cursor's line and in the rows shown.
* **Errors:** `ranges` out of order, overlapping, with `range` or with an index are
  1003 `doc.invalid_range`. A range that does not resolve is -32602 `doc.invalid_range`,
  as for `range`. Ranges that touch are allowed; an empty list gives no matches.

One line of 1 MB, a key typed and its frame, before and after:

| | Debug before | Debug after | Release before | Release after |
|---|---|---|---|---|
| `.` more than `~`, plain, one row, start | 49 ms | 0.2 ms | 15 ms | 0.1 ms |
| the same, middle of the row | 55 ms | 7 ms | 16 ms | 0.5 ms |
| `.` more than `~`, code block, start | 5.5 s | 0 to 1 ms | 1.4 s | 0 |
| the same, column 30,000 | 4.9 s | 0 to 16 ms | 1.4 s | 0 |
| `.`, plain, 120 by 40, start | not measured | 315 ms | 666 ms | 21 ms |
| `.`, code block, 120 by 40, start | not measured | 119 ms | 1.8 s | 10 ms |
| `v` after `.`, plain, 120 by 40 | not measured | 35 ms | 643 ms | 6 ms |
| `v` after `.`, code block, 120 by 40 | not measured | 157 ms | 2.0 s | 10 ms |

Memory (`search_chopped_memory`), the same in both builds: ten rows 449 MB before,
1.7 MB after; the code block 2,893 MB and 0.3 MB; the full list is 2,843 MB.

* **The margin of `search_chopped_key_cost`** is the smallest: in the middle of the row
  7 ms where 17 ms are allowed (a debug build), and once, with the machine loaded, 20 ms
  of 27 ms. It is 8,192 matches gone past in an unoptimised regex engine.
* **Left:** the 10 ms and 120 ms of a code block are the frame itself, the same for `~`.

**By the orchestrator (2026-12-24):** wrong `ranges` are all -32602 `doc.invalid_range`, as
a wrong `range` is, and not 1003 as settled above: 1003 is "not permitted". The bound of
`search_chopped_key_cost` is a fiftieth of the full list, not a hundredth; the code
before this story still fails it (48 and 95 ms, allowed 33).

**Review (opus, 2026-12-24),** before the merge: 9,124 random sequences (237,000 steps)
against `main` with its marks taken from the full list. One fault, mended: while the
directory pane was searched, matches of the listing were drawn over the document beside
it; `main` has it for a short file. Three differences where `main` was wrong and this is
right: marks in the first row when it goes on with a wrapped table row, `v` in the
directory pane, and the last cells of a line with the Arabic lam-alef.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 11 of 11 and the review's one.
Full `xtask ci`: 935 groups of tests passed and one failed, a random case of the layout
that is older (narrow-quoted-code-cell; this story only adds a function there, which that
test does not call); the steps after the tests were run by themselves and passed. The
orchestrator read the diff.
