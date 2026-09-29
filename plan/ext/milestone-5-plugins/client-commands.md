# Commands registered by clients

As a script author
I want a long-lived program in any language to register a command over
the socket and answer invocations
so that I can extend codeless without writing Rust or restarting the
session.

## Refinement

* Adds `session.register {name, schema?}` and `session.unregister
  {name}`, already reserved for this milestone in
  `docs/command-api.md`'s initial catalogue (`session`: "with plugins
  (ext 5): `register`, `unregister`"). `name` is a bare `user.*`-shaped
  name (`toc_stats`), registered as `user.toc_stats`.
* A registered command is stored against the connection that
  registered it, in `codeless-core`'s session state. The story
  therefore touches `codeless-core` and `codeless-rpc` as well as
  `codeless-ext`. It must not run in parallel with another story in
  those crates.
* Invoking `user.toc_stats` sends a JSON-RPC request for that method to
  the *registering client's own connection*; the client answers with an
  ordinary response on the same connection, matched by request id — the
  same shape `codeless ctl` already answers requests in, reversed.
* The invocation is a job (`job.status`, `job.wait`): a plugin can be
  slow or unresponsive. It carries a timeout; timing out produces error
  1005, matching ext/milestone-1's filter-and-foreground story.
* When the registering connection closes (exit, crash, or an explicit
  `session.unregister`), every command it registered is removed at
  once; an in-flight invocation at that moment fails with error 1006
  ("no client attached").
* Registered commands appear in `rpc.discover` under `user` like any
  other, and disappear the moment they are unregistered.
* Registering a name that collides with an existing config-declared
  `user.*` command (ext/milestone-1) is rejected; config-declared
  commands are never overridable by a client.
* Security-sensitive under the execution guide's escalation policy: a
  socket client now causes codeless to make outbound requests back to
  it. The socket's only access control is filesystem permissions (0600
  socket, 0700 directory, `docs/command-api.md`, Discovery); this story
  adds no authentication beyond that.

## Acceptance criteria

- [ ] A stub client sending `session.register name="toc_stats"` causes
      `user.toc_stats` to appear in `rpc.discover`'s command list.
- [ ] `codeless ctl user.toc_stats` sends a JSON-RPC request to the
      registering stub's connection and returns its response as the
      result.
- [ ] Closing the stub's connection removes `user.toc_stats` from
      `rpc.discover` with no explicit `session.unregister`.
- [ ] A stub that never answers fails the invocation with error 1005
      once its timeout elapses.
- [ ] Registering a name already declared in `[commands.*]` is
      rejected, and the config-declared command keeps working.

## Execution notes

* **Crates:** codeless-ext, codeless-core, codeless-rpc,
  codeless-command.
* **Commands:** adds session.register, session.unregister.
* **Depends on:** none within this milestone.
* **Model:** opus.
