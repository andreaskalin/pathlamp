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
  filter-and-foreground story spells out exactly how that is true even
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

## Stories

* [ ] [User commands](milestone-1-external-commands/user-commands.md) — 5 pts
* [ ] [Filter and foreground modes](milestone-1-external-commands/filter-and-foreground.md) — 5 pts
* [ ] [Passing context](milestone-1-external-commands/context-passing.md) — 3 pts
* [ ] [Handling output](milestone-1-external-commands/output-handling.md) — 3 pts
* [ ] [Hooks](milestone-1-external-commands/hooks.md) — 5 pts

Total: 21 pts
