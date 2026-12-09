# Keys fed from a binding or the prompt act as keys pressed one by one

As someone who binds a key or a declared command to `keys.feed`, or
types it at the `:` prompt
I want its keys read as the keys pressed one by one would be
so that a keyboard macro does what typing it does.

## Refinement

* **Found 2026-12-09** by the review of keys-feed-sequence. That story
  made a `keys.feed` that reaches `Session::dispatch` (a script, `codeless
  ctl`, the socket) read each key in the context the key before it
  left: the front end catches up between the keys (`FrontEnd::between_keys`).
  A `keys.feed` dispatched from inside another command's handler
  through `ctx.dispatch` does not pass there: a key bound to
  `keys.feed keys='…'`, a `[commands.x]` declaration, a hook, and the
  `:` prompt (`prompt.accept`, `crates/codeless-tui/src/prompt.rs`
  around line 511). So `:keys.feed keys='v v G $'` still has the bug
  keys-feed-sequence fixed (all keys read in the starting context).
* **Why it was not fixed there:** only a `&mut Registry` exists in a
  handler, and the tui's catch-up needs the `&mut Session` (key
  contexts, state, `nav.update`); about 40 files of `codeless-tui/src`
  take a `Session`. A route suggested by the agent: a registry-level
  hook with the view sync reworked to take the registry, or the split
  moved into `Registry::dispatch`. Decide the route first, in the
  story's plan; a contract change (`docs/architecture.md`) goes to
  the orchestrator.
* **Split roles:** none. **Points:** 3 (it may grow: stop and split
  past 8). **Model:** opus.

## Acceptance criteria

- [ ] `:keys.feed keys='v v G $'` at the prompt, in the vi profile on
      a three-line file, selects what the four keys typed select.
- [ ] A key bound to `keys.feed keys='v v G $'` does the same.
- [ ] keys-feed-sequence's property test still passes; a variant feeds
      the sequence through a binding.

## Execution notes

* **Crates:** codeless-core (`session.rs`, `runtime.rs`, the registry
  in codeless-command), codeless-tui (`front_end.rs`, the catch-up).
* **Depends on:** keys-feed-sequence merged.
