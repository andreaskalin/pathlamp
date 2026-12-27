# SIGINT and SIGQUIT from outside end pathlamp in order

As a reader who ends a viewer from another terminal
I want my terminal back and nothing left behind
so that it does not matter which signal I used.

## Refinement

* **Found 2026-12-27** by the review of git-waits-on-a-pipe; older. `kill -INT` of the viewer leaves the terminal as it was drawn and a waiting git
  behind; SIGTERM and SIGHUP do not. Ctrl-\ in `run` leaves a git behind as well.
* To look at first: interrupt-gives-the-terminal-back, which may be the same fault for the viewer.
* **To settle:** SIGINT in the viewer as SIGTERM (vim and less take it as "stop what you are doing"); SIGQUIT asks for a core file, so the
  terminal and the gits at most.

## Acceptance criteria

- [ ] After SIGINT from outside the terminal is restored and no git of pathlamp's is left.
- [ ] The exit status is that of the signal.

## Execution notes

* **Crates:** pathlamp-term, pathlamp. **Split roles** (P100).
* **Points:** 1. **Model:** opus.
