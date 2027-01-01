# The view brings its places along in the same way

As a reader of files that change while I read
I want every part of the view to agree on where a line went
so that my line stays where it is.

## Refinement

* The third step of P143; [notes](notes.md), step 3 of A. The view's other five comparisons use `bring_along`.
* **A stop point:** the rest of the design is core 8, in 0.7.

## Acceptance criteria

- [ ] No comparison of its own (`ReAnchor`) is left in pathlamp-tui, by a search of the code in a test.
- [ ] The suite passes with no test of a place edited; random sequences give the same screens as the build before.
- [ ] A reload of a file is compared once and not once for each place, by a test that counts.
- [ ] one-walk-through-the-viewer passes a long run.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core
* **Depends on:** places-follow-a-reload-in-steps
* **Points:** 5. **Model:** opus (the main loop, source mapping); split roles
