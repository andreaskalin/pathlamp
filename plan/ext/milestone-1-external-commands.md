# Milestone 1 — External commands

Goal: the reader can add a command written in any language and bind it
to a key or an event. Declaring a program in configuration is enough
to make it a full command: callable as `user.<name>` from keys, the
prompt, scripts and tests, with a choice of execution mode, structured
context in and structured output back.

Phase: 4
Depends on: core/milestone-3

Demo:

```
$ cat >> ~/.config/codeless/config.toml <<'EOF'
[commands.word_count]
run     = "~/.config/codeless/bin/word-count.sh"
mode    = "filter"
stdin   = "document"
stdout  = "status"
timeout = "2s"
EOF
$ cat ~/.config/codeless/bin/word-count.sh
#!/bin/sh
wc -w | awk '{print $1, "words"}'
$ codeless ctl user.word_count
```

The status line shows `128 words` (the actual count for the open
document). The same three-line script, bound to a key later by the
keys track, is the whole "add a command" story: no Rust, no rebuild.

Tried by the orchestrator on 2026-10-29 (`main` at bb30596, its own
configuration directory, the viewer in `tmux`): the demo's
`codeless ctl user.word_count --wait` printed `{"exit":0,"status":"92
words",…}` for `README.md` (`wc -w` says 92) and the status line
showed `92 words` until the next key. Also tried: a
`[hooks."doc.opened"]` script saw `CODELESS_FILE`, `CODELESS_LINE`,
`CODELESS_LANG` (`rust` for a `.rs` file) and `CODELESS_SESSION`; a
`foreground` script took the terminal, read a typed line, and codeless
redrew after it. To show Andreas.

Shown to Andreas on 2026-10-31 (`main` at b303327, a release build,
its own configuration directory): `user.word_count` by `ctl` and by a
key, the context variables (`g i`), and a `foreground` handoff to
`$EDITOR` all worked. The `doc.opened` hook ran only for the first
file, not for files opened from the viewer: two stories follow (the
hook on every open; a missing program reported, Andreas: "No silent
errors"). Also seen: the status line's message cannot be selected
with the mouse, and turning the mouse off (`M`) clears it.

## Design notes (apply to all stories)

* Declaration is exactly the `[commands.<name>]` table `command-api.md`
  defines, section Extension: `run`, `mode`, `stdin`, `stdout`,
  `timeout`. No story in this milestone adds a field beyond these five.
* Modes: `async` (the default), `filter` (the UI waits, up to the
  timeout), `foreground` (codeless leaves the terminal to the program,
  then restores and redraws).
* `stdout = "commands"`: each output line is a command string or a
  JSON-RPC request, executed in order. An invalid line is reported and
  the rest continue running.
* A `filter` command that exceeds its timeout is killed and the
  invocation reports error 1005. It must never freeze the UI — the
  filter-mode story spells out exactly how that is true even
  though the main loop may never block for longer than a frame.
* Hooks can cause events that trigger hooks. There is a recursion guard
  and a rate limit, built in the hooks story.
* A user command runs with the reader's own authority. There is no
  sandbox, and the shipped documentation says so.
* This is security-sensitive design under the execution guide's
  escalation policy (`docs/execution-guide.md`: external commands are
  named explicitly as one of the escalation triggers). Anything that
  looks like it needs more than mechanical execution of these stories —
  a new isolation mechanism, a new trust boundary — is an escalation,
  not a judgement call.

## Adjusted (2026-10-18, against the code)

Each story carries its own section. What applies to the milestone:

* **The design notes, corrected.** `codeless-ext` does not exist yet;
  user-commands creates it, as a crate that parses text and does no
  I/O (the declarations, the context variables, the output lines, the
  hook guard and rate limiter), depending on `codeless-command` and the
  `toml` and `serde` crates already in the stack. Starting programs is
  `codeless-platform`'s (`spawn.rs::start` exists for the URL program;
  a `spawn::run` that owns the child's streams, with `wait_timeout` and
  `kill_group`, joins it; only that crate has `cfg(unix)`), and the
  glue — the `user.*` handler, the environment, the result — is
  `codeless-core`'s `commands/user*.rs`, as the execution guide places
  commands. Every `user.*` invocation is a job of the jobs framework
  (`jobs/mod.rs`): the dispatch returns `{job, state: "running"}`, the
  framework publishes `user.finished`, and `--wait`, `job.status` and
  `job.cancel` work with no new code. "`filter`: the UI waits" is
  therefore `--wait` (the connection thread, `codeless-rpc/src/wait.rs`)
  for a script, and for a key the handle, with the output applied when
  the job is collected; a key is never held. `foreground` is the one
  command that holds the loop while the program runs, as `term.suspend`
  stops the process today. Configuration: `[commands]` and `[hooks]`
  become reserved tables the options loader skips (`codeless-config/
  src/file.rs`, the `keys` precedent), read from every layer's text
  (`ConfigLoad` keeps the files), later replacing by name;
  `config.reload` replaces the set, which needs `Registry::unregister`
  (none today). The discovery document is built once in
  `register_all`, so user commands refresh it. The selection is the
  client's (`sel.get` in `codeless-tui/src/selection.rs`), reached by
  dispatch; the socket's path and name are the owner's
  (`viewer.rs`, `serve.rs`) and reach the session through a new
  `Session::set_socket`. Of the events in the contract's catalogue,
  the core publishes `doc.opened`, `doc.closed`, `doc.reloaded`,
  `job.finished`, `<ns>.progressed`, `<ns>.finished` and `sym.upgraded`
  today; `nav.moved`, `sel.changed` and `session.closing` are not
  published by anyone.
