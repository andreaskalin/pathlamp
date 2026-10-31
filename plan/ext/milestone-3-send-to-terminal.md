# Milestone 3 — Send to terminal

Goal: send a selection with an instruction to another terminal, for
example one running Claude Code: "refactor this method". codeless
composes the text; the target terminal's own remote-control tool
delivers it, because codeless does not implement a terminal, ssh or a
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
* In the owner's setup codeless runs on the remote host inside zellij,
  and the agent may run in another zellij pane. The zellij adapter is
  therefore the first to get right.
* The tmux flags named in the research (`-p`/`-d` on `paste-buffer`,
  `-` for stdin on `load-buffer`) are partly unverified. Verifying them
  against a real tmux instance is part of this milestone's work.

## Adjusted (2026-10-28, against the code)

Each story carries its own section. What applies to the milestone:

* **Where the milestone stands.** tui 5 is done: `sel.get` is a view
  command in `crates/codeless-tui/src/selection.rs` and returns
  `range` and `text` (sanitised, as `doc.text` of the range), 1002
  `sel.none` without a selection and 1006 without a client; ext 1's
  context-passing reaches it by `Context::dispatch("sel.get", {})`,
  and this milestone takes the text the same way. `codeless-ext` and
  the `user.*` runner are ext 1's and not merged yet. The milestone
  starts after ext 1 and after ext 2's open-in-editor, whose
  composed-declaration entry point in `commands/user.rs` (argv, mode,
  stdin) is what the adapters run with; `spawn::run` (user-commands)
  takes the child's stdin as bytes, so the body goes on the tool's
  stdin and never into a command line.
* **The design notes, corrected.**
  * "Adapters, each a shipped script": nothing installs scripts.
    codeless is one binary; `scripts/` holds developer tooling
    (`install-smoke.sh`); the release milestones package the binary;
    and ext 1's `run` finds a program on `$PATH` or by a path (P69,
    2). A script in the repository reaches no reader. The adapters
    are built in: Rust commands in `codeless-core` that compose the
    tool's own command line (question 1); the tool (`kitten`,
    `zellij`, `tmux`, `wezterm`) is the only external program. No
    shipped configuration layer is needed either (P69, 3): the
    default templates are built into `codeless-ext`.
  * "The body is sent as a bracketed paste": each tool differently,
    and the adapter knows which. `kitten @ send-text` has
    `--bracketed-paste` (research section 2); `tmux paste-buffer -p`
    pastes bracketed; `wezterm cli send-text` pastes unless
    `--no-paste`; `zellij action write-chars` writes characters as if
    typed, with no paste mode at all, so the zellij adapter sends the
    markers itself (`ESC [ 2 0 0 ~` before and `ESC [ 2 0 1 ~` after,
    as bytes through `zellij action write`, the body through
    `write-chars`), to be checked on a real zellij (⚠️ 3 below).
    Submitting is a second call per tool: `send-text` with `\r` and
    the paste off, `zellij action write 13`, `tmux send-keys -t PANE
    Enter`, `wezterm cli send-text --no-paste` with `\r`.
  * "The zellij adapter first": holds, with one more reason. With no
    `--pane-id`, `write-chars` writes to the focused pane, which is
    codeless's own pane when codeless runs inside zellij. A target is
    therefore required for every tool and never defaulted (1004).
  * "The tmux flags are partly unverified": the manual the research
    cites lists `load-buffer [-b name] path` with `-` for standard
    input and `paste-buffer [-dpr] [-b name] [-t target-pane]`, `-p`
    for a bracketed paste and `-d` deleting the buffer after. The
    story confirms them against a real tmux as planned, in the
    ignored multiplexer tests (`crates/codeless/tests/mux_smoke.rs`:
    a private tmux server on a socket in the test's directory, run
    by `cargo xtask mux-smoke`, not by `ci`; tmux and zellij are on
    this machine, wezterm is not).
  * The picker (send-ui): there is none to build from. `prompt.open`'s
    kinds are `command`, `search`, `find`, `filter`, `project`,
    `files` and `headings` (`crates/codeless-tui/src/prompt.rs`; the
    two finders are a candidate list under the line,
    `prompt/finder.rs`), and `hints.show` labels the links on the
    screen (`hints.rs`). Question 2 makes the command prompt the
    chooser.
