# Milestone 6 — Platforms after 0.2.0

Goal: what the reviews of the Windows viewer and the first use on
macOS found, and 0.2.0 did not wait for.

Phase: 5
Depends on: term/milestone-5.

Demo: a viewer that fails to start leaves the shell as it was.

Moved from milestone 5 on 2026-12-26, when 0.2 was closed. New findings
about terminals and platforms go to "Bugs to triage" in the
[backlog](../backlog.md) from 2026-12-31 (P147), but for those that 0.3
must have (P138).

## Stories

* [ ] [Opening a document looks through no link to somebody's server](milestone-6-after-0-2/no-contact-through-links.md) — 5 pts (found 2026-12-25; security; split roles)
* [ ] [Listing a directory looks through no link to somebody's server](milestone-6-after-0-2/no-contact-through-links-in-lists.md) — 3 pts (split from it 2026-12-31; security)
* [ ] [git and the watch look through no link to somebody's server](milestone-6-after-0-2/no-contact-through-links-in-git.md) — 3 pts (split from it 2026-12-31; security)
* [x] [Every line on the socket is escaped](milestone-6-after-0-2/socket-answers-escaped.md) — 2 pts (found 2026-12-29; security, low; in 0.3; split roles)
* [x] [A session's name cannot move the terminal in a message](milestone-6-after-0-2/session-name-in-messages.md) — 1 pt (found 2026-12-30 by the review of socket-answers-escaped; security, low; split roles)
* [x] [A panic outside the viewer is written as plain text](milestone-6-after-0-2/panic-text-is-plain.md) — 1 pt (found 2026-12-30 by the review of session-name-in-messages; security, low; split roles)
* [x] [A terminal taken half way is given back](milestone-6-after-0-2/lifecycle-half-entered.md) — 3 pts (found 2026-12-25 by the review of the Windows viewer; split roles)

Total: 18 pts (10 before no-contact-through-links was split in three on 2026-12-31; 16 before 3 stories moved to milestone 7 on 2026-12-31, P138; 20 before windows-file-links and putty-recognised moved to milestone 7)
