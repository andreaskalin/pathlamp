# Web server as a client

As a user on a remote machine
I want to start a web server that attaches to my codeless session
so that I can reach it from a browser without the core ever opening a
network port itself.

## Refinement

* Adds the `codeless-web` binary and crate: `codeless-web [--socket P
  | --session S] [--bind ADDR] [--port N]`, using the same session
  discovery order `codeless ctl` already uses
  (`docs/command-api.md`, "Discovery"): `--socket`, then `--session`,
  then `$CODELESS_SOCKET`, then the only running session.
* `codeless-web` connects to the session's control socket as an
  ordinary client, the same wire protocol any script uses
  (JSON-RPC 2.0, newline-delimited, over the Unix socket). It adds no
  new command to the dispatcher; it is a consumer of existing
  commands (`doc.open`, `doc.text`, `nav.*`), the same way `codeless
  ctl` is.
* An HTTP server (this story's scope is the server skeleton and one
  end-to-end route, not full rendering): a route that, given a path,
  calls `doc.open` and `doc.text` over the socket connection and
  returns the raw text as the HTTP response body. Full HTML rendering
  with classed spans is the `html-rendering` story.
* No token or cookie handling yet — that is the whole scope of the
  `web-security` story, which lands before this one is usable outside
  a trusted machine. This story's server only has to work; it is not
  yet safe to point at an untrusted network.
* If no session matches, or the socket is unreachable, `codeless-web`
  exits with a clear message and a non-zero status, mirroring
  `codeless ctl`'s exit status 3 ("no session, or cannot connect").
* Binds `127.0.0.1` by default; a non-loopback `--bind` is accepted at
  the argument-parsing level in this story (the refusal without TLS
  is the `web-security` story's job).

## Acceptance criteria

- [ ] `codeless-web --session <fixture-session>` started against a
      running headless session connects successfully and serves HTTP
      on the default loopback address and an ephemeral port it
      prints.
- [ ] A request to the document route for a known fixture file
      returns that file's text content, proving the round trip
      through the socket to `doc.open`/`doc.text` and back.
- [ ] `codeless-web --session <name that does not exist>` exits
      non-zero with a message naming the sessions that are running,
      mirroring `codeless ctl`'s behaviour for the same case.
- [ ] `codeless-web` with no session running and no `--socket` given
      exits with status 3.
- [ ] The server does not register any new command in the core's
      dispatcher: `codeless run rpc.discover` before and after
      building `codeless-web` lists an unchanged set of commands.

## Execution notes

* **Crates:** codeless-web, codeless-rpc.
* **Commands:** none (consumes existing commands only).
* **Depends on:** none.
* **Model:** sonnet.
