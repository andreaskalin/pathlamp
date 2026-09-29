# Changed files

As a reviewer of agent-written code
I want a list of files changed in the working tree
so that I know where to look after an agent has run.

## Refinement

* Adds the `git.status` command: no required parameters, defaulting
  to the working tree the current session's root belongs to. Runs
  `git status --porcelain=v1` (stable, script-friendly format) as a
  subprocess.
* Result is a list of entries, each a path plus a status: added,
  modified, deleted, renamed (with the old path), or untracked.
  Untracked files are included — an agent creating a new file is as
  relevant to review as one editing an existing file.
* This is the layer-1/2 building block the `diff-document` and
  `gutter-marks` stories consume; it does not itself open any file.
* Synchronous: `git status` on an ordinary working tree is fast
  enough to stay well inside the one-frame budget, so no job wrapper.
* If `git` is missing or the session root is outside a working tree,
  returns error code 1004 (`data.kind` `git.unavailable`), the same
  convention as `git.blame`.
* Out of scope: turning an entry into a diff (`diff-document`) and
  any directory-pane presentation — this story only has to make the
  list reachable as data.

## Acceptance criteria

- [ ] `codeless run git.status --wait` against a fixture repository
      with one modified and one untracked file returns both, each
      tagged with its correct status.
- [ ] A renamed file (staged with `git mv`, then a further edit)
      reports both the old and new path.
- [ ] `git.status` on a directory with no changes returns an empty
      list, not an error.
- [ ] `git.status` outside any git repository returns error code
      1004 with `data.kind` `git.unavailable`.
- [ ] Property test: for a fixture repository seeded with a random
      subset of files modified, added and deleted, the set of paths
      `git.status` reports equals the set git itself reports for the
      same tree.

## Execution notes

* **Crates:** codeless-git, codeless-core.
* **Commands:** `git.status` (new).
* **Depends on:** none.
* **Model:** sonnet.
