# Starting plugins

As a script author
I want plugins declared in my configuration started automatically with
the session and stopped with it
so that I don't have to remember to launch them by hand every time.

## Refinement

* Config table `[plugins.<name>]` with a `run` field (and optionally
  `args`), analogous to `[commands.*]` but for a long-lived process
  rather than a one-shot external command; started once, right after
  the session's socket is listening, so `CODELESS_SOCKET`/
  `CODELESS_SESSION` are valid for it from the start.
* Declaration is intentionally minimal: this story does not add
  `mode`/`stdin`/`stdout`/`timeout`, which describe one-shot commands,
  not a long-lived connection. A plugin is expected to call
  `session.register` itself once connected.
* On session shutdown, every autostarted plugin process is sent a
  terminate signal, reusing the same restore/shutdown path that already
  runs on quit, panic, SIGTERM and SIGHUP (`docs/architecture.md`,
  Terminal); its registered commands are removed as an ordinary
  disconnect (client-commands story's behaviour, not a special case).
* A plugin that exits on its own (crash, or finishes its work) is not
  restarted automatically; its commands disappear like any other
  disconnect, and the exit is reported as a status-line message.
* A plugin that fails to start (bad `run` path) is reported once at
  session start and does not block the session from starting.
* Out of scope: supervising or restarting a crashed plugin; future work
  if ever needed.

## Acceptance criteria

- [ ] A configured `[plugins.demo] run = "..."` stub plugin that
      registers `user.demo_ping` on connect has that command available
      in `rpc.discover` immediately after `codeless serve --headless`
      starts, with no manual registration step.
- [ ] Sending SIGTERM to the session in a black-box test causes the
      autostarted plugin process to exit.
- [ ] A plugin declared with a nonexistent `run` path does not prevent
      the session from starting; a status-line-visible message names
      the failing plugin.
- [ ] A plugin that exits mid-session has its registered commands
      removed from `rpc.discover`, the same as any other client
      disconnect, without codeless restarting it.

## Execution notes

* **Crates:** codeless-ext, codeless-core.
* **Commands:** none new (uses session.register from client-commands;
  configuration only).
* **Depends on:** client-commands.
* **Model:** sonnet.
