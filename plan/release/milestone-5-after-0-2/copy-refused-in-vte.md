# A copy that a VTE terminal drops is not called a copy

As a reader over ssh in Ptyxis or GNOME Terminal
I want to be told that a copy cannot be made
so that I do not paste something old and believe it is what I copied.

## Refinement

* **Found 2026-12-24** by the implementer of vte-terminals; older than it. VTE
  (0.84.3) reads OSC 52 and does nothing with it. `osc52` is false there with the
  source `default`, and `clip.copy` refuses only when the environment says false: so
  the sequence is sent and a copy is reported.
* Now that VTE is recognised, by `VTE_VERSION` and by its reply, that false is known,
  not assumed. The refusal exists already: 1004, `clip.osc52_unsupported`.
* DA1 listing 52 still means that OSC 52 works, for a later VTE that has it (VTE
  issue 2495), and an option set by the reader wins over all.
* To settle before the tests: the source of the false in `term.caps` (two tests of
  vte-terminals pin `default`), and `osc52+native`, where the other leg may work.

* **Settled 2026-12-26:** where the VTE rule counts (not inside a multiplexer, which takes the sequence itself;
  any version of VTE, also one before 0.52), `osc52` is false with the source that told of VTE: `env` for the
  variable, `query` for the reply. The two tests that pin `default` change. `clip.copy` refuses whenever
  `osc52` is false from `env` or `query`; a false from `default` is sent, as now, and an override wins both ways.
  In `osc52+native` the OSC 52 leg is the `failed` entry, as with the console class: the copy succeeds when the
  native one does. The message names the terminal's fault and one way out: `clipboard=native` where there is a
  display, else marking with the mouse and Shift, as `docs/terminal-setup.md` says.

* **Settled after the tests:** the message fits the 52 columns that an 80-column status line leaves beside a long
  path: "the terminal drops copies: set clipboard=native", or without a display "the terminal drops copies:
  use Shift and the mouse". An override of false is sent, as today (nothing can set one but a test).
  `VTE_VERSION=0` is no version.

* **Settled after the implementation:** a terminal started from a shell in a VTE terminal inherits
  `VTE_VERSION`. Its own reply wins: when that names another terminal, the variable says nothing about `osc52`.

## Acceptance criteria

- [x] In a VTE terminal, told by the environment or by the reply, a copy that would go
      by OSC 52 is refused, and the message says why and what to do instead.
- [x] A VTE whose DA1 lists 52, and an override, copy as today. So does an xterm that
      is not known to be VTE.
- [x] `docs/terminal-setup.md` says what happens now.

## Execution notes

* **Crates:** pathlamp-term, pathlamp. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). After vte-terminals.

**As built:** `osc52` is false from `env` or `query` where the terminal is VTE, and `clip.copy` refuses then, with a way out that fits 80 columns. A reply that names another terminal wins over an inherited `VTE_VERSION`.

**Verified 2026-12-27:** 3 red commits proven. Not tried in a real VTE terminal. Full `ci` of the batch at b49e7230 (1,131 test programs), with 0.4's fmt-in-parts; the first run had failed on a test of the send key that did not count a pause, which is mended.
