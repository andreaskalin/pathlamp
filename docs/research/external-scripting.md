# Research: external scripting interface — prior art and recommended design

*Investigated 2026-09-27 by a research subagent. Findings come from
fetched docs, local `ya --help` / `kitten @ send-text --help`, the
crates.io API, and one local micro-benchmark. Items that could not be
verified are marked **[unverified]**.*

## Conclusion

Expose a **JSON-RPC 2.0 command API over a Unix socket, one JSON object
per line**, with a thin native client (`codeless ctl`) so bash can use
it, and a headless mode so tests can drive the core before any UI
exists. The terminal UI calls the same dispatcher in-process; key
bindings map to the same command names scripts use. User extensions are
external programs declared in config (lf-style), with structured
results.

## 1. Kakoune: the canonical "shell as extension language"

- **`%sh{}`** works like `$(...)`. Kakoune exports only the `kak_*`
  variables textually mentioned in the script body, and `$kak_quoted_*`
  gives shell-safe quoting for lists. Stdout is evaluated as Kakoune
  commands.
- **It blocks.** "Kakoune will block user input until the script is
  complete", and it also waits for stdout/stderr to close. Async work
  therefore needs `{ ... } >/dev/null 2>&1 </dev/null &`, with results
  sent back through `kak -p $kak_session`.
- **`kak -p`** evaluates in a temporary context, so scripts must wrap
  commands in `eval -client '$kak_client'`.
- **FIFOs.** `edit -fifo` streams output into a buffer.
  `$kak_command_fifo` / `$kak_response_fifo` allow a two-way exchange
  inside one `%sh` and avoid environment size limits.
- **`-ui json`** is newline-separated JSON-RPC 2.0 on stdin/stdout,
  positional params only. Kakoune sends `draw`, `draw_status`,
  `menu_show`, `info_show`; the UI sends `keys`, `resize`, `scroll`,
  `mouse_*`. It is a display protocol, not a command API.
- **Pain points.** Every extension point costs a fork. Data is
  round-tripped as strings, giving nested quoting across the kak, shell
  and kak layers. Nothing is structured. The kak-tree-sitter author
  concludes the design "shows its limit" once two large integrations
  (LSP and tree-sitter) each stream buffers over FIFOs.
- **Lesson.** Keep the philosophy, but return structured data (JSON) and
  make async and events first-class.

Sources:
https://github.com/mawww/kakoune/blob/master/doc/pages/expansions.asciidoc,
https://github.com/mawww/kakoune/blob/master/doc/interfacing.asciidoc,
https://github.com/mawww/kakoune/blob/master/doc/json_ui.asciidoc,
https://phaazon.net/blog/kak-tree-sitter,
https://discuss.kakoune.com/t/shell-quoting-argument-bug/1697

## 2. Sending text to another terminal (future "send to Claude Code")

| Tool | Command | Targeting |
|---|---|---|
| kitty | `kitten @ send-text --match 'title:^claude' --stdin` | `--match field:query`; fields include id, title, pid, cwd, cmdline, env, var, state, neighbor, recent |
| tmux | `tmux load-buffer -b x -` then `paste-buffer -p -d -b x -t %3` then `send-keys -t %3 Enter` | `-t` pane; `$TMUX_PANE` |
| zellij | `zellij action paste --pane-id terminal_3 -- "..."` (bracketed; `write-chars` is not) | focused pane if no `--pane-id`; codeless always gives one |
| wezterm | `wezterm cli send-text --pane-id N` (`--no-paste` available) | `$WEZTERM_PANE`, `$WEZTERM_UNIX_SOCKET` |

- **kitty setup.** Needs `allow_remote_control` or
  `remote_control_password`, plus `--listen-on unix:/path` for use from
  outside a kitty window. `$KITTY_LISTEN_ON` and `$KITTY_WINDOW_ID` are
  exported to children.
