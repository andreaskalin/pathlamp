# Filter and foreground modes

As a script author
I want filter and foreground modes for my declared commands
so that a quick transform can hold the UI briefly, and an interactive
program like an editor can take the terminal over cleanly.

## Refinement

* `filter`: the external process still runs on a worker thread, exactly
  like any job (`docs/architecture.md`, Process model: "no command may
  block the main loop for longer than a frame"). "The UI waits, up to
  timeout" (`docs/command-api.md`) means the *calling context* — the
  key binding, the prompt, or the `codeless ctl`/`codeless run` call —
  does not proceed until the job finishes or the timeout elapses, while
  the main loop keeps rendering and accepting other input. This
  reconciles the two descriptions and is this story's central design
  decision.
* A `filter` command that exceeds its `timeout` is killed (its whole
  process group, so it cannot leave orphans) and the invocation fails
  with error 1005, per the milestone's design note. The UI is never
  left waiting past the configured timeout, however long the process
  actually runs.
* `foreground`: codeless calls the terminal track's single restore
  routine (`docs/architecture.md`, Terminal: "one restore routine
  serves quit, panic, SIGTERM, SIGHUP and suspend") to leave the
  alternate screen and restore terminal modes, runs the program with
  inherited stdio, waits for it to exit, then re-enters and issues a
  full redraw. This story calls that existing routine; it does not add
  a second one.
* A `foreground` command's own `timeout` still applies as a safety net
  — a hung interactive program is killed and the terminal restored
  after `timeout`, even though the common case is a program the reader
  closes normally.
* Out of scope: signals arriving while a `foreground` child holds the
  terminal (for example the reader suspending the child with its own
  Ctrl-Z). This story assumes the child runs to a normal exit or is
  killed by the timeout.

## Acceptance criteria

- [ ] `codeless ctl user.slow_filter` for a fixture `filter` command
      configured with `timeout = "200ms"` that sleeps 2s returns error
      1005 in well under 2s of wall time.
- [ ] A `filter` command that finishes inside its timeout returns its
      result normally, and the main loop is shown to keep processing a
      concurrent event during the wait (the job/main-loop separation is
      exercised directly, not just timed).
- [ ] A `foreground` command's process receives the terminal's real
      stdio (a fixture program that echoes what it reads from stdin
      proves this), and codeless issues a full redraw after it exits.
- [ ] A `foreground` command that exceeds its timeout is killed and the
      terminal is left in a normal, restored state (no leftover
      alternate-screen or raw-mode state), checked at the PTY-harness
      level.

## Execution notes

* **Crates:** codeless-ext, codeless-term, codeless-core.
* **Commands:** none new (extends the mode handling of `user.*`
  commands already registered by `user-commands`).
* **Depends on:** user-commands.
* **Model:** opus.
