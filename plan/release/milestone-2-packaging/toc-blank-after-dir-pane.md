# The table of contents of a JSON file is not left blank

As a reader of a JSON file
I want its table of contents to fill in
so that I do not have to close and open it.

## Refinement

* **Found 2026-12-20** by pane-close-place and its review; older: with the
  table of contents opened, 30 ms, and the directory pane then opened and
  closed, it stays blank in 59 of 400 runs on `main`. With no pause, or no
  directory pane, in none.
* Likely, not shown: the outline job ends while the listing is the current
  document, and its result is lost.
* Beside it: `pane.open` and `pane.close` of the directory pane in one
  request leave the session in the directory, so that `j` then moves in a
  listing that is not shown. Reproduced on `main`.

## Acceptance criteria

- [ ] The outline job's end is taken whichever document is current then;
      shown without waiting on a clock.
- [ ] `pane.open` and `pane.close` in one request leave the session and the
      view as they were.

## Execution notes

* **Crates:** pathlamp-tui, maybe pathlamp-core. **Split roles** (P100).
  After pane-close-place.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
