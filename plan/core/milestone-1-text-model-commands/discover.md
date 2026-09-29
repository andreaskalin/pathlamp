# Self-description

As a script author
I want `rpc.discover` to describe every command from the types the
registry already has
so that I can generate a client, or just look up a command's
parameters, without reading Rust source.

## Refinement

* `rpc.discover` returns an OpenRPC document (per
  `docs/command-api.md`'s Self-description section) built from the
  `Registry`: every registered command's name, layer, stability,
  description, parameter schema and result schema, using the
  `schemars`-derived schemas already attached at registration.
* `api_version` is included in the document, ready for semantic
  versioning once the project reaches 1.0; before that, the value
  simply records the current pre-1.0 state and any release may break
  it, per the contract.
* No hand-written JSON Schema anywhere in this story: everything comes
  from the types registered in `command-registry`, since research
  found no actively maintained Rust crate that already generates
  OpenRPC well for a socket transport
  (`docs/research/external-scripting.md`, section 7), which is why
  codeless generates its own from `schemars`.
* A test enforces completeness, not just presence: every command
  registered anywhere in the binary (currently `rpc.ping`, `doc.parse`,
  `doc.text`, and `rpc.discover` itself) has a non-empty description,
  a parameter schema and a result schema in the generated document.
  A command missing any of these fails the test, not just a lint.
* `rpc.discover` is itself dispatched through the same `dispatch`
  function as any other command, and is reachable via `codeless run
  rpc.discover`, so there is no special-cased introspection path.
* Out of scope: generating actual client bindings or human-readable
  documentation from the OpenRPC document; that belongs to whichever
  later story builds the generated command reference mentioned in
  `CLAUDE.md`'s Definition of Done.

## Acceptance criteria

- [x] `codeless run rpc.discover` exits 0 and prints a JSON document
      containing a `methods` array and an `api_version` field.
- [x] The `methods` array contains an entry named `doc.parse` whose
      parameter schema requires a `path` property.
- [x] Every entry in `methods` has a non-empty `description`, a
      `params` schema and a `result` schema, checked by iterating the
      array in a test rather than spot-checking one entry.
- [x] Registering a command with an empty description in a test
      fixture registry causes the discover-completeness test to fail,
      proving the check is live.
- [x] `rpc.discover` itself appears as an entry in its own `methods`
      array.
- [x] `codeless run rpc.discover | jq -r '.methods[].name'` (run as a
      black-box subprocess test) prints `rpc.ping`, `doc.parse`,
      `doc.text` and `rpc.discover`, each on its own line.

## Execution notes

* **Crates:** codeless-command, codeless-core.
* **Commands:** rpc.discover.
* **Depends on:** command-registry, run-cli.
* **Model:** sonnet.
