# The view works out its rows from the place

As a reader of files that change while I read
I want my line to stay where it is whatever changes round it
so that I never have to find my place again.

## Refinement

* The first half of one-place-decided: the text area, a reload, a resize, and options that lay out anew. An estimate until
  that story is done.

## Acceptance criteria

- [ ] The view keeps no place beside the one that the design names; the fields it replaces are gone.
- [ ] The suite passes, with no test of a place edited but where the design says that the behaviour changes.
- [ ] one-walk-through-the-viewer passes a long run, and so do random sequences beside the build before.
- [ ] No turn costs more than before, by the budget tests.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core
* **Depends on:** one-place-decided
* **Points:** 8. **Model:** opus (the main loop, source mapping); split roles
