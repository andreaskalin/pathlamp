# The first sideways scroll of a very long line stays within the budget

As a reader with a one-line file of several megabytes open, wrapped
I want the first scroll sideways to take no longer than a frame
so that the screen does not freeze on that key.

## Refinement

* **Found 2026-12-15** adjusting chopped-turn-cost (measured in a copy
  of the workspace, quiet, 100 by 30): the first `view.hscroll` of a
  wrapped view of a 16 MiB line that is not ASCII takes 8.4-8.6 s in a
  debug build and 0.9-1.0 s in release; with chopped-turn-cost's steps
  about 5.4 s / 0.6 s. The bound of `long_line_budget.rs` is 2 s debug,
  400 ms release.
* **Why:** `max_hscroll` (`crates/pathlamp-tui/src/view.rs`) measures
  every piece of the document (1 025 pieces) to find the widest line,
  the limit of a sideways scroll. long-line-layout-cost recorded this
  as a known limit (`G` and `view.hscroll` measure every piece). An
  ASCII piece is measured from its bytes, so the ASCII line is cheap.
* **Smaller, within the budget:** painting chopped rows while scrolled
  sideways draws each whole 16 KiB row, about 100 ms debug / 10 ms
  release a frame.

## Open question (for Andreas)

1. **How far a sideways scroll may go, while the widest line is not
   known yet.** Background: the scroll stops at the widest line's end,
   and knowing that width on a 16 MiB line that is not ASCII means
   measuring every grapheme of it. The ways out: (a) count that width
   much more cheaply but exactly; (b) accept an upper bound (the byte
   length of the longest piece), so the view can scroll into blank
   space past the end of the widest line; (c) measure it as a
   background job, letting the scroll go as far as is measured so far,
   then further when the job ends. *Recommended default:* (a) if the
   adjustment finds a count that fits the budget, otherwise (c), which
   follows the hard rule that long work is a job and shows nothing
   wrong.

   **Decided 2026-12-15 (P99):** (a), Andreas. If no exact count fits
   the budget, report up before taking (b) or (c).

## Acceptance criteria

- [ ] The first `view.hscroll` of a wrapped view of a 16 MiB line,
      ASCII and not, is a timed turn in `long_line_budget.rs`, within
      its bound.

## Execution notes

* **Depends on:** chopped-turn-cost; question 1 (decided, P99).
* **Adjust before dispatch** (a strong model, against the code).
* **Crates:** pathlamp-tui, maybe pathlamp-layout.
* **Points:** 5 (estimate before adjustment).
* **Model:** opus.
