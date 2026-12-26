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

* **Tried by Andreas, 2026-12-24,** Ptyxis on Arch Linux, pathlamp 0.1.0 from
  crates.io: `TERM=xterm-256color`, `VTE_VERSION=8403`; `caps` says `color: rgb (env)`,
  `mouse`, `title`, `bracketed_paste` true, and `italic`, `strikethrough`, `osc8`,
  `osc52`, `synchronized_output` false by default, `underline: single (env)`. Written
  by hand there, italics are italic, struck text is struck, and an OSC 8 link has a
  dotted underline.
* Settled by the orchestrator: `VTE_VERSION` counts when `TERM` is `xterm` or
  `xterm-*` but not a terminal known by its own name, and no multiplexer is found. It
  is a number, major times 100 and minor (`8403` is 0.84.3): anything else is ignored.
  From 0.52 on (2018) italics, strikethrough, curly underline and OSC 8; an older one
  is a plain xterm as today. The reply `VTE(…)` to XTVERSION says the same where the
  variable is missing, as over ssh. An option set by the reader wins over both.

## Acceptance criteria

- [x] With a VTE terminal, by the environment and by the reply, `italic`,
      `strikethrough`, `osc8` and the underline are what VTE has from that version on;
      `caps` says where each came from.
- [x] In tmux, screen and zellij, and in kitty started from a VTE shell, nothing
      changes by `VTE_VERSION`.
- [x] A forged reply changes nothing but these, and its text never reaches the
      terminal.
- [x] `docs/terminal-setup.md` has Ptyxis and GNOME Terminal: what works, copying over
      ssh, shift with the mouse.
- [ ] ⚠️ Tried in Ptyxis (Andreas or his brother).

## Execution notes

* **Crates:** pathlamp-term. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

* Tests: `crates/pathlamp-term/tests/vte.rs` (detection and the reply) and
  `crates/pathlamp/tests/vte.rs` (`caps` and the viewer in a PTY).
* The reply is `VTE(n)` with `n` the same number as `VTE_VERSION`, major times
  10000, minor times 100 and micro (`8403` is 0.84.3, `5200` is 0.52.0): VTE's
  `src/vteseq.cc` (`XTERM_VERSION`) and `firmware_version` in
  `src/vteinternal.hh`. The 0.52.2 source has no `XTERM_VERSION` there, so the
  oldest versions can only be told by the variable.
* Pinned: a value is digits only; the reply's name is exactly `VTE`, at the start;
  the reply changes the four fields only, not the colour depth.
* Not pinned: a reply inside a multiplexer or a terminal known by its own name; the
  source when both the variable and the reply say VTE; `+8403`, lower case `vte`, an
  unclosed `VTE(8403`.
* screen (`STY`) is not a multiplexer to `detect` today (only `TMUX` and `ZELLIJ`),
  so the VTE rule has to look at `STY` itself.
* The test helper `common::isolate` does not remove `VTE_VERSION`: once it counts, a
  test run in a VTE terminal that keeps the outer environment and sets `TERM` to an
  xterm sees it. Adding the variable to the list there would close that.

## Settled by the orchestrator after the tests (2026-12-24)

* The number is `(major * 100 + minor) * 100 + micro`: 5200 is 0.52.0.
* The reply counts where the variable would: not in tmux, screen or zellij, and not
  for a terminal known by its own name. Red tests for that are the implementer's.
  screen is told by `STY`, which `detect` does not know yet: only for this rule.
* When both say VTE the source is the environment.
* The reply does not change the colour depth here. (Over ssh a VTE terminal has 256
  colours unless `COLORTERM` is passed on, as today.)
* `VTE_VERSION` is added to what `common::isolate` in `crates/pathlamp/tests` removes.

## Implementer's notes

* Order, for `italic`, `strikethrough`, `osc8` and the underline: the reader's
  option; `VTE_VERSION` (source `env`); the reply `VTE(n)` (source `query`); what
  `TERM` says, as before. Both VTE sources count only with a `TERM` of `xterm` or
  `xterm-*` that is not in the allow-list, and with none of `TMUX`, `ZELLIJ` and
  `STY` set. `n` is digits only, from 5200 on.
* The query engine sees no environment, so `detect` leaves the answer to "may this be
  VTE" in a private field of `CapsReport`. It is not serialised and not in the schema:
  `term.caps` has the same shape as before.
* **`pathlamp caps` never asks the terminal** (it is `detect` alone, as before), so
  over ssh it says a plain xterm; the viewer's `term.caps` says `query`. The same
  goes for output without a viewer (`pathlamp render`, `-F` that prints).
* **A copy over ssh does not say that it cannot be made.** `osc52` stays `false` with
  the source `default`, as the tests pin, and the copy is refused only for a `false`
  from `env`; so the sequence is sent and reported as copied. The guide says so.
* Not handled: another terminal that calls itself `xterm-256color` (WezTerm by
  default, Konsole, xterm) started from a shell in a VTE terminal inherits
  `VTE_VERSION` and is taken for VTE.
* Read in VTE's source: OSC 52 ignored, shift with a drag and with the right button
  (0.84.3), the styles of underline (0.52.0). Nothing was tried in a real terminal
  for this.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 3 of 3, and the full
`xtask ci` passed, on `9375edb7`; `main` had only plan text beside it. The orchestrator
read the diff. `pathlamp caps` does not ask the terminal, so the reply is seen in
`term.caps` of a running viewer only. Merged with the last criterion open: the story is
ticked when somebody has tried it in Ptyxis. The copy that VTE drops is
copy-refused-in-vte.
