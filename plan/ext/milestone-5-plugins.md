# Milestone 5 — Plugins

Goal: long-lived extensions in any language, registering commands over
the socket. Where a user command is a one-shot external program,
a plugin is a client that stays connected and offers commands for as
long as it is running.

Phase: 10
Depends on: ext/milestone-1, core/milestone-2

Demo: a Python program of about thirty lines connects, registers
`user.toc_stats`, and answers when the command is run from the prompt:

```
$ python3 scripts/plugins/toc-stats.py &
$ pathlamp ctl user.toc_stats
```

## Design notes (apply to all stories)

* A client registers commands with `session.register` and receives
  invocations as requests on its own connection. When the client
  disconnects, its commands are unregistered.
* The commands `session.register` and `session.unregister` are added
  to the catalogue by this milestone.
* Registered commands are in the `user` namespace and appear in
  `rpc.discover`.
* An invocation of a client command is a job, with a timeout.
* Client bindings for Python and TypeScript are generated from
  `rpc.discover`. The owner has used TypeScript as a script language in
  other projects (`prompt.md`).

## Stories

* [ ] [Commands registered by clients](milestone-5-plugins/client-commands.md) — 8 pts
* [ ] [Starting plugins](milestone-5-plugins/plugin-autostart.md) — 3 pts
* [ ] [Example plugins and generated bindings](milestone-5-plugins/example-plugins.md) — 5 pts

Total: 16 pts
