# Command API

Status: proposed 2026-09-27 (Claude, planning session). A **contract**:
stories implement it, they do not extend it (see `execution-guide.md`).

Evidence is in `research/external-scripting.md`.

## The idea

pathlamp has no embedded scripting language. Everything it can do is a
**named command** with JSON parameters and a JSON result. Four callers
use the same commands through the same dispatcher:

| Caller | How |
|---|---|
| Key bindings and the command prompt | In-process |
| Tests | In-process, and over the socket |
| Scripts in bash, Python, TypeScript, anything | `pathlamp ctl`, `pathlamp run`, or the socket directly |
| Other clients (web, plugins) | The socket |

So a script can do anything a key can, and a feature can be tested
before it has a key.

## Layers

One namespace, one dispatcher, three layers. Lower layers are granular;
higher layers are coarser and closer to what a user does.

| Layer | What | State | Examples |
|---|---|---|---|
| 1. Primitives | Pure queries on files and documents | None | `doc.parse`, `doc.outline`, `doc.links`, `fs.list`, `text.search` |
| 2. Session | Navigation and everything that remembers | Session | `doc.open`, `nav.follow`, `nav.back`, `dir.up`, `search.start`, `mark.set` |
| 3. View | What a client shows | Client | `view.scroll`, `view.goto`, `pane.toggle`, `hints.show`, `prompt.open`, `view.render` |

A layer-2 command is built from layer-1 functions; a layer-3 command
calls layer-2 commands. User commands (see Extension) combine any of
them.

## Naming

- `namespace.verb` or `namespace.verb_noun`, lower case, snake case:
  `nav.back`, `doc.outline`, `search.next`.
- Namespaces: `doc`, `text`, `fs`, `dir`, `nav`, `mark`, `bookmark`,
  `search`,
  `sel`, `clip`, `view`, `pane`, `hints`, `prompt`, `keys`, `config`,
  `events`, `job`, `session`, `term`, `rpc`, `sym`, `user`. Later:
  `lsp`, `git`.
- `user.*` is reserved for commands defined in configuration or
  registered by plugins, and for the commands pathlamp ships there
  (`user.open_editor`, `user.open_with`, `user.changes`,
  `user.follow`, `user.send`, `user.send_pane`, `user.send_panes`,
  `user.send_zellij`,
  `user.send_tmux`, `user.send_kitty`, `user.send_wezterm`), which a
  declaration of the same name replaces.
- Parameters are named, never positional.

## Wire protocol

- **JSON-RPC 2.0**, one JSON object per line (newline-delimited), UTF-8.
- Named parameters. Batch arrays are supported.
  Commands run from one request (a batch, the lines a user command prints,
  the keys of `keys.feed`) behave as the same commands sent one at a time:
  each sees what the one before it left, the view's part included.
  One thing differs in a batch array: nothing is waited for between its
  commands, so `doc.open` of a large file that a job parses is answered at
  once, with `complete` false and `job`. A `job.wait` for a running job is
  1004 in an array on a socket; in `pathlamp run --batch`, which serves
  nobody else, it waits, in an array too.
- Transport: a Unix stream socket. On Windows, a named pipe.
- No TCP listener, ever, in the core.
- **A request line is at most 1 MiB** (1 048 576 bytes, the line
  ending not counted), on the socket and in `pathlamp run --batch`. A
  longer line is answered with `rpc.request_too_large`; the rest of
  the line is discarded without being buffered, and the connection
  stays usable (core 5).

Request and response:

```json
{"jsonrpc":"2.0","id":1,"method":"nav.back","params":{"count":1}}
{"jsonrpc":"2.0","id":1,"result":{"location":{"path":"README.md","pos":{"offset":120,"line":7,"col":1}}}}
```

Error:

```json
{"jsonrpc":"2.0","id":1,"error":{"code":1002,"message":"history is empty","data":{"kind":"nav.no_history"}}}
```

### Error codes

| Code | Meaning |
|---|---|
| -32700 … -32600 | JSON-RPC standard: parse error, invalid request |
| -32601 | Unknown command |
| -32602 | Invalid parameters |
| 1000 | Internal error (a bug) |
| 1001 | Not found: file, document, link, mark |
| 1002 | Nothing to do: empty history, no match, no selection |
| 1003 | Not permitted: outside the root, binary file, read-only |
| 1004 | Unavailable: capability or tool missing |
| 1005 | Cancelled or timed out. A git that gets no further is ended, and its job fails with `git.timeout` |
| 1006 | No client attached (a view command in a session without a client) |
| 1007 | Check failed: a lint or validation found problems; `data` lists them |

