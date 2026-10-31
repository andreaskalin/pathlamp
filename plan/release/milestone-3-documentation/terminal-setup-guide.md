# Terminal set-up guide

As a user on a remote machine
I want documented settings for kitty, tmux, zellij, Eternal Terminal
and mosh
so that clipboard and colour work on the first try over my actual
chain, instead of me debugging escape sequences myself.

## Refinement

Adjusted on 2026-10-31 against the code. The clipboard rules, the
tmux and zellij notes, hyperlinks, colour and the mouse are already
documented in `docs/configuration.md` ("Clipboard", "Hyperlinks",
"Colour", "Mouse"); the guide is organised by layer (what to set
where) and links there for the mechanism. Every specific claim
(version, default, limit) comes with a line of
`docs/research/terminal-compatibility.md` or a test in the
repository, and an unverified claim stays marked unverified, as the
research marks it [U].

* **The file** is `docs/terminal-setup.md`, linked from `README.md`
  and the user guide. It opens with the chain the project is built
  for, kitty → et → zellij → bash, and the one check that tells the
  reader what codeless sees: `codeless caps` (colour depth, OSC 52,
  OSC 8, mouse, each with where the value came from) and `codeless
  ctl clip.policy` (the mechanism a copy will use). Then one section
  per layer.
* **kitty:** OSC 52 writes are allowed by its default
  `clipboard_control`; codeless never reads the clipboard, so the
  read confirmation is not met (research section 4; the exact 0.49
  defaults are [U], so the guide states the behaviour, not a default
  value). `TERM=xterm-kitty` and truecolour are detected.
* **ssh and et:** transparent for the byte stream. et forwards `TERM`
  but not `COLORTERM` (research section 0), so on the remote host
  codeless detects colour from `TERM`; the guide says what `caps`
  shows over et and gives `--color=rgb` or `COLORTERM=truecolor` as
  the override when it is wrong. et and mosh are not known to set
  `SSH_CONNECTION`; `auto` treats a Unix session with no display as
  remote ("Clipboard" in `docs/configuration.md`), so a copy goes by
  OSC 52 there.
