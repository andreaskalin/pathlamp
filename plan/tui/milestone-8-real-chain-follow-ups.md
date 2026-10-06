# Milestone 8 — Real-chain follow-ups

Goal: fix what Andreas found running the keys 2 check on the real
chain (2026-10-05): one consistent rule for opening, leaving and
closing panes, `enter` in a directory shown in the document area,
opening a directory from the command line, and paragraphs that use
the full width.

Phase: 3
Depends on: tui/milestone-3, keys/milestone-2.

Demo: in the vi profile, `g h`, `j`, `enter`, `g h` picks an earlier
place and closes the history pane; `t`, `esc` leaves the table of
contents open with focus on the document; `t` closes it; `f` and the
label of a directory link, then `j` and `enter`, open an entry of that
directory. `codeless plan/` opens the listing. A paragraph wrapped at
72 columns fills a wide terminal.

## Design notes (apply to all stories)

* `docs/decisions.md`, P32 and P33.

## Stories

* [x] [One rule for pane keys](milestone-8-real-chain-follow-ups/pane-keys.md) — 3 pts
* [x] [Enter in a directory document](milestone-8-real-chain-follow-ups/directory-enter.md) — 2 pts
* [x] [Opening a directory](milestone-8-real-chain-follow-ups/open-directory.md) — 3 pts
* [ ] [Paragraphs use the full width](milestone-8-real-chain-follow-ups/join-soft-breaks.md) — 3 pts

Total: 11 pts
