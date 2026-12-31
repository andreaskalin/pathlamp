# One table says what each action ends

As a reader
I want a selection, a chosen link and a message to go when I have moved on
so that enter and `y` never act on something I have left behind.

## Refinement

* **Why:** "walking: N files", the chosen link and the selection after a click were each set in one place and never taken
  back in another. Each command must remember to do it.
* `crates/pathlamp-tui/src/ends.rs` says so for a click and the selection. It grows to all that is set for a while (the
  selection, the chosen link, the messages of the status line, the highlights of a search) and all that a reader does.
* **A new action or a new thing that is set does not compile until the table has an answer for it.**
* The rules are those decided already (P130 to P134). Where none is written, today's behaviour is kept and listed here.

## Acceptance criteria

- [ ] The table answers for each action and each thing that is set; the places that ended them on their own are gone.
- [ ] A message says whose it is, and goes with it.
- [ ] No behaviour changes but what is listed here.

## Execution notes

* **Crates:** pathlamp-tui
* **Depends on:** the 0.3 stories wheel-leaves-a-selection, moving-on-ends-the-choice-of-a-link, typed-command-keeps-its-message
* **Points:** 5. **Model:** opus (cross-cutting)
