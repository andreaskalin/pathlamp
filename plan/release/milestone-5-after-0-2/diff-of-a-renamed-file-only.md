# The diff of a renamed file shows that file only

As a reader of a change
I want the diff and the marks of a renamed file to be its own
so that no line is called new because of another file.

## Refinement

* **Found 2026-12-27** by the tests of git-runs-nothing-of-a-project; older. For a renamed file `diff_call` gives git the
  old path beside the new one, so that git finds the rename. git takes a path for everything below it too. When
  `old` was renamed to `new` and there is a directory `old` now, `git.diff` on `new` also shows `old/sub`, and
  line 1 of `new` gets an "added" mark that is false.
* Seen with a submodule at `old/sub`; not tried with ordinary files there, which is the first test to write.
* **To settle when it is adjusted:** either the files of git's answer that are not the asked one are left out, by the
  names in it, or git is not asked for them. A pathspec that matches a file but nothing below it is not known.
  The new path can cover others too, when the repository names another work tree (`core.worktree`).

## Acceptance criteria

- [ ] With `old` renamed to `new` and changed, and a directory `old` that has ordinary files, staged ones, or a submodule,
      `git.diff` on `new` shows the rename and the changes of `new`, and nothing of `old/`.
- [ ] The change marks of `new` are those of its own changes.
- [ ] A rename without such a directory is shown as before.

## Execution notes

* **Crates:** pathlamp-git, pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.