* **The demo.** Lines 1 to 3 hold. The last line, "the status line
  shows `128 words`", needs a client that reads `user.finished`; the
  milestone gains a 2-point tui story, status-line, so that the demo
  is true as written (question 12). `codeless ctl user.word_count
  --wait` prints the result, `status` included, for the script case.
* **Waves.** Wave 1: user-commands alone (the crate, the reserved
  table, `spawn::run`, the slot and the handler, the layout below).
  Wave 2, in parallel worktrees: filter-mode (`commands/user.rs`'s mode
  branch, platform `spawn.rs`, ext `duration.rs`), context-passing
  (`commands/user_context.rs`, `session.rs`, `commands/session.rs`,
  `viewer.rs`, `serve.rs`, ext `context.rs`), output-handling
  (`commands/user_output.rs`, `jobs/mod.rs`, `session.rs` — the
  follow-up drain; ext `output.rs`). context-passing and
  output-handling both edit `session.rs`: `set_socket` and the
  follow-up drain are different functions, but one of them rebases;
  if agents are short, run output-handling first. Wave 3, in parallel:
  foreground-mode (platform `signals.rs`, `tty.rs`, `spawn.rs`; term
  `input/mod.rs`; `commands/user.rs`; `viewer.rs`), hooks
  (`commands/hooks.rs` new, `session.rs`, `commands/config.rs`, config
  `file.rs` and `lib.rs`, ext `hooks.rs`), status-line (tui only).
  `commands/mod.rs` one-liners and `docs/configuration.md` sections are
  expected overlaps, not conflicts. For wave 2 to be parallel,
  user-commands must leave `commands/user.rs`, `user_context.rs` and
  `user_output.rs` as three files with the seams its section names.
* **Split roles:** none of the seven by the guide's triggers (no
  sanitising, no layout source mapping; `jobs/mod.rs` is not the main
  loop and `runtime.rs` is not edited). foreground-mode touches the
  terminal lifecycle, signals and threads: `cargo xtask stress` before
  its merge. output-handling and hooks put program output in front of
  the dispatcher; the orchestrator reviews those two diffs with the
  security notes below in hand.
* **Contracts.** `user.<name>` is in `command-api.md`'s namespaces and
  `command-signatures.md`'s table ("as declared"); the five fields,
  the three modes and the seven variables are the contract's. Two
  things touch a contract and are the orchestrator's, not a
  subagent's: the crate table (question 1) and the hard rule's
  exception for `foreground` (question 7). The `job.*` result shape of
  a user command, the `hooks.rate_limit` option and the unset rule for
  the variables are documented in `docs/configuration.md` and the
  generated reference; they extend no contract.
