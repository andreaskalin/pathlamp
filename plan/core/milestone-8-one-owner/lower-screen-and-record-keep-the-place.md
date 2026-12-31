# A lower screen and a record under a prompt keep the place

As a reader who changes the size of the window
I want the text to scroll and the cursor to stay on its word
so that I do not lose my place.

## Refinement

* Step 7 of the design in core 7's [notes](../milestone-7-fewer-faults/notes.md): the changes that a reader sees. ⚠️ Andreas says yes to them first; proposed: as vim.
* Closes lower-screen-keeps-cursor and part 1 of prompt-over-a-record (release 6), if they hold.

## Acceptance criteria

- [ ] A cursor that would fall off the bottom stays on its word and the text scrolls; one that the wheel has left off the screen pulls nothing back (P133).
- [ ] Escape in a prompt over the record view gives back the record's line.
- [ ] The two stories of release 6 are closed, or it is noted there what is left.

## Execution notes

* **Crates:** pathlamp-tui
* **Depends on:** every-place-is-that-place
* **Points:** 3. **Model:** opus (source mapping); split roles
