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

## Acceptance criteria

- [ ] In a VTE terminal, told by the environment or by the reply, a copy that would go
      by OSC 52 is refused, and the message says why and what to do instead.
- [ ] A VTE whose DA1 lists 52, and an override, copy as today. So does an xterm that
      is not known to be VTE.
- [ ] `docs/terminal-setup.md` says what happens now.

## Execution notes

* **Crates:** pathlamp-term, pathlamp. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). After vte-terminals.
