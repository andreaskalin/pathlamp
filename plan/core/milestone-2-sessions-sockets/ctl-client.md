# The ctl client

As a script author
I want `codeless ctl` to find the right running session and exit the
moment its reply arrives
so that scripting codeless from bash is as cheap as calling any other
small command-line tool.

## Refinement

* Discovery order, per `docs/command-api.md`: `--socket PATH`; else
  `--session NAME` resolved to the standard socket path; else
  `$CODELESS_SOCKET`; else, if exactly one session is running, that
  one; otherwise an error listing the running sessions.
* `KEY=VALUE`, `--json`, `--raw` and the output rules are those of
  `codeless run`; the parameter parsing and `raw_text` are shared, not
  copied. The client code in `codeless-rpc` must not pull in the
  terminal stack.
* `--batch` reads JSON-RPC requests from stdin, one per line, writes
  one response per line, and exits once stdin closes.
* `--stream` keeps the connection open after the first response,
  printing notification lines as they arrive; the one mode that does
  not exit immediately.
* Exit statuses per `docs/command-api.md`: 0, 1 (error object to
  stderr), 2 usage, 3 no session found or cannot connect.
* The client sends its request(s), reads the matching response(s) by
  `id`, and closes at once outside `--stream`, avoiding the `socat`
  cost (`docs/research/external-scripting.md`, section 9).
* `session.list` is answered by the client side (`codeless-rpc`),
  which lists the socket directory and probes each socket, not by the
  `Session`, since it enumerates sessions. It is registered in the
  registry for `rpc.discover` (as `events.*` are) and returns 1004
  when dispatched without a socket.
* `--wait` is added by `jobs`.

## Acceptance criteria

- [x] `codeless ctl --session t1 rpc.ping` against a running headless
      server exits 0 and finishes well within 0.5 s, verified by
      timing the call.
- [x] `CODELESS_SOCKET=<path> codeless ctl rpc.ping`, with no other
      flag, succeeds.
- [x] With no session running, `codeless ctl rpc.ping` exits 3, naming
      the problem as no session found.
- [x] With two sessions running and no `--session`/`--socket`,
      `codeless ctl rpc.ping` fails, listing both session names.
- [x] `codeless ctl --session t1 doc.text path=prompt.md --raw` prints
      the same text `codeless run doc.text path=prompt.md --raw`
      prints.
- [x] A batched `rpc.ping` request piped to `codeless ctl --session t1
      --batch` prints one response line with the matching `id`.
- [x] `codeless ctl --session t1 session.list` reports exactly the
      running sessions, checked against two headless servers.
- [x] `session.list` is in `rpc.discover`.
- [x] `codeless ctl --session t1 view.redraw` succeeds in a headless
      session, and `codeless ctl --session t1 term.suspend` returns
      1006 `term.no_terminal` (exit 1): there is no terminal. (Moved
      here from term/milestone-1 `suspend` and `resize-and-redraw`.)

## Execution notes

* **Crates:** codeless-rpc (client, `session.list`), codeless.
* **Commands:** session.list.
* **Depends on:** serve-headless.
* **Model:** sonnet.
