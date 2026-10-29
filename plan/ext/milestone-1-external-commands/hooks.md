# Hooks

As a script author
I want to bind a declared command to an event
so that it runs automatically when that event happens, without polling.

## Refinement

* `[hooks."<event>"]` in configuration, with the same `run`/`mode`/
  `stdin`/`stdout`/`timeout` fields as `[commands.*]`. A hook is an
  anonymous command bound directly to an event name rather than
  registered under `user.*` — it has no callable name of its own,
  matching the contract's "hooks bind user commands to events." One
  hook per event name; across layers the later file's replaces the
  earlier's, as a command of the same name does.
* `<event>` is any event name from `command-api.md`'s Events section
  that the core publishes, or any event a `user.*` registration later
  adds. An unknown event name at load time is a warning, not a load
  failure, since a shared profile may reference an event a future
  release adds.
* A hook's `CODELESS_*` environment reflects the state at the moment
  the event is handled, which is the same main-loop turn the event was
  published in, not the state when the program happens to run.
* Recursion guard: a hook's own actions (for example a `commands`-mode
  hook that issues `doc.open`) can raise further events; a hook is not
  re-entered by an event it is already running in response to, tracked
  per hook, per event chain. This stops a hook on `doc.opened` that
  itself opens a document from re-triggering itself directly, and a
  hook on `job.finished` from re-triggering on its own job.
* Rate limit: a hook is not invoked more than a configurable number of
  times per second (option `hooks.rate_limit`, default 20) for the
  same event name. Excess events in the same window are dropped for
  hook purposes, not queued, so a hook can never build an unbounded
  backlog. This is the general-purpose safety net; milestone 4's
  change feed has its own purpose-built debouncing on top.
* Out of scope: hooks bound to a `user.*` command's own custom events;
  only the fixed catalogue of session events, plus events any command
  family adds, triggers hooks in this story.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * The bus: `codeless_command::Bus` (`crates/codeless-command/src/bus.rs`),
    `subscribe_in_process(pattern)` for a consumer the program drains
    itself (the tui's `reload.rs`, `indexing.rs` and `toc.rs` use it
    after every dispatch). The hook runner is such a consumer: a
    `Hooks` slot in core holding the declarations, the guard and the
    rate limiter, and a `Receiver<Event>` subscribed to `*`, drained
    on the main thread after every dispatch, key and job collection
    (`Session::dispatch`, `feed_key`, `key_timeout`, `collect_jobs`,
    `wait_job` in `crates/codeless-core/src/session.rs`, where
    `sync_watch` already runs after each).
  * The events the core publishes today, found by grep: `doc.opened`
    (`commands/doc.rs`, `commands/dir.rs`), `doc.closed`,
    `doc.reloaded`, `job.finished` and `<namespace>.finished`
    (`jobs/mod.rs::publish_finished`), `<namespace>.progressed`
    (`Worker::progress`, from a worker thread), `doc.finished`,
    `doc.progressed`, `sym.upgraded`, `search.progressed`,
    `search.finished`. **`nav.moved`, `sel.changed` and
    `session.closing` are in the contract's catalogue but nobody
    publishes them** (question 10): the recursion criterion below uses
    `doc.opened`, and a hook on `nav.moved` loads with the "unknown
    event" warning until nav publishes it.
  * Running a declaration: user-commands' `commands/user.rs` exposes
    `run_declaration(ctx, &Declaration)` (the spawn, the context, the
    job); a hook calls it with its own declaration, so a hook is a
    job like a command, with `user.finished` published for it (its
    `command` field names the hook: `hook:doc.opened`).
  * The pure parts in `codeless-ext`: `declare.rs` already parses the
    five fields, so `[hooks."<event>"]` is the same parser on another
    table (the `hooks` reserved table in `codeless_config::file`, as
    user-commands did for `commands`); `crates/codeless-ext/src/hooks.rs`
    (new) holds the event-name check (the catalogue, a list in
    `codeless-ext` with the same names `command-api.md` lists; a name
    not on it is a warning), the rate limiter (a per-hook window
    counter with an injected clock, property-tested) and the guard's
    bookkeeping.
  * Options: `codeless_config::Options::builtin`
    (`crates/codeless-config/src/lib.rs`) is where `hooks.rate_limit`
    is registered (a positive integer, default 20), read by the runner
    when an event is handled, so `config.set` applies at once.
  * Causation for the guard: a hook's `commands` output runs in a
    follow-up on the main thread (output-handling); the runner wraps
    that follow-up, draining its receiver before and after, and tags
    the events that arrived in between as caused by that hook; a job
    the hook spawned is remembered by number, so the `job.finished`
    and `user.finished` of that job (their `data.job`) are caused by
    the hook too. An event caused by hook H does not run H; it may run
    other hooks. Events from worker threads arriving in the window are
    misattributed harmlessly (H skips one it did not cause; nothing
    else changes).
* **What the story got wrong or left open.**
  * The second criterion relied on `nav.moved`, which is not
    published; it now uses `doc.opened` with a hook whose action is a
    `doc.open` of a second file (which publishes `doc.opened` again).
  * "The state at the moment the event fired" is the state when the
    runner drains, in the same turn; the refinement says so.
  * The rate limit's configurability is an option, not a sixth field
    (the milestone allows no field beyond the five; question 11).
  * One hook per event name, a table and not an array, was implicit in
    the contract's example; the refinement now says so and the later
    layer replaces (question 10).
  * A hook on `job.finished` or `user.finished` would re-trigger on
    its own job forever at the rate limit; the guard covers it (the
    job-number rule above) and a criterion checks it.
  * The `codeless-command` crate was listed; nothing changes in it
    (the bus suffices).