`data.kind` is a stable machine-readable string of the form
`namespace.snake_case`, named by the namespace that raises it. `message`
is for humans and may change. Extra fields may sit beside `kind` in
`data` (for example `path`).

The dispatcher's own kinds:

| Kind | Code | When |
|---|---|---|
| `rpc.parse_error` | -32700 | A request line is not JSON |
| `rpc.invalid_request` | -32600 | Not a JSON-RPC 2.0 request object |
| `rpc.request_too_large` | -32600 | A request line longer than 1 MiB; `id` is null |
| `rpc.unknown_method` | -32601 | No command by that name |
| `rpc.invalid_params` | -32602 | Parameters are not an object, or do not fit the command's types |
| `rpc.unknown_param` | -32602 | A parameter the command does not take; `data.keys` lists them |
| `rpc.invalid_result` | 1000 | A handler's result could not be serialised (a bug) |
| `rpc.missing_state` | 1000 | A command's state slot is missing (a bug) |
| `rpc.recursion_limit` | 1000 | Commands dispatching commands nested deeper than 16 |

Unknown parameters are an error, never silently ignored, so a typo
such as `cuont=3` fails loudly.

All JSON pathlamp writes (results, responses, errors, and every line
on the socket, events too) escapes DEL, the C1 controls, the bidi
controls and the tag characters as `\uXXXX`, in addition to what JSON
already escapes, so no output can move a terminal. A `--raw` string is
sanitised.

## Discovery

| What | Where |
|---|---|
| Socket path | `$XDG_RUNTIME_DIR/pathlamp/<session>.sock`; else `$TMPDIR/pathlamp-<uid>/<session>.sock` (macOS); else `/tmp/pathlamp-<uid>/<session>.sock`. Directory mode 0700, socket mode 0600. A server starting takes an advisory lock on `.lock` in that directory (mode 0600, never removed). Each server also holds an exclusive lock on a lock file of its own beside its socket, `<session>.lock` (mode 0600), taken before it binds and held while the socket lives; it moves with `session.rename` and is removed with the socket. A socket whose lock file is held is live, whatever a connect says; one whose lock file is free is stale and replaced. A socket with no lock file (an older pathlamp) is replaced only if it refuses connections. A `<session>.lock` that is not a regular file (a FIFO, a directory) counts as no lock file and is never waited on. On a filesystem without `flock` nothing is locked, and a socket is live exactly when it accepts connections. `session.list` lists `.sock` files only. A path too long for a socket address is an error, never truncated. On Windows the transport is a named pipe, `\\.\pipe\pathlamp-<USERNAME>\<session>.sock` (the runtime directory is the prefix `\\.\pipe\pathlamp-<USERNAME>`, which is never created): its access list grants the owner alone, remote clients are refused, and its first instance is created exclusively, so a name already served, or created first by another process, is in use. There are no lock files; `session.list` lists the pipes under the prefix; `session.rename` creates the new name's pipe first (exclusively, with the same access list), then closes the old name's waiting instance, so the old name is no longer served; connected clients stay connected, and a name already served is in use, leaving the old name. |
| Session name | `--session NAME`, else a name made from the project folder (`NAME`, `NAME-2`, …), else the process id |
| For child processes | `PATHLAMP_SOCKET` and `PATHLAMP_SESSION` are exported to every program pathlamp starts |
| For `pathlamp ctl` | `--socket`, then `--session`, then `$PATHLAMP_SOCKET`, then the only running session; otherwise an error listing the sessions |
| Over ssh | `ssh host pathlamp ctl …`, or OpenSSH socket forwarding |

## Self-description

- `rpc.discover` returns an OpenRPC document generated from the Rust
  types: every command, its parameter schema, result schema, layer and
  stability.
- `api_version` is in that document. It follows semantic versioning
  from 1.0; before that, any release may break.
- Each command has a stability: `stable`, `unstable` or `internal`.
- The command reference is `docs/commands.md` and the key sheet is
  `docs/keys.md`. Both are generated by `cargo xtask docs` from
  `rpc.discover` and `keys.effective`, run with an empty configuration,
  and never edited by hand: `cargo xtask docs --check`, part of `cargo
  xtask ci`, fails when either differs from what the binary reports.

