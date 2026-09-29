# The run command line

As a script author
I want `codeless run COMMAND KEY=VALUE...` to run one command in a
fresh, transient core
so that I can query a file from bash without starting a server or
managing a session.

## Refinement

* `codeless run COMMAND [KEY=VALUE...]` builds a transient `Session`
  and `Registry`, parses `COMMAND KEY=VALUE...` with
  `parse_command_string`, dispatches once, prints the result, and
  exits. No socket, no listener, matching the mode table in
  `docs/architecture.md`.
* Flags: `--json JSON` supplies the whole parameter object instead of
  `KEY=VALUE` pairs; `--raw` prints a string result without quotes,
  and an array-of-strings result one per line; `--batch` reads
  JSON-RPC requests from stdin, one per line, printing one response
  per line, so a script avoids paying the process-startup cost per
  command (`docs/research/external-scripting.md`, section 9).
* Exit statuses match `docs/command-api.md`: 0 success, 1 when the
  command returned an error (the error object to stderr as JSON), 2
  on a usage error. Status 3 (no session) does not apply to `run`.
* First commands reachable through this binary: `rpc.ping` (proves
  the wire is alive), `doc.parse` (kind `text` only, per this
  milestone's design notes), and `doc.text` (the text in a given
  `Range`, accepting either `offset` or `line`/`col` bounds).
* `doc.text`'s output passes through `sanitise` before printing, since
  this is the first command whose result can contain raw file bytes.
* Out of scope: `codeless ctl`, sockets, and any command needing a
  session that outlives one process (all milestone 2).

## Acceptance criteria

- [x] `codeless run rpc.ping` exits 0 and prints a JSON result.
- [x] `codeless run doc.parse path=prompt.md` exits 0 and prints a
      document whose `blocks` array has one entry per line of
      `prompt.md`.
- [x] `codeless run doc.text path=prompt.md range='{"start":{"line":1},"end":{"line":2}}' --raw`
      prints the first line of `prompt.md` unquoted.
- [x] `codeless run doc.parse path=does-not-exist.md` exits 1 and
      prints a JSON error with code 1001 on stderr.
- [x] `codeless run nav.back` (unregistered in this milestone) exits
      2, or exits 1 with error `-32601`, consistently with the
      chosen behaviour for unknown methods, verified by a test.
- [x] `printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"rpc.ping","params":{}}' | codeless run --batch`
      prints one response line with `id` 1.
- [x] Running `doc.text` against the milestone-0 hostile fixture never
      emits a raw ESC byte, verified on the raw stdout bytes.

## Execution notes

* **Crates:** codeless, codeless-core.
* **Commands:** rpc.ping, doc.parse, doc.text.
* **Depends on:** command-registry, command-strings, model-types,
  text-store.
* **Model:** sonnet.
