# A search does not hold the viewer, whatever the pattern and the file

As a reader who types a pattern
I want each key answered at once
so that a long line or a dot does not freeze the viewer.

## Refinement

* **Found 2026-12-24** by the review of search-takes-a-pattern, release builds. The
  search runs whole on the main loop at each change of the line and cannot be
  interrupted; the hard rule is a frame.
  * One line of 1 MB: `name.*zzz|v` 33 s, `foo.*bar|baz` 0.3 s: each match of the
    second branch reads to the end of the line for the first (quadratic).
  * A log of 10 MB: `.`, the first key of `.*foo`, 1.7 s and 584 MB: every match
    is kept with its position. `\w+` 1.8 s. `(.{0,300}foo){3}` 7.8 s.
  * Older: the positions of many matches in one long line are quadratic: `/e` on
    1 MB 1.3 to 1.6 s.
* **Before 0.2.0 is published**: `/` takes a pattern from then on.
* Directions: the search as a job that a change of the line cancels (between two
  matches at least), the first match from the cursor shown as soon as it is known;
  or in slices on the main loop. Matches kept as byte offsets, positions made for
  those shown. What `search.update` and `search.accept` answer while the search is
  going on is a contract question (`docs/command-signatures.md`): adjust the story
  against the code first.

## Acceptance criteria

- [ ] With each pattern above, a key typed is on the screen within a frame or two in
      a release build, and Escape works at once.
- [ ] Enter while the search goes on does what the reader expects: to be settled
      in the adjustment.
- [ ] The memory of a search with millions of matches has a bound that is told.
- [ ] Positions in one long line cost what the line does, once.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-core, pathlamp-tui. **Split roles** (P100).
  Threads or scheduling: stress before the merge.
* **Points:** 8. **Model:** opus.
