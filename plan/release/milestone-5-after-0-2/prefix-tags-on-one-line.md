# Many names on one long line are looked for once

As a reader of a project with a strange `tags` file
I want a search for the beginning of a name to be answered at once
so that no `tags` file can hold the viewer.

## Refinement

* **Found 2026-12-27** by the tests of tags-that-name-one-place; older. `sym.search` with `match=prefix` goes through the line of
  a tag once for each name, up to 200 times: that story mends many tags of one name, not many names. From reading the code; not measured.
* **Settled 2026-12-27:** a line is gone through once for all the names that are looked for on it, in the order of the hints. No limit on
  the bytes: an answer that depends on how long a line is could not be explained. Hints with many columns on one line are of the same kind, but no provider we ship gives columns.
* **Measured 2026-12-27** (the tests, debug, 200 names on 2 MiB): 63 to 930 ms, one name 5 to 23 ms, so 13 to 100 times. A throwaway pass
  over the line for all names took 11 to 29 ms, on the lines with a letter that is not ASCII up to 3.6 times one name: the first
  bound was 3 and is 5.

## Acceptance criteria

- [x] 200 names on one line of 2 MiB are answered in at most 5 times the time of one name, and at most 5 times that of the same
      question for an exact name (so that one name does not become slow for it), with the same candidates as before.

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100). After tags-that-name-one-place.
* **Points:** 1. **Model:** opus.

**Verified 2026-12-27:** 1 red commit proven (6 tests). 200 names on a line of 2 MiB: 68 to 950 ms before, now 8 to 26 (debug build), at most 2.4 times one name; one pass for all names (`places_alone` in pathlamp-text). Full `ci` of the five joined (10daff0e): passed, 12,811 tests.
