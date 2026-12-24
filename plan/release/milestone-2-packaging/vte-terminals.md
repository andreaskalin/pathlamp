# Ptyxis, GNOME Terminal and other VTE terminals show what they can

As a reader in Ptyxis
I want italics, strikethrough and links
so that a document looks as it does in kitty.

## Refinement

* **Asked by Andreas, 2026-12-24:** his brother uses Ptyxis. It is built on VTE, as
  GNOME Terminal, Tilix and others are, and calls itself `TERM=xterm-256color`, so
  pathlamp takes it for any xterm: `pathlamp caps` says `italic`, `strikethrough` and
  `osc8` false (`Rules::for_term`, `crates/pathlamp-term/src/caps.rs`).
* What tells it: `VTE_VERSION` in the environment (it is not passed on over ssh, and
  it leaks into a multiplexer or another terminal started from a shell there, which
  their own rules must win over), and the reply to XTVERSION, `VTE(version)`, which
  the batch of queries asks for already and nothing reads.
* VTE's source on 2026-12-24 (0.84.3): OSC 52 is parsed and not acted on (issue 2495,
  open), no synchronised output of mode 2026, no kitty keyboard. So `osc52` stays
  false there, and a copy over ssh says why it cannot be made and what to do.
* To find out in a real Ptyxis: what `pathlamp caps` says, italics, strikethrough,
  the styles of underline, links with ctrl and a click, the background query, the
  mouse, and shift with the mouse for the terminal's own selection. From which
  version of VTE each is there.

## Acceptance criteria

- [ ] With a VTE terminal, by the environment and by the reply, `italic`,
      `strikethrough`, `osc8` and the underline are what VTE has from that version on;
      `caps` says where each came from.
- [ ] In tmux, screen and zellij, and in kitty started from a VTE shell, nothing
      changes by `VTE_VERSION`.
- [ ] A forged reply changes nothing but these, and its text never reaches the
      terminal.
- [ ] `docs/terminal-setup.md` has Ptyxis and GNOME Terminal: what works, copying over
      ssh, shift with the mouse.
- [ ] ⚠️ Tried in Ptyxis (Andreas or his brother).

## Execution notes

* **Crates:** pathlamp-term. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