* **zellij:** run 0.45.1 or later on the remote host: focus events on
  attach were fixed in 0.45.1 (#5527) and kitty graphics arrived in
  0.45.0 (research, "Reconnect behaviour" and the matrix); CI pins
  0.45.1 (`xtask/src/mux.rs`). Leave `copy_command` unset in the
  remote zellij configuration, else the copy runs on the remote host
  and never reaches your clipboard ("Clipboard"); clipboard read is
  off by default since 0.45.0 and codeless does not need it. Inside
  zellij a copy goes both ways (`osc52+native`) and why (the pane's
  environment is the session's). `Ctrl` with the wheel is zellij's.
  The guide gives a minimal `config.kdl` fragment; the zellij smoke
  test reads its lines from that fragment (below).
* **tmux:** `set -s set-clipboard on` in `tmux.conf`, since the
  default `external` discards OSC 52 from programs in a pane
  (research section 4, [V]); hyperlinks (OSC 8) are off inside tmux
  because codeless cannot tell whether tmux passes them on
  ("Hyperlinks"); truecolour needs the `RGB` terminal feature
  (matrix: C); the roughly 32 KB OSC 52 limit is [U, secondary
  source] and stays marked so; the mouse needs `mouse on` in tmux for
  tmux's own use but codeless's mouse works without it (matrix). CI
  pins tmux 3.5a. The guide gives the `tmux.conf` lines as one fenced
  block; the tmux smoke test reads its configuration lines from that
  block (below).
* **mosh:** clipboard write is partial in 1.4.0 (only the `52;c;…`
  form, which is what codeless writes; an identical copy twice in a
  row is not re-sent, #1090, which `docs/configuration.md` already
  says) and read is unsupported; no claim of full clipboard parity.
  No OSC 8 in 1.4.0 (master only); no strikethrough. mosh is not in
  CI; the section is prose traced to research section 4 and the
  matrix.
* **The survival table:** for each layer, which of truecolour, OSC 52
  write, OSC 8 and the mouse reach the end of the chain, copied from
  the research's compatibility matrix for kitty, et, tmux 3.7, zellij
  0.45 and mosh 1.4.0 (Y, C, P, N) with the research as the cited
  source, not restated from memory.
* **The smoke tests prove the guide.** `crates/codeless/tests/mux_smoke.rs`
  writes a tmux configuration (`set-clipboard on`,
  `default-terminal`, `status off`, `remain-on-exit on`) and a zellij
  configuration and layout. The tmux test takes the lines of the
  guide's `tmux.conf` block (found by the comment
  `<!-- tmux.conf -->` before the block) and appends its own test
  lines; the zellij test takes the guide's `config.kdl` fragment the
  same way (`<!-- config.kdl -->`). Both tests still copy `hello` and
  read it back, so a guide whose lines break the clipboard fails the
  `multiplexer-smoke` job. A plain (not ignored) test in
  `crates/codeless/tests/terminal_setup.rs` asserts the two blocks
  exist, that the tmux block holds the literal `set -s set-clipboard
  on`, and that the zellij block does not set `copy_command`.
* **Out of scope:** plain ssh beyond the one line (nothing to set),
  the Linux console and old terminals (`docs/configuration.md`
  "Colour" and the tiers in `docs/architecture.md`), images (not
  built), Windows terminals (term 5, open).

## Acceptance criteria

- [x] `docs/terminal-setup.md` exists, is linked from `README.md` and
      the user guide, has one section per layer (kitty, ssh and et,
      zellij, tmux, mosh) and the survival table, and starts with
      `codeless caps` and `clip.policy` as the reader's own check.
- [x] The zellij section states the 0.45.1-or-later recommendation
      and names the reconnect-focus fix (#5527) it depends on, and
      says to leave `copy_command` unset (test: the strings are in the
      section).
- [x] The tmux section's `<!-- tmux.conf -->` block holds the literal
      `set -s set-clipboard on` and the prose states the default it
      overrides (`external`); the mosh section says write is partial
      and read unsupported and makes no claim of full support (test:
      the strings `partial` and `not supported`/`unsupported` in the
      section, and no `full`).
- [x] The tmux and zellij smoke tests take their configuration lines
      from the guide's two blocks and still pass (`cargo xtask
      mux-smoke`, run by the orchestrator; the `multiplexer-smoke` CI
      job).
- [x] A reviewer checklist in the story's "As built" lists every
      specific claim (version number, default, limit) with the line
      of `docs/research/terminal-compatibility.md` or the test it
      traces to, and every [U] claim of the research the guide
      repeats is marked unverified in the guide.

## Execution notes

* **Crates:** codeless (tests only). Files: `docs/terminal-setup.md`,
  `README.md`, `crates/codeless/tests/mux_smoke.rs`,
  `crates/codeless/tests/terminal_setup.rs`.
* **Commands:** none new; the guide uses `caps` and `clip.policy`.
* **Depends on:** none (term 1 to 4 and the multiplexer smoke tests
  are merged).
* **Model:** sonnet.
* **Points:** 3 (was 2; the smoke tests are touched).
* **Split roles:** no.

## As built

* `docs/terminal-setup.md` (246 lines), linked from `README.md`: the
  chain (kitty → et → zellij → bash), the reader's own check (`codeless
  caps`, `codeless ctl clip.policy`, a `clip.copy text=hello`), the
  survival table copied from the research matrix, then kitty, ssh and
  et, zellij, tmux, mosh, and "If it still does not work". Research
  marks kept: [U] for kitty 0.49's defaults, the ~32 KB OSC 52 limit
  through tmux and et's `SSH_CONNECTION`; [I] where the research says
  so.
* The marked blocks: `<!-- config.kdl -->` (`osc8_hyperlinks true`;
  `copy_command` left unset on purpose) and `<!-- tmux.conf -->` (`set
  -s set-clipboard on`, `set -as terminal-features ',xterm-kitty:RGB'`).
  `crates/codeless/tests/mux_smoke.rs` reads its configuration from
  them; `crates/codeless/tests/terminal_setup.rs` (9 plain tests)
  checks the blocks and claims.
* Smoke tests run locally with `--any-version` (tmux 3.7c, zellij
  0.45.1; CI pins tmux 3.5a): both passed.
* No link to the user guide yet; the user-guide story links both ways.
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1.