## Command line

```
pathlamp ctl  [--socket P | --session S] [--raw] [--json JSON] COMMAND [KEY=VALUE …]
pathlamp run  [--raw] [--json JSON] COMMAND [KEY=VALUE …]
pathlamp ctl  --batch        # requests on stdin, one per line; responses on stdout
pathlamp ctl  --stream       # stay connected; for coprocesses and event subscriptions
```

- `ctl` talks to a running session. `run` executes in a fresh core that
  exists for one command (or one `--batch`), with no server.
- `KEY=VALUE`: the value is parsed as JSON when it is valid JSON,
  otherwise taken as a string. `count=3` is a number, `path=a.md` a
  string, `path='"3"'` the string `3`.
- `--json` supplies the whole parameter object.
- The result is printed as JSON. `--raw` prints a string result without
  quotes and an array of strings one per line.

Exit status:

| Status | Meaning |
|---|---|
| 0 | Success |
| 1 | The command returned an error (the error object goes to stderr) |
| 2 | Usage error |
| 3 | No session, or cannot connect |

The same command string is what a key binding holds:

```toml
[keys.document]
"H"      = "nav.back"
"j"      = "view.scroll unit=line"
"ctrl-j" = "view.scroll unit=line count=5"
```

A count typed before a key (`5 j`) is not part of the binding. It is
passed to the bound command as its `count` parameter. If the binding
already gives a `count`, the two are multiplied.

## Events

- `events.subscribe patterns=["nav.*","doc.reloaded"]` on a connection
  turns it into an event stream.
- Events are JSON-RPC notifications:

```json
{"jsonrpc":"2.0","method":"event","params":{"name":"nav.moved","seq":41,"data":{"location":{}}}}
```

- Use a dedicated connection for events. Ordering between replies and
  events on one connection is not guaranteed.
- `seq` increases by one per event in a session, so a client can detect
  a gap.
- **A subscription queues at most 1024 events.** When a subscriber
  does not read, further events for it are dropped, never queued, and
  publishing never blocks; the subscriber sees the gap in `seq` when
  it reads again (core 5).
- Event names: past tense, same namespaces as commands: `doc.opened`,
  `doc.reloaded`, `nav.moved`, `search.progressed`, `search.finished`,
  `sel.changed`, `job.finished`, `session.closing`, `sym.upgraded` (a
  better answer to a `sym.*` query than the one already given; see
  `command-signatures.md`).

## Jobs

Work that can take longer than a frame returns at once:

```json
{"job":"j12","state":"running"}
```

- Progress and results arrive as events named by the command
  (`search.progressed`, `search.finished`).
- `job.status job=j12`, `job.cancel job=j12`, `job.wait job=j12
  timeout_ms=5000`.
- An argument before a `--` that begins with a `-` (but `-` alone) is a
  usage error (status 2) when it is the name of something in the working
  directory, or a path that begins with one, or when that cannot be told.
  In `run` and `ctl` the same holds when the subcommand's word and the
  command both are such names. It is looked at before anything is read: no
  configuration, no session (0.2.3).
- `pathlamp run` and `pathlamp ctl` accept `--wait`, which waits for the
  job and prints its final result. This is what scripts normally want.
- In the viewer, a job that the reader started, by a key or at the prompt,
  and that ends with an error shows the message of the error, as a command
  that fails at once does. One that was cancelled shows nothing.
- Once a git that a job runs has ended, its output is read for at most two
  seconds more when something that git started still has it open.

## Extension

User commands are external programs:

```toml
[commands.send_to_claude]
run     = "~/.config/pathlamp/bin/send-to-claude"
mode    = "async"         # async | filter | foreground
stdin   = "selection"     # selection | document | none
stdout  = "commands"      # commands | status | ignore
timeout = "5s"
```

| Mode | Behaviour |
|---|---|
| `async` | Runs detached from the UI. Output is handled when it exits. It is read through a pipe: a program that writes after pathlamp has ended is ended by that, unless it sent its output elsewhere. |
| `filter` | The caller (key, prompt or script) waits for the result, up to `timeout`. The main loop keeps running: the program is an ordinary job, and input typed meanwhile is queued. For quick transformations. |
| `foreground` | pathlamp leaves the terminal to the program, then restores and redraws. For `$EDITOR`. |

