# What a terminal prints of a question does not move the screen

As a reader in Apple's Terminal
I want the text on the rows where it belongs
so that I can use pathlamp in the terminal my Mac came with.

## Refinement

* **Found 2026-12-25** by Andreas's brother with the published 0.1.0, Apple's Terminal on
  macOS 27.2.1 with a dark background: the bar at the top is gone, all text is a row too
  high, and what is drawn later (links, the cursor's line) is on the row below its text.
  With `--no-query` all is right.
* **Cause, seen on GitHub's Mac** (macOS 15.8.3): Apple's Terminal does not know DECRQM and
  prints the last letter of `CSI ? 2026 $ p`. The batch of questions goes out after the first
  frame, whose last character is in the bottom right corner, so the `p` wraps and the screen
  scrolls by a row. pathlamp does not know, and goes on drawing changes only.
* With a light background it does not show: the reply about the background changes the
  colours, and the whole screen is drawn again. So the first pictures from GitHub's Macs
  were right. The Linux console prints the `p` too, and is not asked for that reason
  (`query::asks`).
* **The questions go out before the first frame, not after it**: the cursor at the top left,
  the batch, then the frame, which begins with a cleared screen. Whatever a terminal prints
  of a question it does not know is erased. Nothing waits for a reply, so the first frame is
  as early as before. No list of terminals by name.

## Acceptance criteria

- [ ] In a terminal that prints the `p` of DECRQM, with a dark background, the screen after
      the first frame is the same as with `--no-query`, and so it is after the cursor has
      moved; the same for one that prints the last letter of every question.
- [ ] The replies are taken as before, and a terminal that answers nothing gets its first
      frame at once.
- [ ] A screenshot from Apple's Terminal with a dark background is right.
- [ ] Andreas's brother sees it right on macOS 27 (a bonus, not a gate).

## Execution notes

* **Crates:** pathlamp-term (`frame.rs`, `query.rs`), pathlamp (tests). **Split roles**
  (P100).
* **Points:** 2. **Model:** opus. Before 0.2.0; built on the tag `v0.1.0`, so that it can be
  a 0.1.1 as well.
