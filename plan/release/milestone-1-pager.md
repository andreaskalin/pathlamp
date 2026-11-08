# Milestone 1 — Pager integration

Goal: make codeless usable as `$PAGER`, `MANPAGER` and git's pager —
the everyday role a human reviewing agent output actually reaches for
first — with the command-line conventions `less` users already know,
and fast enough to start that using it never feels like a tax.

Phase: 4
Depends on: markdown/milestone-5, term/milestone-5.

Demo:
```
git log --color | codeless
PAGER=codeless man ls
codeless -F short-file.md         # prints and exits when it fits on one screen
```

## Design notes (apply to all stories)

* Input that already carries colour (ANSI SGR sequences, as `git log
  --color` or `man` produce) is passed through as styles, not
  re-highlighted — the markdown/source highlighting pipeline from
  `markdown/milestone-5` does not run over content that is already
  styled. `docs/research/web-and-navigator-ux.md` (section B3) names
  this as what matters most for `git` and `man` use, alongside `-F`
  and `-R` behaviour.
* Start-up budget: first frame within 50 ms for a file of ordinary
  size, treated as a target to measure rather than a hard cap.
  Highlighting and indexing are lazy — they run after the first frame
  is on screen, not before it.
* Several files on the command line behave like `less`'s `:n`/`:p`:
  next file and previous file, not one document containing all of
  them concatenated.
* When stdout is not a tty, or `TERM=dumb`, codeless behaves like
  `cat` (`docs/architecture.md`, terminal support tier D) — this
  applies here because a pager is frequently the end of a pipe.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-1-pager/notes.md).

## Stories

Adjusted against the code on 2026-10-19 (each story file has an
"Adjusted" section): the alternate screen split out of pager-mode,
`-R` made inert, `+G` and the list of files spelled out, the bench
given two thresholds. In dependency order:

* [x] [Pager mode: the less flags and `-F`](milestone-1-pager/pager-mode.md) — 4 pts
* [x] [Arguments in the manner of less](milestone-1-pager/less-arguments.md) — 4 pts
* [x] [Start-up within budget](milestone-1-pager/startup-budget.md) — 4 pts
* [x] [In place: no alternate screen](milestone-1-pager/alternate-screen.md) — 3 pts
* [x] [In place: the status line goes at quit](milestone-1-pager/clear-status-on-quit.md) — 1 pt (added 2026-10-27, P77)
* [x] [Piped colour stays colour](milestone-1-pager/stream-keeps-colour.md) — 2 pts (from the demo, 2026-10-31)

Total: 18 pts
