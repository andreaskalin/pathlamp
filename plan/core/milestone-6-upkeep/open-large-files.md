# A large file opens faster

As a reader of large files
I want the first frame of a 2 MiB file soon after that of a small one
so that size does not hold me up.

## Refinement

From the backlog, as it stood 2026-12-26:

* **Opening a large file is slow.** About 20 ms a MiB in release
  (a 2 MiB markdown file 242 ms before its first frame), measured by
  release 1's startup-budget. The goal stays "a 2 MiB file's first
  frame within three times a 100 KiB file's" (P66 in
  `docs/decisions.md`); this story makes the open cheaper and turns
  that criterion into a passing test.

## Acceptance criteria

- [ ] The first frame of a 2 MiB markdown file comes within three times
      that of a 100 KiB file (P66), and the test of it runs.
- [ ] What took the time is measured before and after, in the story.

## Execution notes

* **Crates:** pathlamp-markdown, pathlamp-core, pathlamp-tui.
* **Depends on:** nothing.
* **Split roles** (P100).
* **Model:** opus.
