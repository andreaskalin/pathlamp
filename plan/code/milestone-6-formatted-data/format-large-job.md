# A large file is formatted as a job



## Refinement

As a reader opening a large JSON file
I want the viewer to stay responsive while it formats
so that a 50 MB log never freezes the screen.

## Acceptance criteria

* Formatting above a size runs as a job (as the symbol index does);
  the original shows until it is done, then the view switches, keeping
  the reader's place mapped through the source map.
* A budget test (named `*_budget` so the runner runs it alone): the
  turn that starts formatting a large file stays within a frame.

## Execution notes

* **Depends on:** - [ ] Opening a 50 MB one-line JSON file keeps every turn within the
      frame budget (budget test, red first); the view switches when the
      job ends, at the same place.
* **Points:** 3.
* **Split roles:** no.
* **Model:** sonnet.
