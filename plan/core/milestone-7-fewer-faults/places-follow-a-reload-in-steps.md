# A place follows each reload, one step at a time

As a reader of a file that changes while I search
I want Escape to bring me where I would have been without the prompt
so that several reloads while I type cost me nothing.

## Refinement

* The second of the three steps of P143; the design is in [notes](notes.md), step 2 of A.
* The core keeps the steps of a reload and has one function that brings a place along (`bring_along`); entries of the history have numbers, in pathlamp-nav.
  Its first user is the prompt's origin, which today makes one comparison from the first text to the last.

## Acceptance criteria

- [ ] prompt-over-several-reloads (release 6) is tried: closed with this story, or it is noted there what is left.
- [ ] The rules for finding a text again (`anchor.rs`) are as before, by random sequences beside the build before.
- [ ] An entry of the history is found by its number and not by its content.
- [ ] No turn costs more than before, by the budget tests.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-nav, pathlamp-tui
* **Depends on:** following-the-session-apart, one-walk-through-the-viewer
* **Points:** 5. **Model:** opus (the main loop); split roles
