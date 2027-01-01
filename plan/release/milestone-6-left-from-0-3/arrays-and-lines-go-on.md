# An array of requests and the lines of a command go on where they stopped

As a reader with commands and hooks of my own
I want one that searches to leave the viewer to me meanwhile
so that my own scripts cannot freeze it.

## Refinement

* Shared design: [requests-never-hold-the-viewer](requests-never-hold-the-viewer.md), section 2.4; C there.
* They have changed things when they stop, so they go on and are not run again from the start.
* **Contract:** the sentences marked [C] in section 3, without those on `keys.feed`, which come with fed-keys-go-on.

## Acceptance criteria

- [ ] An array held in the middle lets another client's command run between; it is answered once, whole.
- [ ] The lines of a user command and of a hook do the same, `job.cancel` meanwhile included; a hook does not run for its own action.
- [ ] A command that is ended by a move is 1005, and the next in the array or the lines runs.
- [ ] Stress before the merge, as in section 4.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (the main loop)
* **Depends on:** request-waits-beside-the-loop
* **Points:** 5. **Model:** opus (the main loop and the socket)
