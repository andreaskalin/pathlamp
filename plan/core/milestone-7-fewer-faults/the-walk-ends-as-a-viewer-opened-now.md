# The walk ends as a viewer opened now

As a maintainer
I want the end of each random walk compared with a viewer opened at that place, with jobs that end late
so that a wrong state that no single check sees is found.

## Refinement

* Split from one-walk-through-the-viewer on 2026-12-31, when the milestone was adjusted against the code. What exists, the tables and what was
  settled are under "Adjusted" in that story; this one is part 2 there.

## Acceptance criteria

Those of part 2 under "Split" in [one-walk-through-the-viewer](one-walk-through-the-viewer.md), and what it says for both.

## Execution notes

* **Crates:** pathlamp-tui (tests)
* **Depends on:** one-walk-through-the-viewer; its long run after the 0.3 stories of selections, links and prompts
* **Points:** 5. **Model:** opus