- **kitty wire format.** `ESC P @kitty-cmd {json} ESC \`, with `cmd`,
  `version`, `no_response`, `payload`. It works over the tty, which is
  why it survives ssh. Per-password command allow-lists exist.
- **kitty paste options.** `--bracketed-paste enable|disable|auto` and
  `--from-file` are documented.
- **Submitting.** Send the body as a bracketed paste, then `\r` as a
  separate call. **Confirmed 2026-12-08** with zellij 0.45.1 and Claude
  Code 2.1.339 (`zellij action paste`, then `zellij action write 13`):
  Claude Code turns bracketed paste on itself and takes the paste as one
  input, line breaks kept, nothing submitted; it showed the text once as
  `[Pasted text #1 +6 lines]` and once in full (its own choice); the
  separate carriage return, by hand or with `submit = true` right after
  the paste, submits it at once. Sent to a pane whose program has not
  turned bracketed paste on (a plain shell), the lines arrive as typed
  input.
- **tmux details, confirmed** against a real tmux (3.8; 3.7c lists the
  same flags) by the ignored tests of `cargo xtask mux-smoke`:
  `load-buffer -b NAME -` reads the buffer from standard input;
  `paste-buffer -p -d -b NAME -t PANE` pastes it, marks the paste with
  `ESC [ 200 ~` and `ESC [ 201 ~` when the pane's program has turned
  bracketed paste on, and deletes the buffer (`list-buffers` shows none
  of codeless's afterwards). Without `-r`, each line feed of the buffer
  arrives as a carriage return. A pane whose program never turned the
  mode on got the text with no markers at all: `line one^Mline two`
  under `cat -v`, so a program that reads lines runs each of them.
  `send-keys -t PANE Enter` is the submit.
- **tmux's pane list, confirmed** against tmux 3.8 (2026-12-15, the
  ignored mux-smoke test of send-panes-tmux): `list-panes -s -F` gives
  `#{pane_id}` (`%N`), `#{pane_dead}`, `#{pane_current_command}`,
  `#{pane_current_path}`, `#{pane_title}` and `#{window_name}`. It
  prints a directory's tab and line feed raw, so a fixed separator
  could be forged by a file name; pathlamp separates and ends each
  record with a marker made new for each call. `pane_current_command`
  is the foreground program: a child started from a script shows the
  script's shell, one started from an interactive shell shows the
  child. tmux strips control characters from a title set by an escape
  sequence.
- **zellij, confirmed** against zellij 0.45.1 by the same tests:
  `zellij action paste --pane-id terminal_N -- TEXT` ("paste text to the
  terminal, using bracketed paste mode") is one call that writes the
  markers itself, so codeless writes no escape sequence into another
  pane; the text is one argument after `--`, so a text that starts with
  `-` is text. A pane that had turned the mode on read the text between
  `^[[200~` and `^[[201~`, line breaks as carriage returns. A pane that
  never did read the text with no markers and its line feed as it was
  (`line one\nline two`), so a line-reading program runs each line.
  `zellij action write --pane-id terminal_N 13` is the submit.
- **zellij, the pane list** (read from zellij 0.45.1, 2026-12-15):
  `zellij action list-panes --json --all` prints a JSON array with one
  object per pane, plugin panes (`is_plugin: true`) included, whose ids are
  counted apart from the terminal panes' (a plugin and a terminal pane can
  both be `0`). Per pane: `id`, `is_plugin`, `exited`, `title`,
  `pane_command` (and `terminal_command`), `pane_cwd`, `tab_name`, and
  geometry and focus fields. The id is a number; the pane is
  `terminal_N`. `title` is whatever a program in the pane printed, so it
  is a label and not a fact; the command is the one the pane *was started
  with*: seen 2026-12-08, a pane reported `claude` while Claude Code ran
  a shell command, and an agent started by hand in a shell pane is a
  `/bin/bash` pane before and after it quits. `$ZELLIJ_PANE_ID` in a pane
  is its own number. pathlamp reads the list for a pick and checks it
  before each send; see "Sending to a terminal" in
  `docs/configuration.md` for what that check does not catch.

Sources: https://sw.kovidgoyal.net/kitty/remote-control/,
https://sw.kovidgoyal.net/kitty/rc_protocol/,
https://zellij.dev/documentation/cli-actions.html,
https://wezterm.org/cli/cli/index.html,
https://man.archlinux.org/man/tmux.1.en

## 3. Other prior art

### Terminal navigators (closest to codeless)

**lf** is the best model.

- Client/server: clients connect to a server at
  `${XDG_RUNTIME_DIR:-/tmp/lf-$(id -u)}/lf.sock`, speaking a plain-text
  protocol.
- Remote commands: `lf -remote "send $id <cmd>"`,
  `lf -remote "query $id history|maps|cmds|jumps|files"`, `list`,
  `quit`.
- User commands: `cmd name ...`, with a prefix that selects the
  execution mode:
  - `$` runs in the foreground with the terminal
  - `%` pipes stdio to the status line
  - `!` waits for a keypress afterwards
  - `&` runs async and detached
  - `:` runs an lf command
- Context arrives as env vars: `$f`, `$fs`, `$fx`, `$id`,
  `$lf_<option>`, `$lf_width`.
- Hooks are just commands with reserved names: `on-cd`, `pre-cd`,
  `on-select`, `on-quit`.
- Scripts return results by calling `lf -remote "send $id ..."`.
- Weakness: untyped text, so quoting problems remain. No security
  statements in the docs.
- Source: https://github.com/gokcehan/lf/blob/master/doc.md

**yazi** has pub/sub called DDS.

- Transport is a Unix socket `.dds.sock` in the XDG runtime dir.
- `$YAZI_ID` is exported to subshells.
- Commands: `ya emit cd /tmp`, `ya emit-to <id> ...`,
  `ya pub <kind> --str|--list|--json`, `ya pub-to`, `ya sub`. The
  installed `ya` also has `ya exec`, "Execute an action on the current
  instance and print its result".
- `yazi --local-events=cd,hover` prints events to stdout as
  `kind,receiver,sender,body`.
- Keymap entries are `run = "shell '...' --block|--orphan"` with `%h` /
  `%s` placeholders.
- Weakness: the pub/sub side is wired to Lua plugins, so queries from
  shell are weaker than lf's.
- Sources: https://yazi-rs.github.io/docs/dds/,
  https://yazi-rs.github.io/docs/configuration/keymap/

**broot**

- `br --listen name`, `br --send name -c "img;:parent;:focus"`,
  `br --send name --get-root`.
- Very small surface: a command sequence plus one query. Unix only.
- Verbs are declared in config with `invocation`, `key`, `external` /
  `shell_command` / `internal`, `leave_broot`, `apply_to`, and
  auto-quoted placeholders such as `{file}`, `{directory}`, `{line}`.
- Sources: https://dystroy.org/broot/remote/,
  https://dystroy.org/broot/conf_verbs/

**nnn**

- Plugins are executables receiving `$1` hovered file, `$2` directory,
  `$3` picker path.
- Control goes back through `$NNN_PIPE` in a terse format (`1c/etc`).
  `$NNN_FIFO` streams hovered paths for previewers.
- Minimal, but cryptic and one-way.
- Source: https://github.com/jarun/nnn/tree/master/plugins

**ranger** and **vis**

- ranger has no built-in remote control, only an example FIFO plugin
  (`examples/plugin_ipc.py`) **[lightly verified]**.
- vis is extended with embedded Lua; `vis:pipe` blocks the editor core
  **[lightly verified]**.

### Other tools

- **tmux `-C`.** Text protocol. Each command reply is wrapped in
  `%begin <time> <num> <flags>` and `%end` or `%error`. Async
  notifications include `%output` and `%window-add`.
  `refresh-client -B name:type:format` subscribes to a format string and
  emits `%subscription-changed`. Source:
  https://github.com/tmux/tmux/wiki/Control-Mode. Hook and `wait-for`
  details are **[unverified]**.
- **i3/sway.** Socket found via `$I3SOCK` / `$SWAYSOCK` or
  `--get-socketpath`. Binary header (`i3-ipc`, length, type) with a JSON
  payload. After SUBSCRIBE, reply ordering is no longer guaranteed, so
  events belong on a separate connection.
  `swaymsg -t subscribe -m '["window"]'` is the shell pattern. Sources:
  https://i3wm.org/docs/ipc.html,
  https://man.archlinux.org/man/sway-ipc.7.en
- **mpv.** `--input-ipc-server=/path`, newline-delimited JSON:
  `{"command":[...],"request_id":n}` returns
  `{"error":"success","data":...,"request_id":n}`. Has events and
  `observe_property`. Non-JSON lines are treated as plain text commands,
  which suits `socat`. Source: https://mpv.io/manual/master/
- **neovim.** msgpack-RPC over stdio (`--embed`), socket (`--listen`) or
  TCP. `$NVIM` is exported to children. `--api-info` gives
  machine-readable metadata for generating clients. UIs attach through
  `nvim_ui_attach`. CLI:
  `--server addr --remote-send/--remote-expr/--remote-ui`; the
  `--remote-wait` variants are not implemented. Sources:
  https://neovim.io/doc/user/api.html,
  https://neovim.io/doc/user/remote/
- **zellij.** `zellij pipe --name x --plugin ... -- payload`, with stdin
  to stdout through a plugin and backpressure. Source:
  https://zellij.dev/documentation/zellij-pipe.html
- **Helix** lacks all of this. Issue #387 was closed in 2021 and folded
  into #312, which is still open. A maintainer said in 2023 that sending
  commands is "not currently possible" and suggested SIGUSR1 to reload
  config. PR #13896 adds a socket at a hardcoded `/tmp/helix.sock`; it
  is open and unmerged. Sources:
  https://github.com/helix-editor/helix/issues/387,
  https://github.com/helix-editor/helix/discussions/6402,
  https://github.com/helix-editor/helix/pull/13896

## 4-5. Protocol and headless lessons

- JSON-RPC 2.0 is transport-agnostic and defines no framing
  (https://www.jsonrpc.org/specification).
- Newline-delimited framing (mpv, kakoune json ui) can be driven from
  `socat`, `nc -U` and `jq`. Content-Length framing (LSP style) needs a
  real client.
- msgpack is compact but opaque from a shell.
- Every successful tool ships a thin client subcommand and an env var
  for discovery.
- In neovim and kakoune the terminal UI is a client of the core.
  `nvim --headless`, `kak -d -s name` and `kak -ui dummy|json` make the
  core testable without a terminal.

## 7. Rust crates (crates.io API, 2026-09-27)

| Crate | Version | License | Note |
|---|---|---|---|
| jsonrpsee | 0.26.0 | MIT | HTTP/WS oriented; IPC transport issue #907 open since 2022 |
| jsonrpc-core | 18.0.0 | MIT | last release July 2021; avoid |
| tarpc | 0.38.0 | MIT | Rust-to-Rust; not suited to bash/Python clients |
| interprocess | 2.4.4 | 0BSD OR Apache-2.0 | only needed for Windows named pipes |
| tokio | 1.53.1 | MIT | `UnixListener` |
| tokio-util | 0.7.19 | MIT | `LinesCodec` |
| serde_json | 1.0.151 | MIT OR Apache-2.0 | |
| clap | 4.6.7 | MIT OR Apache-2.0 | |
| schemars | 1.2.2 | MIT | JSON Schema from Rust types |
| insta | 1.48.0 | Apache-2.0 | snapshot tests |
| assert_cmd | 2.2.2 | MIT OR Apache-2.0 | |

- OpenRPC (https://spec.open-rpc.org/) is the JSON-RPC counterpart of
  OpenAPI, and `@open-rpc/typings` generates TypeScript types.
- `yerpc` (https://github.com/chatmail/yerpc) generates a TypeScript
  client and OpenRPC from Rust; license and maturity are
  **[unverified]**.
- **Recommendation:** hand-roll the dispatcher on `serde_json` +
  `UnixListener` + `LinesCodec`, and generate an OpenRPC document from
  `schemars`.

## 8. Testing

- **Kakoune.** One directory per test with files `cmd` (keys), `in`,
  `out`, `rc`, `error`, `kak_*` for expected expansions, and `script`
  with `ui_in` / `ui_out` JSON assertions. Source:
  https://github.com/mawww/kakoune/blob/master/test/README.asciidoc
- **Neovim.** Functional tests are Lua driving a fresh nvim child per
  test over RPC: "they test the full system. But they are fast."
  `screen:expect()` asserts on the rendered grid and waits
  automatically. Source:
  https://github.com/neovim/neovim/blob/master/runtime/doc/dev_test.txt
- **Helix.** In-process Rust tests with `AppBuilder` and
  `test_key_sequence(app, "<esc>:q!<ret>", ...)`, injecting crossterm
  events. This couples tests to the keymap. Source:
  https://github.com/helix-editor/helix/blob/master/helix-term/tests/test/helpers.rs
- **Recommendation: both.**
  - Most tests in Rust against the in-process dispatcher
    `Core::dispatch(method, params) -> Result<Value>`. Fast, debuggable,
    no flakiness.
  - A smaller black-box suite that spawns `codeless serve --headless`
    and talks over the socket. This covers framing, discovery, the CLI,
    events and exit codes.
  - Both layers use the same method names and JSON, so fixtures are
    shared.
  - Test commands, not keys.

## 9. Performance (measured locally)

| Case | Cost |
|---|---|
| Spawn `/bin/true` from bash | about 0.4 ms |
| `python3` one-shot socket client | about 16 ms (interpreter startup) |
| Request over a persistent Unix socket connection | about 6 µs round trip (toy Python server) |
| `socat` one-shot against a server that keeps the connection open | about 0.5 s per call |

- The socat delay is attributed to its default 0.5 s half-close timeout;
  that cause is from memory of the man page **[unverified]**, though the
  measurement matches.
- Lesson: ship a native client that exits when the reply with its id
  arrives.
- Provide `--batch` and a streaming mode for bash `coproc`.

## Recommended design

**Transport and discovery**

- Unix stream socket at `$XDG_RUNTIME_DIR/codeless/<session>.sock`,
  falling back to `/tmp/codeless-$UID/`. Directory mode 0700, socket
  0600.
- Export `CODELESS_SOCKET` and `CODELESS_SESSION` to every child
  process.
- `codeless ctl` resolves the socket from `--socket`, then the env var,
  then the sole running session.
- Over ssh: `ssh host codeless ctl ...`, or OpenSSH socket forwarding
  (`-L local.sock:remote.sock`).
- No TCP listener.

**Protocol**

- JSON-RPC 2.0, one object per line, named params, batch arrays
  supported.
- Errors use the standard codes plus application codes.
- `rpc.discover` returns the OpenRPC document, generated by schemars.

**Events**

- `events.subscribe {patterns:["nav.*","doc.opened"]}`.
- Delivered as notifications:
  `{"method":"event","params":{"name":"nav.moved",...}}`.
- Clients are advised to use a dedicated connection, per the i3 lesson.

**Layers, all in one namespace and one dispatcher**

1. Core primitives: `doc.open`, `doc.text`, `doc.symbols`, `doc.search`,
   `sel.get`, `sel.set`, `cursor.get`, `cursor.set`
2. Composite: `nav.goto_definition`, `nav.back`, `nav.forward`,
   `search.next`
3. UI: `view.scroll`, `view.split`, `ui.prompt`, `ui.status`,
   `ui.render`
   - `ui.render` returns the grid as text, for snapshot tests.

**Keybindings and profiles**

Keys map to command strings in the same syntax `codeless ctl` parses:

```toml
[keys.normal]
"ctrl-o" = "nav.back"
"g d"    = "nav.goto_definition"
"space c" = "user.send_to_claude"
```

The terminal UI calls the same dispatcher in-process. A profile is just
a TOML file of options, keys and commands.

**User extensions (lf-style, structured)**

```toml
[commands.send_to_claude]
run    = "~/.config/codeless/bin/send-to-claude"
mode   = "async"        # async | filter | foreground
stdin  = "selection"
stdout = "commands"     # NDJSON commands to execute | status | ignore
```

- Context is passed as `CODELESS_FILE`, `CODELESS_LINE`, `CODELESS_COL`,
  `CODELESS_LANG`, `CODELESS_SOCKET`.
- Hooks are `[hooks."doc.opened"] run = ...`, using the same mechanism.

**Example session**

```bash
codeless serve --headless --session t1 &
export CODELESS_SOCKET=$XDG_RUNTIME_DIR/codeless/t1.sock
codeless ctl doc.open path=src/main.rs
codeless ctl doc.search pattern='fn main' | jq '.matches[0].line'
codeless ctl nav.back || echo "exit $?"
codeless ctl events.subscribe 'nav.*' | while read -r ev; do ...; done
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"cursor.get"}' | codeless ctl --batch

# send-to-claude script
codeless ctl sel.get --raw |
  kitten @ send-text --match 'title:claude' --bracketed-paste=enable --stdin
kitten @ send-text --match 'title:claude' '\r'
```

**Main risks**

- Blocking `filter` commands can freeze the UI, as in Kakoune. Enforce
  timeouts.
- API stability. Version the API in `rpc.discover`.
- Env var size limits. Pass selections on stdin or in a temp file, never
  in the environment.
