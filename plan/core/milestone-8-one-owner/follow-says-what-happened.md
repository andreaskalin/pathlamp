# Following the session says first what happened

As a maintainer
I want the view to name what happened before it acts
so that a new case is a row in a table and not one more condition.

## Refinement

* Step 5 of the design in core 7's [notes](../milestone-7-fewer-faults/notes.md): a jump, a reload, a way back, a search, a search given back; then one table acts.

## Acceptance criteria

- [ ] Each case has a name and a row; `reported`, `rows_untold` and `session_line` are gone.
- [ ] The suite passes with no test of a place edited; random sequences give the same screens as the build before.
- [ ] one-walk-through-the-viewer passes a long run.

## Execution notes

* **Crates:** pathlamp-tui
* **Depends on:** view-works-out-its-rows
* **Points:** 8. **Model:** opus (the main loop); split roles