* **Security notes** (every place program output or file content could
  reach a command line, the dispatcher or the terminal):
  * `run` is split on whitespace, no shell, no placeholders; the
    document, the selection and the path never enter a command line.
    Context goes in the environment (small, fixed facts) and on stdin.
    A bare program name is looked up on `$PATH` only, never in the
    working directory or the project root, so a repository cannot
    plant a program; `~` is the reader's home.
  * No project-local configuration is read (the configuration
    directory alone), so a checked-out repository cannot declare a
    command or a hook. Keep it that way; a future per-project file
    would be a trust boundary and an escalation.
  * `stdout = "commands"` puts a program's output in front of the
    dispatcher. The program already runs with the reader's authority,
    so this is no new power; but a script that echoes document text
    into a command (`echo "nav.goto path=$sel"`) lets the document
    steer it, and the documentation says so. Each line is parsed by
    the same parser and checks as a socket request (method name,
    parameter schema, depth 16, 1 MiB per line); results are
    discarded; a `user.*` line spawns another job, and a program that
    invokes itself from its output loops (question 14).
  * Program output reaching the terminal: `status`, `stderr` and
    failure messages are untrusted text; the tui's `status::clean`
    replaces control and bidi characters before they are drawn, and a
    JSON result goes through `wire::encode`. The caps (1 MiB per
    stream, 4 KiB for a status message) bound memory. A viewed file
    still never writes to the terminal: it reaches a program only on
    the program's stdin.
  * A `foreground` child owns the terminal and may write anything to
    it; that is the reader's choice of program. Afterwards codeless
    re-enters and redraws in full, and `take_over` re-asserts every
    mode, so a child that left the terminal odd is corrected. The
    input thread is paused so keys go to the child only; SIGINT and
    SIGQUIT are ignored in codeless meanwhile.
  * Environment: `CODELESS_FILE` is a filesystem path and passes as
    `OsStr`, so a strange name is not mangled; `CODELESS_LANG` is a
    known identifier; `LINE`/`COL` are numbers. Children inherit
    codeless's environment (`PATH`, `HOME`, `EDITOR`, `TERM`), which
    is what scripts need; nothing secret is added.
  * Killing on timeout: `kill_group` only on a child that was given
    its own group (`async`, `filter`), never codeless's own; a
    `foreground` child, in codeless's group, is killed by pid.
  * Hooks run programs on events a client or a script can cause over
    the socket (`doc.open`); the socket is 0600 in a 0700 directory
    and admits the reader only, so no new boundary. The guard and the
    rate limit bound a loop; the rate limit is per hook and event.
