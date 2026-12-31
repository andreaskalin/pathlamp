# A reload of a large markdown file with many formulas does not hold the viewer

As a reader of a large document that is written while I read
I want keys to be answered while it is read again
so that the viewer never seems to hang.

## Refinement

* **Measured 2026-12-28** for many-formulas-stop-nothing; from the backlog 2026-12-31 (P136): 1 MB with
  170,000 formulas took 650 to 1,190 ms on the loop with `view.draw` off, so it is parsing and layout and
  not the drawings.
* **Part of it may be mended already.** Since then large-file-read-again parses a large file beside the main
  loop, and exchange-in-scrolled-markdown (release 5, in 0.3) has a criterion on a reload far down in 10 MB. So this
  story starts by measuring again after both, with that file and with ordinary markdown of 1 to 10 MB. If
  nothing holds the loop for longer than some frames, the figures are noted here and the story is closed.

## Acceptance criteria

- [ ] The figures after exchange-in-scrolled-markdown are noted here.
- [ ] A reload of the file with 170,000 formulas, and of ordinary markdown of 1 to 10 MB, stops the loop for some
      frames at most, at the top and at 90 %.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Depends on:** exchange-in-scrolled-markdown. Split roles if it
  touches the main loop (P129).
* **Points:** 3, an estimate made before the new figures. **Model:** opus (the main loop).
