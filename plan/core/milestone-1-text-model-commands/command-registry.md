# Command registry and dispatcher

As an implementer of a later story
I want one `Registry` and `dispatch` function that every command goes
through
so that keys, the prompt, scripts and tests reach identical behaviour
by construction, with no second code path to drift out of sync.

## Refinement

* `Registry` holds, per registered command: name, layer
  (`primitive`/`session`/`view`, per the Layers table in
  `docs/command-api.md`), stability (`stable`/`unstable`/`internal`),
  a description, a parameter JSON Schema, a result JSON Schema, and a
  handler.
* `dispatch(method: &str, params: Value) -> Result<Value, Error>` is
  the single entry point: look up the command, validate `params`
  against its schema, call the handler, return its result or an
  error.
* Error codes and `data.kind` follow `docs/command-api.md` exactly:
  the JSON-RPC standard range for parse/invalid-request, `-32601`
  unknown command, `-32602` invalid parameters, and application codes
  1000-1006. `data.kind` is a stable string; `message` is free text.
* State slots: the registry owns no single global mutable blob.
  Each domain (later: session, view, config) registers its own typed
  state and handlers close over it, so one namespace's state type is
  invisible to another. This milestone registers only stateless
  (layer-1) commands; the slot mechanism is proven here so
  `session-state` (milestone 2) can add a stateful slot without
  changing the registry's shape.
* Synchronous and single-threaded by construction: `dispatch` takes
  `&mut` access to its state slots and returns before the next call
  may start. No internal locking, no async.
* Commands live one file per namespace under
  `codeless-core/src/commands/<namespace>.rs`, per
  `docs/execution-guide.md`; the registry itself, in
  `codeless-command`, knows nothing about specific namespaces.
* Out of scope: the actual `doc.*` handlers. This story proves the
  mechanism with a trivial test command; `run-cli` wires the real
  `doc.*` commands onto this registry.

## Acceptance criteria

- [ ] `dispatch` on an unregistered method returns error code
      `-32601`.
- [ ] `dispatch` on a registered command whose parameters fail its
      schema (a missing required field) returns `-32602` with
      `data.kind` set.
- [ ] `dispatch` on valid parameters calls the handler exactly once
      and returns its result unchanged.
- [ ] A handler returning each application error code (1000-1006) is
      reflected in the returned `Error`'s `code` and `data.kind`.
- [ ] Two commands with distinct state slot types can both be
      dispatched in the same `Registry` without one seeing the
      other's state (two toy state types in a test).
- [ ] Registering two commands under the same name is rejected at
      registration time, not silently overwritten.

## Execution notes

* **Crates:** codeless-command.
* **Commands:** none (the mechanism only; commands are added by
  later stories).
* **Depends on:** none within this milestone.
* **Model:** opus.
