# The zellij smoke test passes every time

As a developer
I want `crates/pathlamp/tests/mux_smoke.rs`
`zellij_pane_shows_keys_resize_clipboard_and_quit` to fail only when
pathlamp is wrong
so that the `multiplexer-smoke` job is a signal.

## Refinement

* **Failed twice, two ways:** GitHub run 49486903909 (2026-12-15,
  line 93): "timed out waiting for the zellij pane: the document; last
  seen: There is no active session!"; run 49749590908 (2026-12-16,
  line 115): `zellij … action dump-screen` "did not end within 20s".
  It passed in run 49359144239 and the other runs. Both point at the
  zellij session (started detached in the container) not being up, or
  hanging, when the test talks to it, not at pathlamp.
* **First:** reproduce locally in the job's container
  (`cargo xtask ci-container`, the `multiplexer-smoke` job, or the
  test alone in a loop under load, e.g. 30 runs beside a `cargo
  build`). Then make the test wait for the session the way zellij
  documents it is ready (e.g. `zellij list-sessions` shows it, a
  `dump-screen` that answers) with a bounded retry of the dump, and
  print zellij's own log on failure. A pathlamp bug found on the way
  stops the story and is reported.

## Acceptance criteria

- [ ] The test passes 30 runs in a row under load locally (the
      orchestrator), and its failure message includes zellij's log.

## Execution notes

* **Crates:** pathlamp (tests). No behaviour: one agent.
* **Points:** 3. **Model:** sonnet.
