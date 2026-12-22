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

## Test writer's notes (2026-12-22)

* Budget tests in `crates/pathlamp-tui/tests/long_line_budget.rs`, on a 16 MiB
  line with wide characters, combining marks and tabs (same `BUDGET`: 4000 ms
  debug, 400 ms release):
  `a_line_of_16_mib_with_text_that_is_not_ascii_goes_to_its_end_within_the_budget`
  (`view.goto line`), `..._goes_to_the_bottom_within_the_budget`
  (`view.goto bottom`), `..._reloads_at_its_end_within_the_budget` (goes to
  the end unmeasured, then `doc.reload` is timed).
* Measured now, all red: `end` 7884 ms debug / 1493 ms release; `G` 7962 /
  1489 ms; reload at the end 8084 / 1549 ms. (Story figures were 2.7 s, 1.5 to
  2.9 s, 2.9 s in release; this machine gives about 1.5 s.)
* Property in `crates/pathlamp-layout/tests/heights.rs`:
  `a_long_line_that_is_not_ascii_measures_as_laid_out` (wrapped text line of
  wide, combining, tab and ASCII atoms, any width, random piece range,
  `measure_laid_out` vs `heights_pieces`). It passes on current code: it is
  the guard for the speed-up. Its lines are at most a few tens of KiB, so
  they may be a single piece; the implementer may add a smaller-piece case.
