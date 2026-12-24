# pathlamp knows what Windows Terminal can do

As a reader in Windows Terminal
I want colours, the mouse and proper frames without setting anything
so that a document looks as it does on Linux.

## Refinement

* Windows sets neither `TERM` nor `LANG`: `detect` assumes nothing then, so there would
  be no colour, no mouse, no alternate screen and ASCII frames, and `query::asks` asks
  the terminal nothing.
* `WT_SESSION` tells Windows Terminal, but is missing when Windows opens it as the
  default terminal, and it leaks into WSL. So the platform says whether there is a
  console that processes virtual terminal sequences, and `detect` gets that as a fact.
* To find out from Microsoft's sources before the tests: italics, strikethrough,
  underline, OSC 8, OSC 52, synchronised output, title, from which version.
* `TERM` set by the reader, `NO_COLOR` and overrides win, as elsewhere.

## Acceptance criteria

- [ ] With such a console and no `TERM`: colour, mouse, alternate screen, title and
      Unicode frames, and the queries are sent; `pathlamp caps` says where each is from.
- [ ] Without one, and on Linux, macOS and WSL, nothing changes.
- [ ] `docs/terminal-setup.md` has Windows Terminal.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-term, pathlamp. **Split roles** (P100).
* **Red on Windows:** a test that runs only there is shown to fail by a run of the
  `windows` job on the red commit; `xtask red` on Linux covers the platform-free ones.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
