# The prompt looks for the first match and the rows shown

As a reader who types a dot in a large file
I want the viewer to look for what I can see
so that millions of matches cost nothing.

## Refinement

* Shared design: [search-does-not-freeze](search-does-not-freeze.md).

## Acceptance criteria

- [ ] No full list is kept by a search; the memory grows with the rows shown.
- [ ] `n`, `N`, counts, wrapping, `?` and an empty line are unchanged.
- [ ] The matches of the rows are kept for a query, a revision and a range.
- [ ] `search.matches` gets `index`, false for the client: an index means counting
      each match before (a contract row; the orchestrator's).
- [ ] `.` on 10 MB, and `name.*zzz|v` on one line of 1 MB seen from its start, take a
      frame in a release build.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-core, pathlamp-tui. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer). Before 0.2.0; after search-matching-linear.
