# A program that git leaves behind does not hold the job

As a reader with a filter or a helper of my own in git
I want an answer when git has ended
so that something it started cannot hold my question.

## Refinement

* **Found 2026-12-27** by the tests of git-waits-on-a-pipe; older. When git has ended and a program that it started still has its output
  open, `Running::wait` reads on until that one ends (6 s in a probe with a child that sleeps 6 s). The job has left its loop by then, so a
  cancel does not end it either. Only programs of the reader's own config can do it: a project's are not run.
* User commands (`user.*`) wait in the same way: look at them too.
* **To settle:** once the program has ended, its output is read for some seconds more and then taken as it is, and the group is ended;
  or the cancel alone is mended.

## Acceptance criteria

- [ ] A job whose git has ended can be cancelled while something else has its output open.
- [ ] It ends by itself within some seconds, with what git wrote.
- [ ] A user command that starts a program and leaves it behind on purpose is as before.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core. **Split roles** (P100). After git-waits-on-a-pipe.
* **Points:** 1. **Model:** opus.
