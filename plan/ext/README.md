# Extension track

pathlamp has no embedded scripting language; this track is what makes
that credible. It builds `pathlamp-ext` — user commands as external
programs, hooks that bind them to events, and the plugin mechanism for
long-lived clients that register commands over the socket — plus the
small library of shipped scripts under `scripts/` that ship with
pathlamp itself (editor handoff, terminal-adapter scripts for sending
text to an agent's pane, and example plugins). It owns the `user`
command namespace and the hook mechanism. The dispatch machinery
itself — the registry, the socket, the sessions a plugin connects to —
already exists in `pathlamp-command`, `pathlamp-core` and
`pathlamp-rpc` before this track starts; this track calls into them,
it does not rebuild them.

Two features tie pathlamp directly to agentic coding, and both live
here because both are extensions in the same sense as a reader's own
script: sending a selection with an instruction to a terminal running
an agent (milestone 3), and following the files an agent changes as it
changes them (milestone 4). Neither needs a new command namespace or a
new transport; both are built from `user.*` commands and the existing
`nav`/`sel` commands, and, for the terminal case, tools the target
terminal or multiplexer already ships.

This track exists separately because extension is the feature that
proves the "no embedded scripting language" stance actually works, and
because two of its features are specific enough to agentic coding that
they do not belong inside the general command API contract. Milestones
1 and 2 land in phase 4, once the command dispatcher and enough of the
reading experience exist to extend meaningfully. Milestones 3 and 4
land in phase 5, alongside the terminal track's later work. Milestone
5, plugins, is deliberately last, in phase 10: one-shot user commands
already cover most needs, and a socket client that can cause pathlamp
to act on its behalf is the most security-sensitive piece in the
track.

Design stances:

* **lf is the model, with structure added.** lf's client/server design
  (a socket, a thin client, user commands as external programs with
  mode prefixes `$ % ! & :`) is the shape pathlamp keeps, but lf's own
  weakness is that everything crosses the socket as untyped text,
  leaving quoting problems unresolved
  (`docs/research/external-scripting.md`, section 3). pathlamp keeps
  lf's shape — a socket, user commands with distinct execution modes,
  hooks as commands with reserved names, environment variables for
  context — and replaces the untyped text with the JSON-RPC command
  API already defined in `docs/command-api.md`.
* **Kakoune is the warning.** Kakoune's `%sh{}` blocks all user input
  until the script and its stdout/stderr close, and every value
  round-trips as a shell string through kak, shell and script quoting;
  the kak-tree-sitter author reports the design "shows its limit" once
  two large integrations stream real data over it
  (`docs/research/external-scripting.md`, section 1). Here asynchronous
  is the default mode, `filter` commands carry a mandatory timeout so a
  slow script cannot freeze the UI, and large data goes on standard
  input rather than being interpolated into a command string.
* **The environment carries context, not content.** Only small, fixed
  facts — file, line, column, language, root and socket — travel as
  environment variables; selections and documents go on standard input
  instead, because a shell's environment has a size limit
  (`docs/research/external-scripting.md`, Main risks). This mirrors
  what already works elsewhere: lf's `$f`/`$fx` are small path facts,
  and Kakoune's FIFOs exist specifically because its exported variables
  cannot carry buffer contents (same file, sections 1 and 3).
* **Editing is a handoff.** pathlamp never writes to a viewed file
  (`docs/architecture.md`, Principles: "Read-only"); opening `$EDITOR`
  at the current line and reloading afterwards is this track's version
  of that principle, not an exception to it. The owner's own notes
  treat external programs and, later, plugins as the two extension
  points (`prompt.md`), and this track builds both on the same
  mechanism: a plugin is nothing more than a client that, unlike a
  one-shot user command, stays connected and registers what it can do.
* **We do not implement a terminal, ssh or a multiplexer.** Sending a
  selection to another pane uses that pane's own remote-control tool —
  `kitten @ send-text`, `zellij action write-chars`, `tmux load-buffer`
  / `paste-buffer`, `wezterm cli send-text` — because each already
  solves addressing a pane and delivering text to it correctly
  (`docs/research/external-scripting.md`, section 2); pathlamp only
  composes the instruction text and picks the right tool.
* **Shipped scripts are ordinary user commands.** The bundled editor
  handoff, terminal adapters and agent recipes are declared through the
  same `[commands.*]` / `[hooks.*]` mechanism a reader's own script
  would use. There is no privileged, Rust-only path for pathlamp's own
  examples, so they double as tested, working documentation of the
  public command API (`docs/architecture.md`, Extension).
* **Plugins are clients.** A plugin is any program that can open the
  Unix socket and speak newline-delimited JSON-RPC
  (`docs/command-api.md`, Wire protocol); there is no plugin ABI, no
  dynamic loading, and no language binding beyond the generated ones
  this track ships for convenience. This is the same generality the
  research found in lf, yazi and mpv's own socket protocols, without
  their weaknesses: typed data instead of lf's plain text, and a full
  command surface instead of yazi's Lua-only queries
  (`docs/research/external-scripting.md`, section 3).

## Milestones

* [x] **Milestone 1 — External commands** ([milestone-1-external-commands.md](milestone-1-external-commands.md)) — 40 pts
  Declaring an external program as a command, with async, filter and
  foreground execution modes, structured output handling and hooks.
  Demo: a shipped three-line script becomes `user.word_count` and
  shows a word count in the status line.
* [x] **Milestone 2 — Editor handoff** ([milestone-2-editor-handoff.md](milestone-2-editor-handoff.md)) — 14 pts
  Opening the file being read in the reader's own editor at the
  current line, and returning to the same place afterwards.
  Demo: open `$EDITOR` at line 120, edit a line above it, quit, and see
  the reloaded content at the same text.
* [x] **Milestone 3 — Send to terminal** ([milestone-3-send-to-terminal.md](milestone-3-send-to-terminal.md)) — 40 pts
  Sending a selection and an instruction template to another terminal,
  such as one running a coding agent.
  Demo: select a function, choose the "Refactor" template, and see it
  arrive in the agent's pane.
* [x] **Milestone 4 — Agent follow** ([milestone-4-agent-follow.md](milestone-4-agent-follow.md)) — 23 pts
  A live feed of the files an agent changes, and a follow mode that
  navigates to each change as it happens.
  Demo: an agent edits files in one pane while pathlamp, in follow mode
  in another, jumps to each change.
* [ ] **Milestone 5 — Plugins** ([milestone-5-plugins.md](milestone-5-plugins.md)) — 16 pts
  Long-lived extensions in any language, registering commands over the
  socket for the lifetime of their connection.
  Demo: a thirty-line Python plugin registers `user.toc_stats` and
  answers it from the prompt.

Total: 133 pts across 5 milestones.
