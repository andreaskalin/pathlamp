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

- [ ] A key typed with `.` on one line of 1 MB, wrapping off, costs a small part of the
      full list, in time and in memory; also after a sideways scroll to the middle.
- [ ] `v` begins where it does today; the marks on the screen are the same.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). Before 0.2.0, before or after
  keys-never-wait-for-a-search.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
