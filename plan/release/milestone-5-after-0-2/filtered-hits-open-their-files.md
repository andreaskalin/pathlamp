# The entries of a filtered list of hits open their files

As a reader who narrows a list of hits with `&`
I want enter on an entry to open the hit
so that narrowing does not take the links away.

## Refinement

* **Found 2026-12-30** by the implementer of empty-filter-line-shows-the-whole-file, by reading: `search.filter_lines` on a results list it did not make itself (project search, definitions, git status, changes) links each line to that list's id and line, which opens nothing. To be seen in a viewer first.
* That story gave a filter of a filter the links of the list before it. **Settled:** the same for every `results` document: a line keeps the link it had, and a line without one has none.
* An empty `&` there goes back to the list that was filtered, at the line of the entry, not to the hit's file: to look at how the place is known when the link leads elsewhere.

## Acceptance criteria

- [ ] `&` on a list of a project search, then enter on an entry: the file at the hit. The same for `sym.references` and `git.status`.
- [ ] `&` and an empty line after it: the list of the search again, at that entry.
- [ ] `.` and `,` step through what the filtered list shows, or as before; which is right is settled when seen.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. After empty-filter-line-shows-the-whole-file and hit-in-a-path-with-a-hash-sign. One implementer, test-first.
* **Points:** 2. **Model:** sonnet.
