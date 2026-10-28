# Adapters for terminals

As a reader
I want a shipped adapter for my terminal multiplexer or terminal
so that codeless can hand text to the terminal running my coding agent
without codeless reimplementing a terminal, ssh client or multiplexer.

## Refinement

* Four scripts under `scripts/send/`, shipped in the default config as
  ordinary user commands using only the `run`/`mode`/`stdin`/`stdout`/
  `timeout` contract: `user.send_kitty`, `user.send_zellij`,
  `user.send_tmux`, `user.send_wezterm`. `mode = "async"`, `stdin =
  "selection"`, `stdout = "ignore"`; `timeout` still applies as a safety
  kill for a hung adapter, the same as any async command.
* Each script reads the body to send from stdin and looks up its own
  target from its own config section (for example `[send.kitty] match
  = "title:^claude"`), then calls the target's own remote-control tool:
  kitty → `kitten @ send-text --match <match> --stdin`; zellij →
  `zellij action write-chars --pane-id <id>` with the body; tmux →
  `tmux load-buffer -b codeless -` then `tmux paste-buffer -p -d -b
  codeless -t <pane>`; wezterm → `wezterm cli send-text --pane-id <id>`.
* Submitting (a trailing Enter in the target pane) is a separate,
  optional step controlled by a `submit` flag per adapter, off by
  default, so the reader can review before sending. When on, the
  adapter sends the bracketed-paste body, then sends a literal `\r` as
  a second call.
* The zellij adapter is implemented and tested first, per the
  milestone's design note: the owner runs codeless on a remote host
  inside zellij, with the agent in another zellij pane.
* The tmux flags (`-p`/`-d` on `paste-buffer`, `-` for stdin on
  `load-buffer`) are marked partly unverified in the research; this
  story verifies them against a real tmux instance and updates
  `docs/research/external-scripting.md`.
