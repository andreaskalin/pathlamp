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

## Acceptance criteria

- [ ] `codeless ctl user.send_zellij` with a fake `zellij` stub on
      `$PATH` receives the exact stdin body via `write-chars`, with
      `--pane-id` matching the configured target.
- [ ] The kitty adapter calls `kitten @ send-text` with `--match` set
      from config and `--stdin`, verified against a stub `kitten`
      executable capturing argv.
- [ ] The tmux adapter's `load-buffer`/`paste-buffer` invocation is
      verified against a real tmux server (not a stub) in a black-box
      test, confirming the previously unverified flags behave as
      documented.
- [ ] With `submit = false` (the default), no `\r` is sent after the
      body, verified for at least one adapter.
- [ ] An adapter with no configured target reports error 1004
      (unavailable) rather than sending to the wrong pane.

## Execution notes

* **Crates:** codeless-ext.
* **Commands:** adds user.send_kitty, user.send_zellij, user.send_tmux,
  user.send_wezterm.
* **Depends on:** none.
* **Model:** sonnet.
