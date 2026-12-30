# Milestone 6 — Platforms after 0.2.0

Goal: what the reviews of the Windows viewer and the first use on
macOS found, and 0.2.0 did not wait for.

Phase: 5
Depends on: term/milestone-5.

Demo: on Windows, ending a program that pathlamp started ends what it
started too.

⚠️ Andreas: windows-file-links waits for his choice between a question
in a dialog and an option (P115), and for his try in Windows Terminal.

⚠️ Andreas: putty-recognised needs a try in a real PuTTY.

Moved from milestone 5 on 2026-12-26, when 0.2 was closed. New findings
about terminals and platforms go here.

## Stories

* [ ] [A link on the disk does not lead a listing to somebody's server](milestone-6-after-0-2/no-contact-through-links.md) — 3 pts (found 2026-12-25; security; split roles)
* [x] [Every line on the socket is escaped](milestone-6-after-0-2/socket-answers-escaped.md) — 2 pts (found 2026-12-29; security, low; in 0.3; split roles)
* [x] [A session's name cannot move the terminal in a message](milestone-6-after-0-2/session-name-in-messages.md) — 1 pt (found 2026-12-30 by the review of socket-answers-escaped; security, low; split roles)
* [ ] [A panic outside the viewer is written as plain text](milestone-6-after-0-2/panic-text-is-plain.md) — 1 pt (found 2026-12-30 by the review of session-name-in-messages; security, low; split roles)
* [ ] [Links to files work in Windows Terminal](milestone-6-after-0-2/windows-file-links.md) — 2 pts (found 2026-12-25 by the review of the Windows viewer; after 0.2.0, P115; after windows-open-runs-nothing; split roles)
* [ ] [A program ended on Windows takes what it started with it](milestone-6-after-0-2/windows-ends-the-whole-tree.md) — 3 pts (found 2026-12-25 by windows-programs-found; split roles)
* [ ] [A device's name typed as a file is a file, or is not there](milestone-6-after-0-2/windows-device-names-typed.md) — 1 pt (found 2026-12-25 by windows-plain-paths; split roles)
* [ ] [An emoji the terminal draws at another width does not shift the row](milestone-6-after-0-2/disputed-width-in-a-row.md) — 2 pts (seen 2026-12-25 in Apple's Terminal; split roles)
* [ ] [A terminal taken half way is given back](milestone-6-after-0-2/lifecycle-half-entered.md) — 3 pts (found 2026-12-25 by the review of the Windows viewer; split roles)
* [ ] [PuTTY is recognised, and a copy there does not claim to have worked](milestone-6-after-0-2/putty-recognised.md) — 2 pts (Andreas 2026-12-30; needs a try in a real PuTTY)

Total: 20 pts
