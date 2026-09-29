# Terminal set-up guide

As a user on a remote machine
I want documented settings for zellij, tmux, mosh and kitty
so that clipboard and colour work on the first try over my actual
chain, instead of me debugging escape sequences myself.

## Refinement

* Zellij: advises running zellij 0.45.1 or later on the remote host —
  where focus-on-attach was fixed (research, "Reconnect behaviour",
  issue #5527) and where images become available ("Y (≥ 0.45.0)" in
  the compatibility matrix); an older zellij is a documented source of
  exactly the stale-focus and missing-image problems this guide heads
  off.
* tmux: documents `set -s set-clipboard on`, since tmux's default
  `set-clipboard` is `external` and silently discards OSC 52 writes
  from a pane application. Notes the roughly 32 KB OSC 52 size limit
  as unverified/secondary-sourced, keeping that qualifier.
* mosh: documents that clipboard write is partial (1.4.0 accepts only
  the `52;c;…` form and drops an empty selection parameter) and read
  is unsupported — no claim of full clipboard parity over mosh.
* kitty: documents that its default `clipboard_control` permits OSC 52
  writes, with reads asking the user for confirmation; the research
  marks the exact 0.49 defaults as unverified, so the guide states the
  general behaviour without inventing a specific default.
* For each terminal/multiplexer, states which of truecolor, OSC 52
  clipboard, OSC 8 links and mouse support "survive" the full chain,
  citing the compatibility matrix rather than restating from memory.
* Out of scope: et and plain ssh, which need no special configuration
  beyond the primary acceptance chain — this guide is the settings a
  user must change, not a restatement of what already works.

## Acceptance criteria

- [ ] The guide states the zellij 0.45.1-or-later recommendation and
      names the specific reconnect-focus fix it depends on.
- [ ] The guide's tmux section includes the literal
      `set -s set-clipboard on` line and states the default it
      overrides.
- [ ] The guide's mosh section states clipboard write is partial and
      read is unsupported, with no claim of full clipboard support
      over mosh.
- [ ] A reviewer checklist confirms every specific claim in the guide
      (version numbers, defaults, size limits) traces to a line in
      `docs/research/terminal-compatibility.md`, with unverified
      claims still marked as such.
- [ ] Following the guide's tmux section on a fixture tmux
      configuration in CI results in `set -s set-clipboard on` present
      in the resulting config file.

## Execution notes

* **Crates:** none (documentation).
* **Commands:** none.
* **Depends on:** none.
* **Model:** sonnet.
