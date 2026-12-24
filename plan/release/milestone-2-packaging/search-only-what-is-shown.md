# The prompt looks for the first match and the rows shown

As a reader who types a dot in a large file
I want the viewer to look for what I can see
so that millions of matches cost nothing.

## Refinement

* Shared design: [search-does-not-freeze](search-does-not-freeze.md).

## Acceptance criteria

- [x] No full list is kept by a search; the memory grows with the rows shown.
- [x] `n`, `N`, counts, wrapping, `?` and an empty line are unchanged.
- [x] The matches of the rows are kept for a query, a revision and a range.
- [x] `search.matches` gets `index`, false for the client: an index means counting
      each match before (a contract row; the orchestrator's).
- [x] `.` on 10 MB takes a frame in a release build. (`name.*zzz|v` on one line of
      1 MB takes 29 to 48 ms: moved to keys-never-wait-for-a-search.)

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

## Implementer's notes

* `Session` keeps the query, the origin and the match it is at. `Open` keeps for an
  accepted search the revision its matches are highlighted in, and in one place the
  matches last asked for, with their query, edition and range. The rows of the
  viewer and the full list of a script share that place: in a viewer the next turn
  drops a full list, without one it stays until the next `search.matches`, or until
  a document is closed or made again.
* `Matcher::for_text` keeps what `find` had: a long paste that cannot match is not
  compiled. `step` and `first_from` over a list are used by tests only now.
* Release build, 120 by 40, a key typed and the frame, before and after. Generated
  log of 10 MB: `.` 500 and 3 ms, `e` 75 and 1.4 ms, `needle` 3.5 and 2.2 ms,
  `name.*zzz|v` 48 and 1.1 ms. One line of 1 MB: `.` 57 and 6 ms, `e` 7 and 1.7 ms,
  `needle` 1 and 0.9 ms, `name.*zzz|v` 5.5 s and 48 ms. `n` is about the same as a
  key, and 1 ms in the last case while the rows stay.
* **`name.*zzz|v` is more than one frame:** 29 ms with a `name` in every 200 bytes, 48 ms
  with more of them. Each match in the rows after a `name` reads to the end of the
  line; a step far into the line reads from its start.
* Peak memory of `.` in the log: 1,096 MB before; after, 172 MB, as before the search.
* **Left:** a long line with wrapping off has its marks asked for whole: `.` on 1 MB
  takes 0.6 s or more in every turn and 1.9 GB, as before; most of it is the marks
  going through JSON. `v` reads the marks of the whole line, also those not on the
  screen, so to cut them is not simple.
* `a_key_on_a_long_line_seen_from_its_start_costs_little_of_the_full_list`
  (`search_shown_cost`) expects 1 match in the bytes 0 to 400; there are 2, at 199
  and 399. It was red for that, before and after. With 2 in a copy it failed on the old
  code by its time, and passes now: 15 ms, the full list 1.4 s.

**By the orchestrator:** one number in `search_shown_cost.rs` was wrong (two matches
are on the screen, not one); with it the old code fails for its time, 1.40 s. The
last criterion holds for `.` (3 ms) and not for `name.*zzz|v` on one line of 1 MB (29
to 48 ms, 5.5 s before): the engine reads to the end of the line for each match, and
the worker of keys-never-wait-for-a-search is the cure. Lines not wrapped:
marks-of-a-chopped-long-line.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 2 of 2, and the full
`xtask ci` passed, on `40d22097`; only plan text was changed after it. The orchestrator
read the diff. The opus review is the daily one, after the merge. The times in a
release build are the implementer's measurements.