* **Waves.** Wave 1, two parallel worktrees: send-adapters
  (`crates/codeless-ext/src/send.rs`, `crates/codeless-core/src/commands/send.rs`,
  config `file.rs` for the reserved table `send`) and
  prompt-templates (`crates/codeless-ext/src/templates.rs`, pure,
  with the shipped defaults). Both parse a part of the `[send]`
  table, `send.rs` the targets and `templates.rs`
  `[send.templates.*]`; the `lib.rs` one-liners and the
  reserved-table line are expected overlaps. Wave 2: send-ui
  (`commands/send.rs` again: `user.send` and the `Send` slot). Wave
  3: agent-recipe (documentation and the ⚠️ checks).
* **Split roles:** none by the guide's triggers. Security: the body
  is the selection's text, document content, handed to a program
  that types it into another terminal. It goes on the tool's stdin,
  or as one argument after `--` where the tool takes text on its
  command line (`write-chars`), never split, never into codeless's
  own terminal; the target (`match`, `pane_id`, `pane`) comes from
  configuration only, never from a document. The orchestrator
  reviews send-adapters' diff with ext 1's security notes in hand.
* **⚠️ Human dependencies.** (1) How Claude Code treats a bracketed
  paste, and whether a trailing Enter submits it, is unverified
  (research section 2): Andreas runs agent-recipe's recipe on his
  own zellij and Claude Code and the finding goes into
  `docs/research/external-scripting.md`. (2) kitty remote control
  needs `allow_remote_control` or `remote_control_password` in
  `kitty.conf`, and `--listen-on` from outside the kitty window; the
  documentation says so. (3) New: whether zellij passes the
  bracketed-paste markers sent as bytes through `zellij action
  write` to the pane unchanged is checked by Andreas on his zellij
  before send-adapters is called done; the suite proves only what
  the stub receives.
* **Contracts.** The four adapters and `user.send` are `user.*`
  commands codeless ships (ext 2, question 1). The `[send]` table and
  the templates are `docs/configuration.md` matter. Nothing else is
  touched.
* **Decided by Andreas on 2026-10-31: every open question below as
  recommended (the default in brackets), P82 in `docs/decisions.md`.**
  The ⚠️ human dependencies (checks on real tools) are not questions
  and stay open.
* **Open questions for Andreas** (recommended defaults in brackets):
  (1) *Adapters built in, not scripts.* The plan ships four scripts
  under `scripts/send/` declared as user commands (story
  send-adapters). Nothing installs scripts: codeless is one binary,
  and ext 1's `run` finds programs on `$PATH` or by path. Proposal:
  the adapters are Rust commands in `codeless-core`
  (`user.send_kitty`, `user.send_zellij`, `user.send_tmux`,
  `user.send_wezterm`, each taking `text`), composing the tool's
  command line and running it through ext 1's runner with the body
  on stdin; no scripts, no shipped configuration layer; the track
  README's "shipped scripts" stance narrows to what the
  documentation shows as recipes [yes]. Blocks send-adapters.
  (2) *The chooser.* No list picker exists (story send-ui). Proposal:
  `user.send target= template=`, both optional (the last used in the
  session, else the one configured target and the template
  `refactor`), and the command prompt as the chooser: the command's
  parameter schema enumerates the configured targets and template
  names, so `:user.send template=` completes them (`prompt.complete`
  completes enumerated values today); a key binds `user.send` with
  the reader's choice. A list picker (`prompt.open kind=choose`) is a
  tui story later if wanted, noted in the backlog [yes]. Blocks
  send-ui.
  (3) *The recipe's command.* The story registers `user.send_claude`
  (story agent-recipe). With (1) and (2) a recipe is configuration,
  a target and a template, and the command is `user.send
  target=zellij template=refactor`, bound to a key; no command of
  its own [yes]. Blocks agent-recipe.
* **Points:** 13, unchanged: send-adapters 5, prompt-templates 3,
  send-ui 3, agent-recipe 2. Models: sonnet for all four.

## Stories

* [ ] [Adapters for terminals](milestone-3-send-to-terminal/send-adapters.md) — 5 pts
* [ ] [Instruction templates](milestone-3-send-to-terminal/prompt-templates.md) — 3 pts
* [ ] [Choosing target and template](milestone-3-send-to-terminal/send-ui.md) — 3 pts
* [ ] [Recipe for Claude Code](milestone-3-send-to-terminal/agent-recipe.md) — 2 pts

Total: 13 pts
