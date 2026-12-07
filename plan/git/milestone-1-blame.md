# Milestone 1 — Blame

Goal: see who last changed each line of a file, and follow a line back
through history by opening the commit behind it and then its parent.
This is the first place `codeless-git` and the `git` namespace exist.

Phase: 5
Depends on: code/milestone-1.

Demo:
```
codeless ctl git.blame path=src/main.rs --wait
codeless ctl git.show id=<commit-id-from-blame-gutter> --wait
codeless ctl git.show id=<parent-id-from-that-commit> --wait
```

(`--wait` on the `git.show` lines: every git command is a job, see
Adjusted.)

## Design notes (apply to all stories)

* The commands `git.blame`, `git.show`, `git.status` and `git.diff`
  are the whole `git` namespace for this track. The namespace itself
  is reserved by `docs/command-api.md` (`Later: sym, lsp, git`); no
  other command name in this namespace is introduced without a
  contract change.
* `git.blame` runs `git blame --incremental`, which streams results
  commit by commit rather than line by line. A partial blame document
  is progress, not an error: the view fills in as blocks arrive, and
  the command is a job — the demo's `--wait` waits for the job and
  prints its final result, the way `docs/command-api.md` describes for
  any command whose work can outlast a frame.
* If `git` is not on `$PATH`, or the file is outside a git working
  tree, blame is unavailable and says so with error code 1004
  (unavailable: capability or tool missing) rather than failing
  silently or crashing.
* The gutter shows a short commit id, the author, and the line's age.
  Age is relative ("3 days ago") only as rendered on screen; the
  underlying document carries the absolute committer timestamp, so
  tests that check gutter text fix the clock instead of depending on
  wall time.
* `git.show` renders a commit as a `text`-kind document in this
  milestone: the commit message and the unified diff from `git show`,
  sanitised like any other viewed content. It does not yet parse the
  diff into hunks or highlight it — that arrives with the `diff`
  document kind in milestone 2. The command's name and parameters do
  not change when that richer rendering lands.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-1-blame/notes.md).

## Stories

* [x] [The git crate](milestone-1-blame/git-crate.md) — 1 pt
* [x] [Parsing incremental blame](milestone-1-blame/blame-parser.md) — 5 pts
* [x] [Blame view](milestone-1-blame/blame-view.md) — 6 pts (5 before 2026-11-15)
* [x] [Showing a commit](milestone-1-blame/commit-show.md) — 5 pts (4 before 2026-11-15)
* [x] [git 1's surviving mutants](milestone-1-blame/git-1-mutants.md) — 2 pts (milestone-end mutants, 2026-12-07)

Total: 19 pts (17 before git-1-mutants, 15 before the re-check of 2026-11-15)
