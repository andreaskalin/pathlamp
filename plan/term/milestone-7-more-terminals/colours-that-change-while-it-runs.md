# The viewer follows a terminal that changes its colours while it runs

As a reader whose terminal goes from light to dark in the evening
I want the viewer to follow it
so that the text stays readable without starting pathlamp again.

## Refinement

* **Found 2026-12-28** by the review of mathematics; from the backlog 2026-12-31 (P136).
* **Today:** the terminal's colours are asked for at the start and again after `fg`. Until then the
  theme keeps the old background, and a formula the old text colour.
* Terminals can report a change between light and dark (mode 2031,
  `docs/research/terminal-compatibility.md`). To check first: which terminals have it, and what tmux and
  zellij pass on.
* The mode is switched on by pathlamp-term, and off again on every way out: quit, panic, signal and suspend.
* A theme chosen by the reader (`--background`, or the configuration) still wins.

## Acceptance criteria

- [ ] A terminal that reports a change gets the other theme, and formulas in the new text colour, with the
      place, the selection and the search as they were.
- [ ] A terminal without the mode gets what it gets today, and nothing of the exchange lands in the input.
- [ ] The mode is off after quit, a panic, a signal and a suspend.
- [ ] A background the reader has chosen is not changed by a report.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui. Split roles if it touches the main loop (P129).
* **Points:** 2, an estimate made without reading the code. **Model:** sonnet.