* Out of scope: instruction templates and the target/template picker
  (the next two stories). This story only proves each adapter delivers
  a literal string to a literal target.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The run: the composed-declaration entry point of ext 1's
    `commands/user.rs` (added by ext 2's open-in-editor): argv, `mode
    = async`, stdin the body's bytes (`spawn::run`'s stdin variant,
    written on a thread of its own), stdout and stderr captured, a
    timeout of 10 s as the safety kill. The result is the job's
    `{exit, stdout, stderr}`; a tool that exited nonzero shows as ext
    1's status-line message (`user.send_zellij: exit 1: <stderr>`).
    Each adapter is a Rust command `user.send_<tool> text=` (question
    1 of the milestone), the body a string parameter as `clip.copy
    text=` takes one.
  * The configuration: a reserved table `send` in
    `codeless_config::file` (ext 1's `commands`, ext 2's `open_with`;
    `crates/codeless-config/src/file.rs`), parsed by
    `crates/codeless-ext/src/send.rs` (new, pure): `[send.kitty]
    match`, `[send.zellij] pane_id`, `[send.tmux] pane`,
    `[send.wezterm] pane_id`, each with `submit = false`;
    `[send.templates.*]` is prompt-templates' and is skipped here.
    Read from every layer's text (`ConfigLoad::files`), the later
    replacing per tool, replaced on `config.reload`.
  * The calls, pure functions in `send.rs` from a target and a body
    to one or two `Call { argv, stdin }`: kitty `kitten @ send-text
    --match MATCH --stdin`, the body on stdin; zellij `zellij action
    write --pane-id ID 27 91 50 48 48 126`, then `write-chars
    --pane-id ID -- BODY`, then `write --pane-id ID 27 91 50 48 49
    126` (the markers of a bracketed paste, which `write-chars`
    does not add); tmux `tmux load-buffer -b codeless -` with the
    body on stdin, then `tmux paste-buffer -p -d -b codeless -t
    PANE`; wezterm `wezterm cli send-text --pane-id ID`, the body on
    stdin. With `submit = true` a last call: kitty `send-text --match
    MATCH --bracketed-paste disable --stdin` with `\r`; zellij `write
    --pane-id ID 13`; tmux `send-keys -t PANE Enter`; wezterm
    `send-text --no-paste --pane-id ID` with `\r` as its text. The
    exact spellings of the kitty and wezterm flags are confirmed from
    `kitten @ send-text --help` and `wezterm cli send-text --help`
    while building, and the zellij markers on a real zellij (⚠️ 3 of
    the milestone).
  * Tests: stubs named `kitten`, `zellij`, `tmux` and `wezterm` in a
    temp directory first on `PATH`, each appending its arguments and
    its stdin to a file (as `crates/codeless/tests/external_policy.rs`
    does for the URL program), run through `serve --headless` and
    `codeless ctl user.send_zellij text=… --wait`, or an in-process
    `Session` with `wait_job`. The real-tmux check is an ignored
    test beside `crates/codeless/tests/mux_smoke.rs`, run by `cargo
    xtask mux-smoke`: a private server (`-S`, `-f`), a pane that
    turns bracketed paste on and runs `cat -v` (`printf
    '\033[?2004h'; cat -v`), the adapter, then `capture-pane -p`
    shows the body between `^[[200~` and `^[[201~`. The orchestrator
    runs it before merging.
* **What the story got wrong or left open.**
  * "Four scripts under `scripts/send/`, shipped in the default
    config": built in (milestone, question 1). `stdin = "selection"`
    and `stdout = "ignore"` were the declaration's; the body is now
    the `text` parameter, and what the tool prints is the job's
    result.
  * Bracketed paste per tool and the `--` before a body on a command
    line were not said; both are above.
  * "An adapter with no configured target reports 1004": holds, and
    is the only behaviour with no target; zellij's "focused pane"
    default is never used.
  * The timeout: 10 s, fixed; a hung tool is killed as a timed-out
    user command is (1005 `user.timeout`).
* **Files touched:** `crates/codeless-ext/src/send.rs` (new),
  `lib.rs`, `crates/codeless-config/src/file.rs` (the reserved
  table), `crates/codeless-core/src/commands/send.rs` (new),
  `commands/mod.rs`, `commands/config.rs` (reload), tests under
  `crates/codeless-ext/`, `crates/codeless-core/tests/` and
  `crates/codeless/tests/` (the ignored tmux test among them),
  `docs/configuration.md` (a section "Sending to a terminal": the
  table, the four tools, how a pane is named per tool, what submit
  does, kitty's prerequisites), `docs/research/external-scripting.md`
  (the tmux marker, once confirmed).
* **Split roles:** none; the orchestrator reviews the diff for the
  security notes (the body never split, the target never from a
  document).
* **Points:** 5 (unchanged).
* **Model:** sonnet.

## Acceptance criteria

- [ ] With `[send.zellij] pane_id = "terminal_3"`, `codeless ctl
      user.send_zellij text="hi there"` against a stub `zellij` makes
      three calls in order: `action write --pane-id terminal_3 27 91
      50 48 48 126`, `action write-chars --pane-id terminal_3 -- hi
      there` (the body one argument, after `--`, so a body that
      starts with `-` is text), `action write --pane-id terminal_3 27
      91 50 48 49 126`; and nothing more.
- [ ] With `[send.kitty] match = "title:^claude"`, the stub `kitten`
      is called as `@ send-text --match title:^claude --stdin` with
      the body on its stdin, byte for byte.
- [ ] With `[send.tmux] pane = "%3"`, the stub `tmux` sees
      `load-buffer -b codeless -` with the body on stdin, then
      `paste-buffer -p -d -b codeless -t %3`; and an ignored test
      against a real tmux server shows the body between the paste
      markers in a pane that has bracketed paste on, which confirms
      the flags the research marked unverified.
- [ ] With `[send.wezterm] pane_id = 7`, the stub `wezterm` is called
      as `cli send-text --pane-id 7` with the body on stdin.
- [ ] With `submit = false` (the default) no call follows the body,
      for all four; with `submit = true` one does, carrying `\r` (or
      `Enter`, or the byte 13) in the tool's form, for all four.
- [ ] A tool with no `[send.<tool>]` section, or one without its
      target field, reports error 1004 `send.no_target` and starts
      nothing; a tool that is not on `PATH` reports ext 1's 1004
      `user.program_missing`.
- [ ] A target changed in the user file takes effect after
      `config.reload`; a `[send.zellij]` with `submit = "later"` is a
      configuration issue naming the file and the line.

## Execution notes

* **Crates:** codeless-ext, codeless-config (the reserved table),
  codeless-core.
* **Commands:** adds user.send_kitty, user.send_zellij, user.send_tmux,
  user.send_wezterm.
* **Depends on:** ext/milestone-1 (user-commands); ext/milestone-2's
  open-in-editor (the composed entry point).
* **Model:** sonnet.
