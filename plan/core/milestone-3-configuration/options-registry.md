# Options registry

As a script author
I want every configuration option typed, defaulted and queryable
through commands
so that I can read and change settings the same way I do everything
else, without a separate configuration-editing tool.

## Refinement

* An options registry, distinct from the command `Registry` but built
  on the same idea: each option has a name, a default, a description
  and a JSON Schema (via `schemars`, the pattern already used for
  command parameters in milestone 1).
* `config.get name=...` returns one option's effective value;
  `config.set name=... value=...` sets it in-memory for the running
  session (persisting to a file is `config-files`'/`profiles`'
  concern); `config.list` returns every option with its current
  value, default and description.
* `config.toggle name=...` flips a boolean option and returns its new
  value: a generic toggle for any boolean option, in the `config`
  namespace, so callers (a key binding, `sel.yank`, a script) never
  need `view.toggle` or another namespace's own toggle command.
  `-32602` (invalid parameters) if the named option's schema is not
  boolean; error 1001 if the name is unknown, the same as `config.get`.
* Invalid values are rejected with `-32602` (invalid parameters),
  using the option's own schema — the same validation path
  `command-registry`'s `dispatch` already uses for command
  parameters, reused here rather than duplicated.
* This story registers the options its later sibling stories need
  (for example a config-directory option used by `config-files`), but
  does no file I/O itself: only in-memory defaults plus
  `config.get`/`set`/`list`.
* `codeless-config` may depend on `codeless-command`, per the crate
  table, and not on `codeless-core`; `codeless-core` wires the
  options registry's commands in the same way it wires `doc.*`.
* Out of scope: layering. This story is only the built-in-defaults
  layer and the get/set/list mechanism; the remaining layers are the
  next two stories.

## Acceptance criteria

- [x] `config.list` returns every option registered in this
      milestone, each with a non-empty description and a current
      value equal to its default.
- [x] `config.get name=<an-existing-option>` returns the default
      value before any `config.set` call.
- [x] `config.set name=<an-existing-option> value=<new-value>`
      followed by `config.get` on the same name returns the new
      value.
- [x] `config.set` with a schema-invalid value (a string for a
      boolean option) returns `-32602` and leaves the value
      unchanged.
- [x] `config.get name=<unknown-option>` returns error code 1001.
- [x] `codeless run config.list | jq` succeeds and prints valid JSON.
- [x] `config.toggle name=<a-boolean-option>` flips it from its
      current value and returns the new value; a second call flips it
      back, verified through `codeless ctl` or `dispatch` directly.
- [x] `config.toggle name=<a-non-boolean-option>` returns `-32602`.
- [x] `config.toggle name=<unknown-option>` returns error code 1001.

## Execution notes

* **Crates:** codeless-config, codeless-core.
* **Commands:** config.get, config.set, config.list, config.toggle
  (new).
* **Depends on:** core/milestone-2.
* **Model:** sonnet.
