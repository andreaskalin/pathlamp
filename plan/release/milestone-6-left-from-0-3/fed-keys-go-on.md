# Keys fed by a script go on where they stopped

As a script author who feeds keys
I want a search among them to leave the viewer to its reader
so that `keys.feed` cannot freeze it.

## Refinement

* Shared design: [requests-never-hold-the-viewer](requests-never-hold-the-viewer.md), section 2.4; D there.
* `keys.feed` can run inside a key, a line or another `keys.feed`: what each has left is kept in a stack.
* **Contract:** what is marked [C] in section 3 on `keys.feed`.

## Acceptance criteria

- [ ] A feed held at Enter lets the reader's keys and other clients in, and then goes on.
- [ ] The same when it is nested in a key and in another feed.
- [ ] When a move ends its search, the keys left are not run, and the answer says 1005 for the last.
- [ ] A fed key and a typed key never make one sequence.
- [ ] Stress before the merge, as in section 4.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (the main loop)
* **Depends on:** arrays-and-lines-go-on
* **Points:** 3. **Model:** opus (the main loop)
