# Milestone 5 — Tiers and platforms

Goal: work on old terminals and on platforms other than Linux, to the
levels set in `docs/architecture.md`'s support-tier and platform
tables.

Phase: 4
Depends on: term/milestone-2, term/milestone-3, term/milestone-4.

Demo:
```
pathlamp README.md | head            # not a terminal: plain output
TERM=dumb pathlamp README.md         # the same
TERM=vt100 pathlamp README.md        # mono, ASCII glyphs, keyboard only
```

How macOS and Windows are tested is decided (decision D3, answered by
P93 on 2026-12-12): on GitHub's hosted runners, in the `macos` and
`windows` jobs of `.github/workflows/ci.yml`, which release 2's
github-move added. There is no Mac for a runner of our own.

⚠️ Windows was best-effort: build and pass a smoke test. Since P113
(2026-12-24) it gets the interactive viewer, for 0.2.0: Andreas's
try at the checkpoint in windows-viewer went well (2026-12-25).

## Design notes (apply to all stories)

* Tier D: when standard output is not a terminal or `TERM=dumb`,
  behave like `cat` with rendering, no interaction.
* Tier C: Linux console and vt100 class. 16 colours or mono, ASCII or
  basic glyphs, keyboard only, no clipboard or hyperlinks. The Linux
  console maps 256 and 24-bit colour to 16 and simulates italic and
  underline with colour.
* Behaviour on real vt100 hardware is not verified in the research.
  The tests use `TERM=vt100` in the harness and assert on the bytes
  sent: no colour sequences, no mouse modes, no OSC.
* Windows: no SIGTSTP, so the suspend command reports that it is
  unavailable. The control socket is a named pipe; the `interprocess`
  crate (0BSD OR Apache-2.0) abstracts both.
* Multiplexer smoke jobs run the binary inside zellij and tmux in CI
  and assert on the captured screen.

## Known gaps

* **Mouse through a multiplexer is not tested** (multiplexer-smoke, as
  built 2026-10-27): tmux cannot inject a mouse event into a detached
  session (`send-keys -M` only replays a client's own event), and in
  zellij mouse bytes reach the pane only with mouse mode on and
  zellij's own translation. Andreas's demos are the check.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-5-tiers-platforms/notes.md).

## Stories

