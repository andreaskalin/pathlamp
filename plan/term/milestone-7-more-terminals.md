# Milestone 7 — More terminals

Goal: PuTTY, links in Windows Terminal, terminals that change their
colours while pathlamp runs, and small faults on Windows and in Apple's
Terminal that 0.3 did not wait for (P138).

Phase: 9 (0.7: Andreas, 2026-12-31, P136)
Depends on: term/milestone-6; after 0.6.

Demo: over ssh from PuTTY, `y` says that the copy cannot be taken and
what to do instead. On Windows, ending a program that pathlamp started
ends what it started too.

⚠️ Andreas: putty-recognised needs a try in a real PuTTY, on his Windows
laptop.

⚠️ Andreas: windows-file-links waits for his choice between a question
in a dialog and an option (P115), and for his try in Windows Terminal.

## Stories

* [ ] [PuTTY is recognised, and a copy there does not claim to have worked](milestone-7-more-terminals/putty-recognised.md) — 2 pts (Andreas 2026-12-30; needs a try in a real PuTTY)
* [ ] [Links to files work in Windows Terminal](milestone-7-more-terminals/windows-file-links.md) — 2 pts (found 2026-12-25 by the review of the Windows viewer; after 0.2.0, P115; after windows-open-runs-nothing; split roles)
* [ ] [The viewer follows a terminal that changes its colours while it runs](milestone-7-more-terminals/colours-that-change-while-it-runs.md) — 2 pts (from the backlog)
* [ ] [A program ended on Windows takes what it started with it](milestone-7-more-terminals/windows-ends-the-whole-tree.md) — 3 pts (found 2026-12-25 by windows-programs-found; split roles)
* [ ] [A device's name typed as a file is a file, or is not there](milestone-7-more-terminals/windows-device-names-typed.md) — 1 pt (found 2026-12-25 by windows-plain-paths; split roles)
* [ ] [An emoji the terminal draws at another width does not shift the row](milestone-7-more-terminals/disputed-width-in-a-row.md) — 2 pts (seen 2026-12-25 in Apple's Terminal; split roles)
* [ ] [An editor that dies does not leave the shell's terminal raw](milestone-7-more-terminals/killed-editor-leaves-no-raw-terminal.md) — 2 pts (found 2026-12-31 by the review of the system before 0.3; older)
* [ ] [Ctrl-Z does not stop the program that holds the copy](milestone-7-more-terminals/clipboard-program-not-stopped.md) — 1 pts (found 2026-12-31 by the review of the system before 0.3; older)

Total: 15 pts
