# The end of a long line that is not ASCII is reached quickly

As a reader of a file with one very long line
I want the end of it as fast in any language as in English
so that `end`, `G` and a reload there do not stop the viewer.

## Refinement

* **Found 2026-12-19** by goto-bottom-long-last-line. `heights_pieces`
  (`crates/pathlamp-layout/src/pieces.rs`) counts the rows of printable
  ASCII, but lays out every other wrapped piece to measure it.
* A line of 16 MiB that is not ASCII, release build, rough figures: `end`
  2.7 s (3.1 before that story), `G` 1.5 to 2.9 s, a reload with the cursor
  at the end 2.9 s (0.08 s before that story, when the cursor was at the
  line's start; 1.6 s after `G`). ASCII: 12 ms.

## Acceptance criteria

- [ ] `end`, `G` and a reload at the end of such a line stay within the
      bounds of `long_line_budget.rs`, debug and release, in budget tests.
- [ ] The measured heights equal the laid out ones (property test over
      wide characters, combining marks and tabs).

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
