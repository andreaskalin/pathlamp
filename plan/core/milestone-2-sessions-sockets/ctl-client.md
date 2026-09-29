# The ctl client

As a script author
I want `codeless ctl` to find the right running session and exit the
moment its reply arrives
so that scripting codeless from bash is as cheap as calling any other
small command-line tool.

## Refinement

* Discovery order, per `docs/command-api.md`: `--socket PATH`
  explicitly; else `--session NAME` resolved to the standard socket
  path; else `$CODELESS_SOCKET`; else, if exactly one session is
  running, that one; otherwise an error listing the running sessions.
* `--batch` reads JSON-RPC requests from stdin, one per line, writes
  one response per line, and exits once stdin closes — the same
  behaviour `codeless run --batch` has, sent to a running server.
* `--stream` keeps the connection open after the first response,
  printing further notification lines as they arrive; this is the
  one mode that does not exit immediately, used for coprocesses and
  `events.subscribe`.
* `--raw` behaves as in `codeless run`: an unquoted string, or one
  line per element for an array-of-strings result.
* Exit statuses per `docs/command-api.md`: 0 success, 1 command error
  (error to stderr), 2 usage error, 3 no session found or cannot
  connect — the status `run` never needs, since it always has its own
  session.
* The client sends its request(s), reads the matching response(s) by
  `id`, and closes immediately outside `--stream` mode — avoiding the
  roughly 0.5 s per-call cost a generic tool such as `socat` pays
  against a server that keeps the connection open
  (`docs/research/external-scripting.md`, section 9).
* `session.list` is added here, not in `session-state`, since it
  enumerates sessions at the socket-discovery level rather than
  documents within one session; it is what an ambiguous `codeless
  ctl` invocation reports.

## Acceptance criteria

- [ ] `codeless ctl --session t1 rpc.ping` against a running headless
      server exits 0 and returns well within the 0.5 s `socat`
      baseline, verified by timing the call.
- [ ] `CODELESS_SOCKET=<path> codeless ctl rpc.ping`, with no other
      flag, resolves the socket from the environment and succeeds.
- [ ] With no session running, `codeless ctl rpc.ping` exits 3, naming
      the problem as no session found.
- [ ] With two sessions running and no `--session`/`--socket`,
      `codeless ctl rpc.ping` fails, listing both session names.
- [ ] `codeless ctl --session t1 doc.parse path=prompt.md --raw`
      prints one line per array element, matching `run`'s behaviour.
- [ ] A batched `rpc.ping` request piped to `codeless ctl --session t1
      --batch` prints one response line with the matching `id`.
- [ ] `codeless ctl --session t1 session.list` reports exactly the
      running sessions, checked against two headless servers under
      different names.
- [ ] `codeless ctl term.suspend` and `codeless ctl view.redraw` reach
      those commands in a headless session (moved here from
      term/milestone-1 `suspend` and `resize-and-redraw`).

## Execution notes

* **Crates:** codeless-rpc, codeless.
* **Commands:** session.list.
* **Depends on:** socket-server.
* **Model:** sonnet.
