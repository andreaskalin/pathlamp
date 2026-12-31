# One random walk goes through the whole viewer

As a maintainer
I want random keys, commands, reloads, resizes, late jobs and prompts in any order, with the same checks after each step
so that faults that need two features at once are found before a reader or a review finds them.

## Refinement

* **Why:** the random tests of today each hold one feature (clicks, panes, twins of a reload). Reviews find most of their
  faults by walks written for the occasion and thrown away.
* **What holds after every step**, whatever the step was:
  1. the session and the view are on the same place in the text, and the cursor is on the screen where a mode says so;
  2. nothing panics, and the screen has no escape sequence of the document's;
  3. what an action ends is gone: a message of a job that has ended, a chosen link that is not on the screen, a
     selection of a document that is closed;
  4. a frame drawn anew from nothing is the frame shown;
  5. when all jobs have ended, the screen is that of a viewer opened now at this place, as far as the rules say so.
* The steps are chosen by weight, and a failing walk gets shorter by itself (proptest). Time is a clock of the test's.
* A short run in each `ci`, a long one with the weekly stress. **Findings follow P138**: only grave ones go to 0.3.

## Acceptance criteria

- [ ] The five checks, each shown to fail by a fault put in on purpose.
- [ ] The steps cover all three key profiles, panes, prompts, the record view, reloads (of another text too), resizes and
      jobs that end late.
- [ ] A failure prints its steps so that they can be run again as they are.
- [ ] A long run has been made; what it found is filed, and its time is noted here.

## Execution notes

* **Crates:** pathlamp-tui (tests)
* **Depends on:** nothing; better after the 0.3 stories of selections and links
* **Points:** 5. **Model:** opus
