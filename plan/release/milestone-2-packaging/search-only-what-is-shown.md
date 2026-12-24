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

## Settled by the orchestrator (2026-12-24)

* The contract row of `search.matches` is changed: `index`, true by default, so a
  script gets what it got. With `index=false` a match has no `index`, and only the
  matches in `range` are looked for.
* The core keeps the query of the last accepted search and of the one in progress,
  where they began and the match they are at; not a list. The full list is made
  when a script asks for `search.matches` without `index=false`, and may be kept
  until the text, the query or the document changes.
* What is highlighted stays as it is: after `search.clear` nothing, after
  `search.next` again, after an abort the last accepted search's.
* `search.start`, `search.update` and `search.next` answer as today: the first match
  and `wrapped`.
* Uses `Matcher::first`, `step` and `overlapping` (search-matching-linear); the flag
  to stop always says to go on in this story.

## Test writer's notes

* Red: `search_matches_index`, `search_shown_cost`, `search_shown_memory`
  (pathlamp-core), `search_shown_key_cost` (pathlamp-tui). `index` is accepted
  and does nothing: the implementer drops its `allow(dead_code)`.
* Guards: `search_shown_model` (against a model with the full list),
  `search_shown_marks` (the screen; a second viewer is asked for the list),
  `search_shown_column`.
* Debug build, today: `.` on 2 MB, 1.0 s a key or a step, as the full list; the
  long line 0.7 s, as the full list; 125 MB allocated at most and 50 MB kept on
  1 MB; a key in the viewer 1.0 s, and 3 ms without a match.
* Not tested: that the matches of the rows are kept and not looked for again;
  the frame in a release build; rows that are one very long line not wrapped;
  a step backward in one long line, which reads from its start.

**Settled after the tests:** the unit tests in `session.rs` and `open.rs` that read
the internal list change with the shape; the implementer changes them, and says
which. A long line with wrapping off asks for the marks of what the window holds, not
of the whole line, if that is simple; else it is said and left to
keys-never-wait-for-a-search.
