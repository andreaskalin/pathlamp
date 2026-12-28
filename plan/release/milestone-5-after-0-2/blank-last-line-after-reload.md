# The view and the session are on one line when the line left is blank now

As a reader whose file changed
I want the cursor I see to be the place that marks and `n` go by
so that they do what I expect.

## Refinement

* **Found 2026-12-24** by the implementer of panes-keep-match, older: when the
  line a place is on is blank in the new text, often the last one, the view shows
  the cursor on another line than the session has. `nav.goto` and `nav.back` to a
  blank last line do the same, and so does a reload.
* **A worse case, 2026-12-26** (the review of mermaid-diagrams, seen on `main` too): the cursor is on
  line 21, and the file is saved with 10 lines, the last one blank. The view goes to line 1, while the
  session says line 10. Without a blank last line the cursor goes to the last line, as it should.
* **Wider than that, 2026-12-28** (the writer of the tests): in markdown and in a table a goto, `nav.back` or a reload to a blank last line leaves the view
  on line 1 while the session names the last line. Text and source files are right: there a blank line has a row.
* **Settled 2026-12-28:** a blank line that has a row has the cursor on it. One without a row (rendered markdown, a table, formatted data) gives the first
  row after it, as now, and when there is none the last row. The session names the line that the view does.

## Acceptance criteria

- [x] After `nav.goto`, `nav.back` and a reload to a blank line, also the last
      one, `session.info` and `view.info` give one line, and the row is shown.
- [x] A file saved shorter than the cursor's line, with a blank last line, leaves the cursor at its end
      in the view too, never at line 1; with and without the cursor mode.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

**Verified 2026-12-28:** every red commit is proven. Two rounds of review with random walks against `main` (1,500 of each of three kinds in the last one): the view and the session
named different lines at a blank line 1,037 times before in the plain walks, 4 times now, forms that `main` has too. The review found three faults of the change, each mended with a test: a second
jump to the same blank line under a CSV header, `v` on the rule under a header, and Escape in a second search, after which the next one skipped a match. Full `ci` at 22f4d3de: passed, 13,462 tests.
Accepted: a line that is not blank and has no row (a link definition, a comment) is as before; so is Escape when the file was reloaded while the search was typed.
A typed line number still goes by the row before: one-row-for-a-blank-line.
