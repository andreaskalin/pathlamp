# Milestone 1 — Text, model and commands

Goal: the three foundations as pure libraries — text handling, the
document model, the command dispatcher — and the first command line
that reaches them. After this milestone a script can open a file and
query it: the first proof of the inside-out method, ahead of any
terminal UI, any markdown support, or any session that remembers
anything between commands.

Phase: 1
Depends on: core/milestone-0.

Demo:
```
codeless run doc.parse path=prompt.md | jq '.document.blocks | length'
codeless run doc.text path=prompt.md range='{"start":{"line":1},"end":{"line":4}}' --raw
codeless run rpc.discover | jq -r '.methods[].name'
```

## Design notes (apply to all stories)

* Positions follow `docs/architecture.md`: byte `offset` is the
  canonical internal position; `line` and `col` are 1-based, with
  `col` counted in Unicode scalar values, matching `file:12:5`
  conventions. The API always returns all three and accepts either
  form as input.
* In this milestone, `doc.parse` handles document kind `text` only:
  one `line` block per line, with `token` spans left empty until
  highlighting arrives in a later track. Markdown parsing is out of
  scope; it arrives in the markdown track.
* Sanitising viewed content is a security requirement, not a nicety.
  A viewed file must never be able to send an escape sequence to a
  terminal through any command's output.
* Command strings (`nav.back count=2`) are parsed and formatted by one
  function, used identically by the command line, key bindings and
  the command prompt, so all three stay in sync by construction.
* `codeless run` executes in a transient core: it starts a `Session`
  and dispatcher, runs one command (or one `--batch`), and exits. No
  server, no socket, no state kept between invocations.

## Stories

* [x] [Text store and positions](milestone-1-text-model-commands/text-store.md) — 5 pts
* [x] [Display width, graphemes and tabs](milestone-1-text-model-commands/width-and-tabs.md) — 3 pts
* [x] [Sanitise file content](milestone-1-text-model-commands/sanitise.md) — 3 pts
* [x] [Document model types](milestone-1-text-model-commands/model-types.md) — 5 pts
* [x] [Command registry and dispatcher](milestone-1-text-model-commands/command-registry.md) — 5 pts
* [x] [Command strings](milestone-1-text-model-commands/command-strings.md) — 3 pts
* [x] [The run command line](milestone-1-text-model-commands/run-cli.md) — 3 pts
* [ ] [Self-description](milestone-1-text-model-commands/discover.md) — 2 pts

Total: 29 pts
