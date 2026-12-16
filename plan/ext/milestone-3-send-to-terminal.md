# Milestone 3 — Send to terminal

Goal: send a selection with an instruction to another terminal, for
example one running Claude Code: "refactor this method". pathlamp
composes the text; the target terminal's own remote-control tool
delivers it, because pathlamp does not implement a terminal, ssh or a
multiplexer.

Phase: 5
Depends on: ext/milestone-1, tui/milestone-5

Demo: select a function (`sel.set`), press the send key, choose the
"Refactor" template, and see the instruction, the code and its
`path:line` arrive in the terminal running the agent — for example a
zellij pane running Claude Code, reached with `zellij action
write-chars`.

⚠️ How Claude Code treats pasted input is unverified in the research.
Andreas tests the recipe against his own setup.

⚠️ kitty remote control must be enabled by the user
(`allow_remote_control` or `remote_control_password`, and
`--listen-on`). The documentation says how.

## Design notes (apply to all stories)

* Adapters, each a shipped script using the target's own tool: kitty
  (`kitten @ send-text --match … --stdin`), zellij (`zellij action
  write-chars`), tmux (`load-buffer` and `paste-buffer`), wezterm
  (`wezterm cli send-text`).
* The body is sent as a bracketed paste. Submitting is a separate step
  and is optional, so the reader can review before sending.
* In the owner's setup pathlamp runs on the remote host inside zellij,
  and the agent may run in another zellij pane. The zellij adapter is
  therefore the first to get right.
* The tmux flags named in the research (`-p`/`-d` on `paste-buffer`,
  `-` for stdin on `load-buffer`) are partly unverified. Verifying them
  against a real tmux instance is part of this milestone's work.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-3-send-to-terminal/notes.md).

## Stories

* [x] [Adapters for terminals](milestone-3-send-to-terminal/send-adapters.md) — 6 pts (5 before 2026-11-15)
* [x] [Instruction templates](milestone-3-send-to-terminal/prompt-templates.md) — 3 pts
* [x] [Choosing target and template](milestone-3-send-to-terminal/send-ui.md) — 4 pts (3 before 2026-11-15)
* [x] [Adapters for kitty and wezterm](milestone-3-send-to-terminal/send-adapters-kitty-wezterm.md) — 3 pts (split out of Adapters for terminals on 2026-11-15)
* [x] [Recipe for Claude Code](milestone-3-send-to-terminal/agent-recipe.md) — 2 pts
* [x] [The pane a viewer sends to](milestone-3-send-to-terminal/send-pane.md) — 3 pts (P92, 2026-12-08)
* [x] [Viewer names a person and an agent can tell apart](milestone-3-send-to-terminal/session-names.md) — 5 pts (P92, 2026-12-08)
* [x] [The viewer's name in the terminal title](milestone-3-send-to-terminal/session-title.md) — 3 pts (Andreas, 2026-12-08)
* [x] [The panes of my zellij session, and a check before each send](milestone-3-send-to-terminal/send-panes-zellij.md) — 5 pts (P92, 2026-12-08)
* [x] [The panes of my tmux session](milestone-3-send-to-terminal/send-panes-tmux.md) — 3 pts (P92, 2026-12-08)
* [ ] [ext 3's surviving mutants](milestone-3-send-to-terminal/ext-3-mutants.md) — 3 pts (milestone-end mutants, 2026-12-16)

Total: 40 pts (34 before session-title, 18 before 2026-12-08; 13 before 2026-11-15)
