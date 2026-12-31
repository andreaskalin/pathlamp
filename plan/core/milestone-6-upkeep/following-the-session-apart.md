# Following the session is apart from the view

As a maintainer
I want the part of the view that follows the session in pieces
so that a change there can be read and reviewed.

## Refinement

* Split from split-the-view on 2026-12-31; what is there is under "Adjusted" in that story.

## Acceptance criteria

Those of part 2 in [split-the-view](split-the-view.md).

## Execution notes

* **Crates:** pathlamp-tui
* **Depends on:** one-place-decided (core 7), which says when.
* **Points:** 3. **Model:** opus (cross-cutting); split roles (the main loop's turn).
