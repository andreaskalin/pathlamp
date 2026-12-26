# A program ended on Windows takes what it started with it

As a reader on Windows
I want a command that is cancelled or runs too long to be gone
so that nothing goes on running unseen.

## Refinement

* **Found 2026-12-25** by the implementer of windows-programs-found, by reading; not tried.
* On a Unix a timeout or a cancel ends the program's process group; on Windows only the
  process pathlamp started. For a `.cmd` that is `cmd.exe`, and the program it started
  goes on. `docs/configuration.md` says that everything the program started is ended.
* Windows' means is a job object (`CreateJobObjectW`, ended with `TerminateJobObject`). Not
  "kill on close": a program started without waiting outlives pathlamp, as on a Unix.

## Acceptance criteria

- [ ] On the Windows runner: a `.cmd` that starts a program which writes on; after a timeout,
      and after a cancel, nothing is written any more.
- [ ] A program started without waiting goes on after pathlamp has ended.

## Execution notes

* **Crates:** pathlamp-platform. **Split roles** (P100).
* **Points:** 3. **Model:** opus.
