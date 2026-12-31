# An application opened from pathlamp lives on when pathlamp has quit

As a reader who opens a file in another application
I want that application to go on when I quit pathlamp
so that I do not lose what I have not saved in it.

## Refinement

* **Found 2026-12-31** by a review, seen with a stand-in for `xdg-open` in a release build; older, 0.2.2 has it. It loses data, so it
  is in 0.3 (P138).
* **Cause:** `user.open_with` without a rule starts the system's opener with its output on pipes that pathlamp reads
  (`crates/pathlamp-core/src/commands/open_with.rs`, `run_composed`; `Output::Capture` in `start`,
  `commands/user.rs`). Where the opener runs the application in the foreground, as `xdg-open` should do on a desktop it does not
  know (i3 for one; tried here first), the application has those pipes. When pathlamp has ended, the next line it writes
  ends it by SIGPIPE.
* **Settled:** the opener's output goes nowhere, as `docs/configuration.md` says that it is ignored; how it ended is still told. A
  rule with `async` and a user command that is not waited for are looked at in the same way: one that shows its output needs
  the pipe, so what they promise is written down.

## Acceptance criteria

- [ ] A stand-in for the opener that stays, and writes after pathlamp has quit, is not ended by it; seen in a terminal test.
- [ ] That an opener failed is still said.
- [ ] A rule with `async`: the same, or the documentation says what happens to a program that writes after the end.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-platform
* **Depends on:** nothing
* **Points:** 2. **Model:** opus (terminal lifecycle, processes)
