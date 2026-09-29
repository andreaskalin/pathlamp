# Hooks

As a script author
I want to bind a declared command to an event
so that it runs automatically when that event happens, without polling.

## Refinement

* `[hooks."<event>"]` in configuration, with the same `run`/`mode`/
  `stdin`/`stdout`/`timeout` fields as `[commands.*]`. A hook is an
  anonymous command bound directly to an event name rather than
  registered under `user.*` — it has no callable name of its own,
  matching the contract's "hooks bind user commands to events."
* `<event>` is any event name from `command-api.md`'s Events section
  (`doc.opened`, `doc.reloaded`, `nav.moved`, `search.progressed`,
  `search.finished`, `sel.changed`, `job.finished`, `session.closing`),
  or any event a `user.*` registration later adds. An unknown event
  name at load time is a warning, not a load failure, since a shared
  profile may reference an event a future release adds.
* A hook's `CODELESS_*` environment reflects the state at the moment
  the event fired, not the state when the hook happens to run if that
  differs due to async scheduling.
* Recursion guard: a hook's own actions (for example a `commands`-mode
  hook that issues `nav.goto`) can raise further events; a hook is not
  re-entered by an event it is already running in response to, tracked
  per hook, per event chain. This stops a hook on `nav.moved` that
  itself navigates from re-triggering itself directly.
* Rate limit: a hook is not invoked more than a configurable number of
  times per second (default 20/s) for the same event name. Excess
  events in the same window are dropped for hook purposes, not queued,
  so a hook can never build an unbounded backlog. This is the
  general-purpose safety net; milestone 4's change feed has its own
  purpose-built debouncing on top.
* Out of scope: hooks bound to a `user.*` command's own custom events;
  only the fixed catalogue of session events, plus events any command
  family adds, triggers hooks in this story.

## Acceptance criteria

- [ ] A `[hooks."doc.opened"]` fixture command runs once when
      `doc.open` opens a fixture file, observed via a side effect (a
      `commands`-mode hook calling a distinguishable command).
- [ ] A `[hooks."nav.moved"]` hook whose own action calls `nav.goto`
      (which raises another `nav.moved`) runs exactly once for the
      reader's original move, not recursively.
- [ ] Property test: firing an event name with no configured hook never
      dispatches anything and never errors, for any event name in the
      catalogue.
- [ ] More than the configured rate-limit count of the same event
      within one second causes only the limit's worth of hook
      invocations; the rest are dropped, not queued.
- [ ] An unknown event name in `[hooks."no.such.event"]` loads without
      failing configuration load as a whole, and produces a
      warning-level message.

## Execution notes

* **Crates:** codeless-ext, codeless-command, codeless-core.
* **Commands:** none new (binds existing user-declared commands to
  existing events).
* **Depends on:** output-handling.
* **Model:** sonnet.
