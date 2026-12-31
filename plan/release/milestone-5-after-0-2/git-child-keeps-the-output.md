# A program that git leaves behind does not hold the job

As a reader with a filter or a helper of my own in git
I want an answer when git has ended
so that something it started cannot hold my question.

## Refinement

* **Found 2026-12-27** by the tests of git-waits-on-a-pipe; older. When git has ended and a program that it started still has its output
  open, `Running::wait` reads on until that one ends (6 s in a probe with a child that sleeps 6 s). The job has left its loop by then, so a
  cancel does not end it either. Only programs of the reader's own config can do it: a project's are not run.
* User commands (`user.*`) wait in the same way: look at them too.
* **Settled 2026-12-27:** both, and for git only. Once git has ended, its output is read for two seconds more and then taken as it is;
  what is left of its group is ended. A cancel in that time ends the job at once. A user command stays as it is: it may leave a
  program behind on purpose, and the documentation says so if it does not yet.
  A program that git left behind and that does not hold the output is not ended, as now. One that has left git's group cannot be ended; the job
  goes on without it all the same.

## Acceptance criteria

- [x] A job whose git has ended can be cancelled while something else has its output open.
- [x] It ends by itself within some seconds, with what git wrote.
- [x] A user command that starts a program and leaves it behind on purpose is as before.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core. **Split roles** (P100). After git-waits-on-a-pipe.
* **Points:** 1. **Model:** opus.

**Verified 2026-12-27:** 1 red commit proven (3 tests), and an opus review: 240 git jobs in one viewer, 50 MB of output, ends and stops within the two seconds. git's exit status is asked for last, so the number
of its group is no other's as long as something may be signalled. When pathlamp ends within the two seconds, a program that ignores the request stays; Windows ends none. On macOS `waitid` with `WNOWAIT` is
new and has only been compiled: the job `macos` tells. Full `ci` of the five joined (dff70d5a): passed, 13,034 tests.

**On a Mac, 2026-12-31:** the job `macos` passed whole in run 52744429193 (12-30).