* [x] [Plain output when not a terminal](milestone-5-tiers-platforms/tier-d.md) — 2 pts
* [x] [Old terminals](milestone-5-tiers-platforms/tier-c.md) — 6 pts
* [x] [zellij and tmux smoke tests](milestone-5-tiers-platforms/multiplexer-smoke.md) — 6 pts
* [x] [The tests stop assuming Linux on macOS](milestone-5-tiers-platforms/macos-test-assumptions.md) — 3 pts (found 2026-12-13, GitHub run 49141697471)
* [x] [The clipboard tests know macOS has pbcopy](milestone-5-tiers-platforms/macos-clipboard-tests.md) — 2 pts (split from macos, 2026-12-16; merged 2026-12-16, ticked 2026-12-17 (run 49880498835))
* [x] [The tests' sockets and homes fit macOS's temporary directory](milestone-5-tiers-platforms/macos-short-temp-paths.md) — 3 pts (split from macos, 2026-12-16; merged 2026-12-16, ticked 2026-12-17 (run 49880498835))
* [x] [The PTY harness on macOS](milestone-5-tiers-platforms/macos-pty-harness.md) — 5 pts (split from macos, 2026-12-16; `user_foreground` added; merged 2026-12-16, ticked 2026-12-17 (run 49880498835))
* [x] [Killing a process group on macOS](milestone-5-tiers-platforms/macos-kill-group.md) — 2 pts (split from macos, 2026-12-16; merged 2026-12-16, ticked 2026-12-17 (run 49880498835))
* [x] [The formatting budget on the macOS and arm64 runners](milestone-5-tiers-platforms/macos-format-budget.md) — 3 pts (split from macos, 2026-12-16; grown 2026-12-17: arm64 619 ms; merged 2026-12-16, ticked 2026-12-19 (five runs, last 50277223886))
* [x] [The terminal wait uses select only where poll fails](milestone-5-tiers-platforms/tty-select-macos-only.md) — 2 pts (found 2026-12-16 by the day's review)
* [x] [The server check says why it refused](milestone-5-tiers-platforms/windows-server-check-message.md) — 1 pt (found 2026-12-16 by the day's review)
* [x] [macOS](milestone-5-tiers-platforms/macos.md) — 3 pts (5 before the split of 2026-12-16; last: the cross-check, piped stdin, the job green)
* [x] [Windows, best effort](milestone-5-tiers-platforms/windows.md) — 4 pts
* [x] [The control socket as a named pipe on Windows](milestone-5-tiers-platforms/windows-pipe.md) — 6 pts (4 before 2026-12-16: the pipe is the owner's only); merged 2026-12-16, ticked 2026-12-17 (run 49880498835)
* [x] [`ctl` on Windows talks only to a pipe its own user serves](milestone-5-tiers-platforms/windows-pipe-server-check.md) — 2 pts (found 2026-12-16 by windows-pipe; run 49870571942)
* [x] [`session.rename` on Windows](milestone-5-tiers-platforms/windows-session-rename.md) — 3 pts (found 2026-12-16 by windows-pipe; merged 2026-12-16, ticked 2026-12-17 (run 49880498835))
* [x] [The Windows console gives its size and goes raw and back](milestone-5-tiers-platforms/windows-console-modes.md) — 3 pts (Andreas, 2026-12-24, P113; before 0.2.0; split roles)
* [x] [Keys, pastes and resizes come from the Windows console](milestone-5-tiers-platforms/windows-console-input.md) — 5 pts (Andreas, 2026-12-24, P113; before 0.2.0; after windows-console-modes; split roles)
* [x] [pathlamp knows what Windows Terminal can do](milestone-5-tiers-platforms/windows-caps.md) — 3 pts (Andreas, 2026-12-24, P113; before 0.2.0; split roles)
* [x] [`pathlamp FILE` opens the viewer on Windows](milestone-5-tiers-platforms/windows-viewer.md) — 5 pts (Andreas, 2026-12-24, P113; before 0.2.0; after windows-console-input and windows-caps; split roles)
* [ ] [The Windows viewer is documented, and its first use mended](milestone-5-tiers-platforms/windows-viewer-tried.md) — 2 pts (Andreas, 2026-12-24, P113; before 0.2.0; after windows-viewer; one agent)
* [x] [Paths on Windows are written as people write them](milestone-5-tiers-platforms/windows-plain-paths.md) — 2 pts (found 2026-12-24 by the first run of the viewer on Windows; before 0.2.0; after windows-viewer; split roles)
* [x] [Ctrl-Break gives the Windows console back](milestone-5-tiers-platforms/windows-ctrl-break.md) — 2 pts (found 2026-12-24 by the implementer of windows-viewer; before 0.2.0; after windows-viewer; split roles)
* [x] [Opening a file on Windows never runs the program beside it](milestone-5-tiers-platforms/windows-open-runs-nothing.md) — 3 pts (found 2026-12-25 by the review of the Windows viewer; security; before 0.2.0; split roles)
* [x] [Programs are found by name on Windows](milestone-5-tiers-platforms/windows-programs-found.md) — 3 pts (found 2026-12-25 by the review of the Windows viewer; before 0.2.0; split roles)
* [x] [Ctrl-C in a program pathlamp started does not end pathlamp on Windows](milestone-5-tiers-platforms/windows-ctrl-c-in-a-program.md) — 2 pts (found 2026-12-25 by the review of the Windows viewer; before 0.2.0; after windows-ctrl-break; split roles)
* [x] [Showing a document contacts no server that it names](milestone-5-tiers-platforms/windows-no-uninvited-contact.md) — 5 pts (found 2026-12-25 by windows-file-links; security; before 0.2.0; split roles)
* [ ] [A link on the disk does not lead a listing to somebody's server](milestone-5-tiers-platforms/no-contact-through-links.md) — 3 pts (found 2026-12-25; security; split roles)
* [x] [A path with two slashes before it is the same document on musl](milestone-5-tiers-platforms/musl-two-slashes.md) — 1 pt (found 2026-12-25 by the `linux-musl` job; before 0.2.0; one agent)
* [x] [On Windows a link to a file is opened by pathlamp, not by the terminal](milestone-5-tiers-platforms/windows-no-file-hyperlinks.md) — 2 pts (Andreas, 2026-12-25, P115; security; before 0.2.0; split roles)
* [x] [`user.open_with` judges the file Windows opens, not only its typed name](milestone-5-tiers-platforms/windows-open-judges-the-file.md) — 2 pts (found 2026-12-25 by the review of windows-no-file-hyperlinks; security; before 0.2.0; split roles)
* [x] [A watch that ends on Windows reads no directory that is not its own](milestone-5-tiers-platforms/notify-closed-handle.md) — 1 pt (found 2026-12-25 by the `windows` job; before 0.2.0; one agent)
* [ ] [Links to files work in Windows Terminal](milestone-5-tiers-platforms/windows-file-links.md) — 2 pts (found 2026-12-25 by the review of the Windows viewer; after 0.2.0, P115; after windows-open-runs-nothing; split roles)
* [x] [A script pathlamp starts on Windows runs nothing from the project](milestone-5-tiers-platforms/windows-cmd-finds-its-own.md) — 2 pts (found 2026-12-25 by windows-programs-found; security; before 0.2.0; split roles)
* [ ] [A program ended on Windows takes what it started with it](milestone-5-tiers-platforms/windows-ends-the-whole-tree.md) — 3 pts (found 2026-12-25 by windows-programs-found; split roles)
* [x] [pathlamp finds its configuration file on Windows](milestone-5-tiers-platforms/windows-config-file.md) — 2 pts (found 2026-12-25; before 0.2.0; split roles)
* [ ] [A device's name typed as a file is a file, or is not there](milestone-5-tiers-platforms/windows-device-names-typed.md) — 1 pt (found 2026-12-25 by windows-plain-paths; split roles)
* [x] [What a terminal prints of a question does not move the screen](milestone-5-tiers-platforms/questions-before-the-frame.md) — 2 pts (found 2026-12-25 by Andreas's brother in Apple's Terminal; before 0.2.0; split roles)
* [ ] [An emoji the terminal draws at another width does not shift the row](milestone-5-tiers-platforms/disputed-width-in-a-row.md) — 2 pts (seen 2026-12-25 in Apple's Terminal; split roles)
* [ ] [A terminal taken half way is given back](milestone-5-tiers-platforms/lifecycle-half-entered.md) — 3 pts (found 2026-12-25 by the review of the Windows viewer; split roles)

Total: 114 pts (113 before notify-closed-handle; 111 before windows-open-judges-the-file; 110 before musl-two-slashes; 108 before windows-no-file-hyperlinks; 100 before windows-no-uninvited-contact and no-contact-through-links; 98 before windows-config-file; 96 before questions-before-the-frame; 95 before lifecycle-half-entered grew; 93 before disputed-width-in-a-row; 92 before windows-device-names-typed; 87 before windows-programs-found's two; 75 before the review of the Windows viewer; 73 before windows-ctrl-break; 71 before windows-plain-paths; 53 before the Windows viewer; 52 before macos-format-budget grew; 49 before the day's review's two; 47 before user_foreground moved to macos-pty-harness; 37 before macos was split; 27 before macos-test-assumptions, 30 before windows-pipe's security, 32 before its two follow-ups)
