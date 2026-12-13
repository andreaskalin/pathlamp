# Git track

Read-only git integration: who last changed a line and when, and what
has changed in the working tree since the last commit. In agentic
coding the second question is the one asked daily — a human reviewing
what an agent just did needs to see the change, not the whole file
again. This track answers both without ever writing to the repository.

It owns one crate, `pathlamp-git`, and the commands in the `git`
namespace, which `docs/command-api.md` already reserves for it
(`Later: sym, lsp, git`). `pathlamp-git` wraps the `git` binary as a
subprocess and turns its output into the same document model every
other track uses, so blame and diff read, scroll, search and select
like any other file. It adds no new document machinery of its own:
`docs/architecture.md` already anticipates the `blame` and `diff`
document kinds.

The track stays separate because git support is optional in a way core
navigation is not: a host with no `git` on `$PATH`, or a file outside
any repository, must keep working exactly as before, just without
blame and diff. Isolating the feature in its own crate makes that
degradation a matter of one capability check rather than something
every other crate has to account for. It also keeps the owner's
original wish — "built-in git, at least annotate" — scoped to a small,
inspectable surface instead of growing into a git client.

Execution order: both milestones are phase 5, after the code track's
first milestone. Blame annotates lines of a file that must already be
viewable and addressable by line before there is anything to annotate.

Design stances:

* **Run git, do not link it.** `git blame --incremental` streams
  results commit by commit, is feature-complete, and honours
  `.git-blame-ignore-revs`, so shelling out beats reimplementing blame.
  This is the explicit recommendation of the research
  (`docs/research/code-intelligence.md`, section 8): "shell out to
  `git blame --incremental` first. It is streaming, feature-complete,
  and honours `.git-blame-ignore-revs`. If git is absent, blame is
  simply unavailable."
* **gix is not ready for this.** The same research note reports that
  `gix-blame`'s own `crate-status.md` still lists rename tracking,
  streaming, progress, interruptibility, worktree changes, ignore-revs
  and shallow history as missing, and quotes a performance figure of
  "up to 30% slower than git" — while the crate's changelog claims
  rename following was added in 0.3.0. The status file and the
  changelog disagree with each other, which is reason enough on its
  own not to build on it yet. Revisit when the two documents agree.
* **Blame and diff are documents.** They get document kinds `blame`
  and `diff`, already named as "later" kinds in
  `docs/architecture.md`. Because every document shares one model,
  history, marks, search and selection all work in a blame or diff
  view without this track writing any of that machinery itself.
* **Read-only.** No staging, no committing, no checkout, matching the
  project-wide rule that no buffer is ever written to disk. Where a
  human wants to act on what they see — stage a hunk, check out a
  revision — the handoff is to an external git client, the same way
  editing hands off to `$EDITOR`.

## Milestones

* [x] **Milestone 1 — Blame** ([milestone-1-blame.md](milestone-1-blame.md)) — 19 pts
  Parses `git blame --incremental`, shows it as a document with a
  gutter of commit, author and age, and opens the commit behind any
  line.
  Demo: blame `src/main.rs`, open the commit of the current line, then
  blame the parent.
* [ ] **Milestone 2 — Review** ([milestone-2-review.md](milestone-2-review.md)) — 32 pts (20 before 2026-12-07: the re-check and status-refresh)
  Lists changed files in the working tree and shows each as a diff
  document, with hunk navigation and gutter change marks in the
  ordinary file view.
  Demo: after an agent has worked, list changed files, open one as a
  diff, and step from hunk to hunk.

Total: 51 pts across 2 milestones.
