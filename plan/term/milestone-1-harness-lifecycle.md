# Milestone 1 — Harness and lifecycle

Goal: the real binary can take over a terminal and give it back
correctly in every circumstance, and there is a harness of our own
that proves it. Capabilities are known from the environment and style
degradation exists, so the first frame codeless ever draws is already
correctly styled and safely restorable. Suspend with Ctrl-Z works;
markless has no suspend at all.

Phase: 1
Depends on: core/milestone-1.

Demo: start codeless in kitty, press Ctrl-Z, run a shell command,
`fg`; the screen is redrawn correctly. Kill it with `kill -TERM`; the
terminal is usable afterwards.

⚠️ Andreas runs the acceptance checklist on the real chain (below).
Automated tests cannot cover it.

## Acceptance on the real chain

Manual acceptance checklist (on kitty → et → zellij → bash):

- [x] Ctrl-Z suspends; `fg` resumes with a correct screen.
- [x] Resizing the kitty window redraws correctly.
- [x] Detaching and reattaching zellij leaves a correct screen.
- [x] Dropping and restoring the network (et reconnect) leaves a
      correct screen and no stray characters.
- [x] After `q`, after `kill -TERM`, and after a forced panic
      (`codeless --debug-panic`), the shell prompt behaves normally:
      echo on, cursor visible, no mouse reporting.

## Design notes (apply to all stories)

* Raw mode clears ISIG, so Ctrl-Z arrives as a key, not a signal.
* Suspend sequence and resume sequence exactly as research section 2:
  pop kitty keyboard flags, disable mouse/paste/focus reporting, show
  the cursor and reset SGR, leave the alternate screen, disable raw
  mode, flush, then stop the process; on resume, enable raw mode,
  re-enter the alternate screen, re-enable modes, re-query the size,
  clear and redraw.
* With a SIGTSTP handler installed, raising SIGTSTP re-enters the
  handler. Use `signal_hook::low_level::emulate_default_handler`, or
  stop the process group with SIGSTOP as Helix does.
* SIGCONT can arrive without our own suspend. Resume must be
  idempotent.
* When codeless is the direct command of a multiplexer pane there is
  no shell to return to. Detect it (session leader, or parent is not a
  job-control shell) and refuse with a message. This detection is
  inferred in the research, not verified; verifying it is part of the
  story.
* Every resize is a full redraw. There is a manual redraw command.
* Determinism rules for the harness as research section 9: fixed
  size, explicit environment, wait for a screen predicate and never
  sleep.
* In this milestone `Caps` is filled from the environment and
  overrides only. Queries come in milestone 2.
* Degradation happens once, where a theme style meets `Caps`: RGB →
  nearest of 256 → nearest of 16 → mono; undercurl → underline;
  strikethrough → `~text~`. In this milestone the `Caps` it degrades
  against comes only from the environment and overrides; milestone
  2's query results only ever change the `Caps` it is given, never
  the degradation function itself.

## Stories

* [x] [Pseudo-terminal test harness](milestone-1-harness-lifecycle/pty-harness.md) — 8 pts
* [x] [Entering and leaving the terminal](milestone-1-harness-lifecycle/lifecycle.md) — 3 pts
* [x] [Capabilities from the environment](milestone-1-harness-lifecycle/env-caps.md) — 3 pts
* [x] [Style degradation](milestone-1-harness-lifecycle/degrade.md) — 5 pts
* [x] [Suspend and resume](milestone-1-harness-lifecycle/suspend.md) — 5 pts
* [x] [Resize and redraw](milestone-1-harness-lifecycle/resize-and-redraw.md) — 3 pts
* [x] [Keys from the terminal when input is a pipe](milestone-1-harness-lifecycle/tty-input.md) — 3 pts

Total: 30 pts