* **Decided by Andreas on 2026-10-25: all fourteen as recommended (P69 in `docs/decisions.md`).**
* **Open questions for Andreas** (recommended defaults in brackets):
  (1) the crate table: `codeless-core` may depend on `codeless-ext`
  (a note on the row, as for `codeless-index`), `codeless-ext` stays
  on `command` plus `toml`/`serde`, and the child-process mechanics
  live in `codeless-platform::spawn` [yes]; (2) `run` is a program
  with fixed arguments, split on whitespace, no shell, no
  placeholders, resolved at each invocation (`~`, absolute, else
  `$PATH`; never the working directory), 1004 `user.program_missing`
  [yes]; (3) declarations are read from every layer (base, profiles,
  user), later replacing by name, `[commands]` and `[hooks]` reserved
  tables [yes; a shipped layer embedded in the binary comes with
  ext 2]; (4) `config.reload` replaces the user commands and hooks,
  with a `Registry::unregister` added to `codeless-command` (ext 5's
  `session.unregister` needs it too) and the discovery slot rebuilt
  [yes]; (5) every `user.*` invocation is a job whose result is
  `{exit, stdout, stderr, truncated, status?, commands?}`, each stream
  capped at 1 MiB; `filter`'s "caller waits" is `--wait` for scripts,
  and a key never waits; queuing keys typed during a filter is left to
  a later tui story [yes]; (6) `timeout` is required for `filter` (a
  declaration without one is an issue and is skipped) and optional,
  unbounded by default, for `async` and `foreground` [yes]; (7)
  `foreground` holds the main loop while the program runs, through a
  handoff the viewer installs (leave, pause input, run, enter, redraw),
  with SIGINT and SIGQUIT ignored meanwhile and the child in
  codeless's process group; a child whose declaration says nothing of
  stdin gets the terminal; recorded as the hard rule's one exception
  beside `term.suspend` (a P-decision) [yes]; (8) a variable whose
  fact is missing is unset, never empty (`CODELESS_FILE` only for a
  file on disk, `CODELESS_LANG` only when the model has one,
  `CODELESS_SOCKET`/`SESSION` only with a socket), `CODELESS_ROOT` is
  the document's project root else the working directory's, the
  child's working directory is codeless's own, and `session.info`
  reports the socket's name instead of always the pid [yes]; (9)
  `stdin = "selection"` goes through `sel.get`, and no selection or no
  client is empty input, not an error; `stdin = "document"` is the
  text as `doc.text` gives it, not the file's bytes [yes]; (10) one
  hook per event name (a table), the later layer replacing; hooks fire
  on the events the core publishes today, and `nav.moved`,
  `sel.changed`, `session.closing` are a backlog note for nav, tui and
  core, not this milestone's [yes]; (11) the rate limit is the option
  `hooks.rate_limit`, default 20 per hook per second, at least 1
  [yes]; (12) a 2-point tui story, status-line, joins the milestone so
  the demo's last line is true [yes]; (13) `CODELESS_SOCKET` and
  `CODELESS_SESSION` reach user commands and hooks now; the URL
  program and the clipboard program (`spawn::start`), which the
  Discovery table also promises them, get them in a cleanup story
  later [yes]; (14) a user command that invokes itself from its
  `commands` output is the author's loop, like a shell script that
  calls itself, and is not guarded; only hooks are [yes]. Only (1)
  and (7) touch a contract. (1) to (6), (8), (9), (13) and (14) block
  wave 1; (7) blocks wave 3's foreground-mode; (10) to (12) wave 3.
* **Points 21 → 29**: user-commands 5 → 6, filter-and-foreground 5 →
  filter-mode 3 + foreground-mode 6, output-handling 3 → 4,
  status-line 2 new; context-passing 3 and hooks 5 unchanged. Models:
  opus for user-commands, foreground-mode, output-handling and hooks
  (was sonnet); sonnet for filter-mode, context-passing and
  status-line.

## Stories

* [x] [User commands](milestone-1-external-commands/user-commands.md) — 6 pts
* [x] [Filter mode](milestone-1-external-commands/filter-mode.md) — 3 pts
* [x] [Foreground mode](milestone-1-external-commands/foreground-mode.md) — 6 pts
* [x] [Passing context](milestone-1-external-commands/context-passing.md) — 3 pts
* [x] [Handling output](milestone-1-external-commands/output-handling.md) — 4 pts
* [x] [Hooks](milestone-1-external-commands/hooks.md) — 5 pts
* [x] [Output in the status line](milestone-1-external-commands/status-line.md) — 2 pts
* [x] [Closing the mutants gaps](milestone-1-external-commands/mutants-gaps.md) — 2 pts
* [x] [The first file's hook has the socket](milestone-1-external-commands/first-hook-socket.md) — 2 pts (from the demo, 2026-10-29)
* [x] [The socket for every program](milestone-1-external-commands/socket-for-every-program.md) — 2 pts (from the backlog, 2026-10-30)
* [x] [Foreground tests take turns](milestone-1-external-commands/foreground-test-race.md) — 1 pt (2026-10-30)
* [x] [A `doc.opened` hook runs however the file was opened](milestone-1-external-commands/hook-on-every-open.md) — 2 pts (from the demo, 2026-10-31)
* [x] [A missing program is reported, never silent](milestone-1-external-commands/missing-program-warning.md) — 2 pts (from the demo, 2026-10-31; Andreas)

Total: 40 pts
