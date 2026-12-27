# A page down in a large markdown file takes no longer than a frame

As a reader of a large markdown file
I want `space` to answer at once
so that I can page through it.

## Refinement

* Found on 2026-12-26 by the second review of markdown-as-written; older,
  the same on `main` before it. In a file of 10 MB with very many headings and
  lists one page down took 200 to 240 ms of the main loop's thread in a release
  build; at 1 MB it took 15 to 20 ms.
* The time grows with the file, not with the screen, so something in a turn
  goes over the whole document. Find it first (a profile), then decide.

## Acceptance criteria

- [ ] What grows with the file is named here.
- [ ] A page down, a page up and a line down cost the same at 1 and at 10 MB, by
      a budget test that counts work or compares times measured in turns
      (`docs/execution-guide.md`, "Budgets").

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core.
* **Split roles** (P100). **Points:** 3. **Model:** opus.