* **Files touched:** `crates/codeless-ext/src/hooks.rs` (new),
  `declare.rs` (the hooks table), `crates/codeless-config/src/file.rs`
  (the `hooks` reserved table), `lib.rs` (`hooks.rate_limit`),
  `crates/codeless-core/src/commands/hooks.rs` (new: the `Hooks` slot,
  loading from `ConfigLoad::files`, the runner), `commands/mod.rs`
  (registration), `session.rs` (draining after each dispatch),
  `commands/config.rs` (reload replaces the hooks), tests under
  `crates/codeless-core/tests/` and `crates/codeless/tests/`,
  `docs/configuration.md` (a section "Hooks": the table, the events
  that fire today, the guard, the option).
* **Split roles:** none.
* **Points:** 5 (unchanged).
* **Model:** opus (the bus, causation, the session's dispatch path).

## Acceptance criteria

- [x] A `[hooks."doc.opened"]` fixture command runs once when
      `doc.open` opens a fixture file, observed via a side effect (a
      `commands`-mode hook calling a distinguishable command, say
      `mark.set`), and its `CODELESS_FILE` is the file just opened.
- [x] A `[hooks."doc.opened"]` hook whose own action is `doc.open` of a
      second file (which publishes another `doc.opened`) runs exactly
      once for the reader's original `doc.open`, not recursively; a
      second hook on the same event does run for the hook's own open.
- [x] A `[hooks."job.finished"]` hook runs once for a finished job and
      not again for the hook's own job finishing.
- [x] Property test: handling an event name with no configured hook
      dispatches nothing and never errors, for any event name of the
      catalogue and any random `namespace.verb` name.
- [x] More than `hooks.rate_limit` events of the same name within one
      second (an injected clock, no sleeps) cause only the limit's
      worth of hook invocations; the rest are dropped, not queued;
      `config.set name=hooks.rate_limit value=2` changes the count for
      the next window.
- [x] An unknown event name in `[hooks."no.such.event"]` loads without
      failing configuration load as a whole, and produces a
      configuration issue naming the file and line that reads as a
      warning (the hook is kept, so it fires if the event ever comes).
- [x] A hook declared `mode = "filter"` without `timeout` is an issue
      and is not loaded, as a command would be; `config.reload`
      replaces the hooks with the files' current set.

## Execution notes

* **Crates:** codeless-ext, codeless-config, codeless-core.
* **Commands:** none new (binds declarations to existing events).
* **Depends on:** output-handling (the follow-up the guard wraps),
  context-passing (the environment of a hook).
* **Model:** opus.

## As built (2026-10-29)

* **Where it lives.** Pure: `codeless-ext/src/hooks.rs` (`parse`,
  `HOOKS_TABLE`, `JOB_PREFIX` = `hook:`, `PUBLISHED`, `may_run`,
  `RateLimit`, `Guard`); `declare.rs` is generalised to
  `parse_table(text, &Table { .. })`, with the command messages
  unchanged. `hooks.rate_limit` is a `NonZeroU64`, default 20
  (`codeless_config::DEFAULT_HOOK_RATE_LIMIT`); `[hooks]` is reserved
  like `[keys]`. Core: `commands/hooks.rs`, the `Hooks` slot with an
  injectable clock, `apply` at start after the user commands, `reload`
  after `user::reload`, and `run`, which drains on the main thread
  after `Session::dispatch` (after follow-ups), `feed_key`,
  `key_timeout`, `collect_jobs` and `wait_job`. While no hook is
  declared the slot holds no subscription.
* **The run path is shared.** `commands/user.rs::run_declaration(registry,
  declaration, command, wrap)` runs a user command or a hook; `start`
  and `user_context::prepare` take `&mut Registry` (so `sel.get` and
  `doc.text` go through `Registry::dispatch`, without depth counting:
  harmless). `jobs/mod.rs::namespace` maps a `hook:` job to `user`, so
  a hook's job publishes `user.finished` with `command:
  "hook:doc.opened"`.
* **Causation.** Each pending event carries the hooks that caused it: a
  job's events the causes recorded for the job (by `data.job`, forgotten
  at its `finished`); a hook's job the hook plus its trigger's causes;
  events and jobs during a hook's `commands` follow-up the whole chain.
  A hook never runs for an event it caused, directly or through other
  hooks. Not covered: two hooks bound to each other through events with
  no `job` field from outside a follow-up (not possible today); the
  rate limit bounds it. The rate limit is a fixed one-second window per
  hook, read from the option at each event; excess events are dropped,
  never queued.
* **Criterion 2, as read.** One hook per event makes "a second hook on
  the same event" impossible; the test has the first hook open and close
  a second file, and a `doc.closed` hook runs for that close. Accepted
  by the orchestrator.
* **The event catalogue** is a hard-coded list (`PUBLISHED`) of what is
  published today, and can drift from the publishers: a candidate for a
  test that compares it with the bus's publishers. `nav.moved`,
  `sel.changed` and `session.closing` warn.
* **A hook whose program is missing** is skipped and nothing reports it
  (no new event allowed). Proposed to Andreas on 2026-10-29: record it
  once as a configuration warning.
* **Security review** (orchestrator, with the milestone's notes): a
  hook's `commands` output goes through output-handling's path and
  `Registry::dispatch` exactly as a user command's does; event data
  reaches no argv, environment or stdin; hooks come from the reader's
  configuration layers only; a socket client can trigger the reader's
  hooks but not choose them.
* **Verified by the orchestrator:** red 4 of 4, fmt, clippy, deny; the
  suite green but the six file-watch targets (inotify held by another
  project's codegraph server).
