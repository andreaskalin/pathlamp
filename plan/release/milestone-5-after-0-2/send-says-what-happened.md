# Pairing and sending say what happened

As a reader who sends code to an agent
I want the viewer to say that a pane was paired, or why a send was refused
so that I know whether the text arrived.

## Refinement

* **Found 2026-12-26** preparing ext 3's demo, and seen by Andreas in it; 0.2.0 has it.
  * A pairing that succeeded is told as "user.send_pane: ended by a signal".
  * A refused pairing (`pane=terminal_99`) and a send to a closed pane say nothing in the viewer.
    Nothing is pasted, and `ctl --wait` gives the right error (1004 `send.pane_gone`).
* **Cause:** `message` in `crates/pathlamp-tui/src/user_output.rs` takes a result without `exit`
  for a signal, and a pairing's result has no `exit` (a signal's is `null`). Of the errors it tells
  only `user.timeout` and `user.program_missing`; every other one is dropped.
* **Settled by the orchestrator, 2026-12-26:** a send that succeeds is told too, with where it went
  ("sent to terminal_12 (claude)"): the job's result gets a `status`, which the viewer shows for any
  user command. So for all four tools; the command in brackets where it is known (zellij and tmux).
  Every refusal of a kind `send.*` is told, `send.panes_unreadable` too, and the list of panes is no
  signal either (`user.send_panes`: found by the tests).

## Acceptance criteria

- [ ] A pairing that succeeds is told with the pane's id and command, never as a signal.
- [ ] A refused pairing and a refused send show the error's message: `send.pane_gone`,
      `send.pane_changed`, `send.own_pane`.
- [ ] A send that succeeds is told with the pane it went to.
- [ ] A program ended by a signal is still told as one.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer and implementer).
