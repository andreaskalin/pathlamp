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

- [x] With such a console and no `TERM`: colour, mouse, alternate screen, title and
      Unicode frames, and the queries are sent; `pathlamp caps` says where each is from.
- [x] Without one, and on Linux, macOS and WSL, nothing changes.
- [x] `docs/terminal-setup.md` has Windows Terminal.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-term, pathlamp. **Split roles** (P100).
* **Red on Windows:** a test that runs only there is shown to fail by a run of the
  `windows` job on the red commit; `xtask red` on Linux covers the platform-free ones.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

* Stubs: `pathlamp_term::detect_on(env, overrides, vt_console)` (`detect` is it with
  `false`, its callers unchanged), `query::asks_on(term, vt_console)`, and
  `pathlamp_platform::tty::vt_console()`. `term_commands::detected` and the viewer's
  arming of the queries are to use them.
* Red on every system (`red:`): `crates/pathlamp-term/tests/windows_caps.rs`. Guards:
  `windows_caps_unchanged.rs` there and `crates/pathlamp-platform/tests/vt_console.rs`.
* Red on Windows only (`red:`): `crates/pathlamp/tests/windows_caps.rs` (`pathlamp caps`
  in a pseudo-console), one test in `crates/pathlamp-platform/tests/console_modes.rs`
  (`vt_console` is true and the modes stay), and in `windows_viewer.rs` the test of
  `term.caps` over the control pipe (the queries are sent).
* With the console and no `TERM`: what an xterm-like `TERM` gives, and colour `rgb`,
  Unicode glyphs and `utf8`. A locale the reader set still decides the glyphs.
* What Windows Terminal draws, from the releases of microsoft/terminal
  (`https://github.com/microsoft/terminal/releases/tag/v<version>`):
  * strikethrough: 1.3.2382.0, "support for SGR 9, crossed out" (#7143);
  * OSC 8: 1.4.2652.0, "Applications can now generate hyperlinks";
  * italics: 1.6.10272.0, "SGR 3 is now supported" (#8580);
  * curly, dotted and coloured underlines: 1.19.10292.0 (#16097, #16444);
  * OSC 52 writes: 1.2.2022.0 (#5823); DA1 lists 52 from 1.22.11751.0, while the
    profile's `compatibility.allowOSC52` allows it (#19034, #18449);
  * synchronised output: 1.24.2372.0, in 1.23 from 1.23.20211.0 (#18826, #18833).
* So `WT_SESSION` (there since 0.8, it tells no version) gives italics, strikethrough
  and OSC 8, all in every Windows Terminal of the last five years. The underline is
  `single` (curly came late), OSC 52 and synchronised output are left to DA1 and
  DECRPM, which the existing code reads.
* XTVERSION has no handler in the sources (main), so no reply names the terminal.
* The title (OSC 2) works; the sources' `WindowManipulation` has no title stack, so
  the title pathlamp sets may stay after it has ended. Not tested.
* `pathlamp render` on a console writes sequences without switching virtual terminal
  processing on (today with 16 colours, then with `rgb`). No test here covers it.

## Implementer's notes

* `detect_on` is now the function and `detect` is it without a console. The console
  counts only while `TERM` is unset or empty; `NO_COLOR`, `COLORTERM` and a locale win.
* `tty::vt_console` turns the output's sequences on and back, once per process; the
  input's mode is not touched, since a shell may be reading. Its logic,
  `console::processes_sequences`, is tested on every system.
* Printing in styles (`render`, `-F`, several files): `render::output_depth` holds
  `tty::output_sequences` while it prints. Only that output has sequences: `caps`, `run`,
  `ctl`, `--help` and all errors are sanitised text or JSON. It is standard output's own
  console that is asked, so a pipe or a file is written as before and the console left alone.
* The mode comes back by a drop, a panic, and by a handler on Ctrl-C, Ctrl-Break and the
  console closing, which would end the process without a drop. A write under way at that
  moment may still show a sequence as text.
* A console that refuses gets plain text, also with `--color=always`. The refusal is
  tested with a console of our own only; there is no such console to test with.
* Tests, Windows only: `crates/pathlamp-platform/tests/output_sequences.rs`,
  `crates/pathlamp/tests/windows_output.rs`.

**Verified (orchestrator, 2026-12-24):** every red commit fails: seven by `xtask red` on
Linux, the ones that only Windows can show in runs 51660613076, 51663552025, 51665767658,
51665771375, 51665776057 and 51673421755. All tests of the console, the capabilities and
the viewer pass on GitHub's Windows (run 51665763716). Full `xtask ci` passed on Linux
(950 groups of tests). On an Intel Mac the tests of pathlamp-platform, pathlamp-term and
pathlamp-ptytest and the binary's terminal tests passed, 634 (run 51673401290). The
orchestrator read the diffs; no other review. One writer and one implementer had two
stories at a time, in one branch, since they had to be merged together.