- Context is passed in the environment: `PATHLAMP_SOCKET`,
  `PATHLAMP_SESSION`, `PATHLAMP_FILE`, `PATHLAMP_LINE`, `PATHLAMP_COL`,
  `PATHLAMP_LANG`, `PATHLAMP_ROOT`.
- Large data (selection, document text) goes on stdin, never in the
  environment.
- `stdout = "commands"` means each output line is a command string or a
  JSON-RPC request, executed in order. The lines wait for a large file as
  requests on one connection do: before each line, and before the job
  finishes, while a job parses the current document or reads the file that
  the line reloaded. The program's job is `running` meanwhile; cancelling
  it drops the lines that are left. A program that prints no line waits for
  nothing.
- The command is then callable as `user.send_to_claude` from keys, the
  prompt and scripts.
- Hooks bind user commands to events: `[hooks."doc.opened"]`.

## Initial catalogue

The commands planned through phase 4. Their parameters are in
[`command-signatures.md`](command-signatures.md). Stories add them; the
generated reference is authoritative once code exists.

| Namespace | Commands |
|---|---|
| `rpc` | `discover`, `ping` |
| `session` | `info`, `close`, `list`, `rename`; with plugins (ext 5): `register`, `unregister` |
| `doc` | `parse`, `open`, `close`, `list`, `info`, `text`, `outline`, `links`, `blocks`, `reload` |
| `text` | `search` |
| `fs` | `list`, `stat`, `classify`, `resolve` |
| `dir` | `open`, `enter`, `up`, `sibling`, `filter`, `find`, `sort`, `toggle_hidden`, `expand`, `collapse`, `preview` |
| `nav` | `goto`, `follow`, `back`, `forward`, `history`, `jump`, `breadcrumbs`, `visited` |
| `mark` | `set`, `get`, `list`, `delete`, `jump` |
| `bookmark` | `set`, `list`, `delete`, `jump` |
| `search` | `start`, `update`, `accept`, `abort`, `next`, `prev`, `matches`, `clear`, `filter_lines`, `tree`, `history`, `recall`, `files`, `headings` |
| `sel` | `start`, `extend`, `get`, `set`, `clear`, `yank` |
| `clip` | `copy`, `policy` |
| `view` | `scroll`, `goto`, `follow`, `cursor`, `resize`, `redraw`, `render`, `info`, `wrap`, `hscroll`, `record`, `format` |
| `pane` | `toggle`, `open`, `close`, `focus`, `list`, `resize`, `filter`, `find` |
| `hints` | `show`, `type`, `cancel` |
| `prompt` | `open`, `edit`, `complete`, `accept`, `abort` |
| `keys` | `feed`, `effective`, `bind`, `unbind`, `profile`, `lint` |
| `config` | `get`, `set`, `toggle`, `list`, `reload`, `sources` |
| `events` | `subscribe`, `unsubscribe` |
| `job` | `status`, `cancel`, `wait`, `list` |
| `term` | `caps`, `suspend`, `mouse` |

Reserved for later phases:

| Namespace | Commands | Track |
|---|---|---|
| `sym` | `outline`, `rules`, `index`, `search`, `definition`, `references`, `callers`, `callees`; with a language server: `declaration`, `type_definition`, `implementation` | code 2, code 3, code 4 |
| `lsp` | `servers`, `status`, `hover` | code 4 |
| `git` | `blame`, `show`, `status`, `diff` | git 1, git 2 |

`keys.feed` takes a key sequence in key notation and processes it as if
typed. It exists for end-to-end tests of key bindings; ordinary tests
call commands directly.

## Example session

```bash
pathlamp serve --headless --session t1 --size 100x30 &
export PATHLAMP_SOCKET=$XDG_RUNTIME_DIR/pathlamp/t1.sock

pathlamp ctl doc.open path=README.md
pathlamp ctl doc.outline | jq -r '.headings[] | "\(.level) \(.text)"'
pathlamp ctl nav.follow link=l3
pathlamp ctl nav.back || echo "nothing to go back to"
pathlamp ctl view.render --raw            # the screen, as text
pathlamp ctl events.subscribe patterns='["nav.*"]' --stream |
  while read -r event; do echo "$event" | jq -r .params.name; done

# Without a server: one command, one process
pathlamp run doc.links path=README.md | jq -r '.links[].target'
```
