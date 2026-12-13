# Milestone 3 — Clipboard and hyperlinks

Goal: copying text works over the whole chain, from the remote host
to the local clipboard, choosing the right mechanism automatically and
falling back sensibly when it cannot.

Phase: 3
Depends on: term/milestone-2.

Demo: on the remote host inside zellij,
`pathlamp ctl clip.copy text="hello"`; paste locally in kitty.

⚠️ Andreas runs the checklist below on the real chain.

## Acceptance on the real chain

Manual acceptance checklist (on kitty → et → zellij → bash):

- [x] `clip.copy` of a short text arrives in the local clipboard.
- [x] `clip.copy` of 70 KB of text arrives whole.
- [x] `clip.copy` above the size cap reports that it refused or
      truncated.
- [x] The same through tmux with `set-clipboard on`, and through
      mosh.
- [x] Inside et, `env | grep -E 'SSH|DISPLAY'`: does et set
      `SSH_CONNECTION` or `SSH_TTY`? `pathlamp ctl clip.policy`
      there reports `osc52` as the mechanism in effect
      (clipboard-policy).

Run by Andreas 2026-10-11 (kitty → et → zellij, et to the same
machine): et sets `SSH_CONNECTION` and `SSH_CLIENT`, not `SSH_TTY`,
and no `DISPLAY`; `clip.policy` reports `osc52` under `auto`. `hello`
pasted; 70 000 bytes arrived (`DISPLAY=:0 xclip -o -selection
clipboard | wc -c`). 200 000 bytes as a `text=` argument is refused
by the shell (one argument holds at most 128 KiB on Linux): the cap
is checked through `ctl --batch`, with the text on stdin.
Above the cap: refused with `clip.too_large` (200 000 bytes, at most
74 994) and the clipboard left as it was; with `truncate=true`,
`{"bytes":74994,"truncated":true}` and 74 994 bytes arrived. **Found
2026-10-13**, the zellij session started locally on the remote
desktop and attached from the laptop over et: `y` copied to the
desktop's clipboard (`auto` saw the session's `DISPLAY=:0` and no
ssh variables); story clipboard-in-a-multiplexer, with its own
real-chain check:

- [ ] kitty → et → zellij started locally on the remote → `y` →
      paste on the laptop; sitting at the desktop in the same
      session → paste there; `clip.policy` in the pane reports
      `osc52+native`.

mosh
1.4.0 (`mosh localhost`, viewer and `ctl` in two mosh windows): a
copy arrives. A second copy of the same text in one mosh session does
not: mosh does not pass on a copy identical to its last one (mosh
issue 1090), which looked like a failure at first; raw OSC 52 with
either terminator, and from the alternate screen, pass. tmux with
`set-clipboard on`: arrives. In `docs/configuration.md`.

## Design notes (apply to all stories)

* Always emit OSC 52 with an explicit `c` selection. mosh drops an
  empty selection parameter.
* Cap at about 74 KB of text and tell the user when refusing or
  truncating.
* zellij decodes and re-emits OSC 52; the payload must be valid
  UTF-8. If `copy_command` is set in the remote zellij configuration
  it runs on the remote host and is useless; say so in the
  documentation.
* tmux discards OSC 52 from pane programs unless `set-clipboard on`.
* One clipboard path at a time; double writes race. Amended by P51
  (2026-10-13): inside a multiplexer `auto` writes both ways, OSC 52
  and the native program, with one and the same text, so the race is
  harmless there; the named mechanisms stay single.
* Policy: `clipboard = auto | osc52 | native | osc52+native |
  command:<cmd> | off`. `auto` uses OSC 52 in a remote session and
  the native clipboard locally; inside a multiplexer, where the
  environment is the session's start and not the reader, both
  (clipboard-in-a-multiplexer).
* Remote detection must not rely on `SSH_CONNECTION` alone: whether
  Eternal Terminal sets it is unverified. Verifying it is part of the
  policy story.
* Native clipboard through external commands (`wl-copy`, `xclip`,
  `xsel`, `pbcopy`, `clip.exe`), not a linked library.

## Stories

* [x] [Copying through the terminal](milestone-3-clipboard-hyperlinks/osc52.md) — 5 pts
* [x] [Clipboard policy](milestone-3-clipboard-hyperlinks/clipboard-policy.md) — 3 pts
* [x] [Native clipboard](milestone-3-clipboard-hyperlinks/native-clipboard.md) — 3 pts
* [x] [Terminal hyperlinks](milestone-3-clipboard-hyperlinks/hyperlinks.md) — 2 pts
* [x] [External URL policy](milestone-3-clipboard-hyperlinks/external-url-policy.md) — 3 pts
* [x] [Copying from inside a multiplexer goes both ways](milestone-3-clipboard-hyperlinks/clipboard-in-a-multiplexer.md) — 5 pts (from the real chain, 2026-10-13)

Total: 21 pts
