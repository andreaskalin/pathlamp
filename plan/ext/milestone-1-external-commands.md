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

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-1-external-commands/notes.md).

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
