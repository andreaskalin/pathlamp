# Code with long lines has its colours soon and holds no key

As a reader of a file with long lines of code
I want its colours without a pause
so that scrolling stays smooth while they come.

## Refinement

* Found on 2026-12-27 by the review and the last mend of tex-colours; older. A chunk of the highlighting job is up to 500
  lines, with no bound in bytes. One fence of LaTeX with 52 lines of 19 kB (just under
  `source.long_line_threshold`) holds a turn of the main loop for 270 to 680 ms and gets no colours at all,
  since its chunk has more tokens than the viewer keeps (`MAX_TOKENS`, 200,000).
* Chunks of formulas end at 4 kB of TeX since then (`TEX_IN_CHUNK` in the core's `highlight.rs`); code can have a
  bound of its own, chosen by measuring. A chunk begins where the highlighter's state is kept
  (`Checkpointed`), so lines cannot be cut; a line is the smallest piece.

## Acceptance criteria

- [ ] Such a fence, and a source file of such lines, have their colours, and no turn is held longer than
      for ordinary code by more than a few ms (a budget test by CPU time).
- [ ] The events and colours of ordinary code are as before.

## Execution notes

* **Crates:** pathlamp-core (`highlight.rs`), perhaps pathlamp-tui (`tokens.rs`).
* **Split roles** (P100). **Points:** 2. **Model:** opus.
