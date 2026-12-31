# A binding with a condition

As a reader who writes my own profile
I want a binding that holds only under a condition I name
so that a key can mean different things without code for it.

## Refinement

* Step D of P135, after the study's yes. Today the contexts (`link`, `select`, `cursor`, …) are the conditions, and code decides when
  each is in effect (`wanted` in `crates/pathlamp-tui/src/selection.rs`).
* A fixed set of named facts, joined with "and" and "not"; no variables and no expressions.
* Points are a guess until the study is done.

## Acceptance criteria

- [ ] The facts are documented, and each can be asked for by a command.
- [ ] The shipped contexts can be written with them, and a test holds the two equal over random walks.
- [ ] A key press costs no measurable time more than today.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui, pathlamp-core.
* **Depends on:** behaviour-study.
* **Model:** opus (a contract change).
* **Points:** 8, an estimate of 2026-12-30, before the adjustment against the code.
