# `search.matches` has a limit and says so

As a script author
I want to know when a list of matches is not all of them
so that millions of matches do not come as one answer.

## Refinement

* Shared design: [search-does-not-freeze](../milestone-2-packaging/search-does-not-freeze.md).

## Acceptance criteria

- [ ] `limit`, 10,000 by default, and `complete` in the answer (contract rows, the
      orchestrator's); an answer at the limit takes about a frame.

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet. After 0.2.0.
