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

- [x] With `old` renamed to `new` and changed, and a directory `old` that has ordinary files, staged ones, or a submodule,
      `git.diff` on `new` shows the rename and the changes of `new`, and nothing of `old/`.
- [x] The change marks of `new` are those of its own changes.
- [x] A rename without such a directory is shown as before.

## Execution notes

* **Crates:** pathlamp-git, pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.

## As built (2026-12-31)

* git is asked for the same diff as before, with its raw entries before the patch (`--patch-with-raw -z`). They name the files byte for byte, in the order of the patch's sections; the sections of other files are left out. When entries and sections do not match up, everything is kept: a file too many is better than a change lost.
* The asked file's name is what git gives (`rev-parse --show-prefix`), so that it is right with `core.worktree` too; a file outside the work tree has "no changes". `diff.relative=false` is given to every git call. It costs one more process, some 1 ms.
* `red` proven for ece54f153 and 188f8e090.
* **Verified:** a fresh review, whose random test compared some 22,000 diffs with git's own sections. It found three faults, now mended: a file renamed and then removed had "no changes"; with prefixes that end in the old name a change was lost; long names with many blanks took seconds. The random test ran again on the mend (15,000 diffs) without a new fault.
* **Known limits:** when git pairs the old name of a file renamed and then removed with another new file, the diff has "no changes". With `diff.autoRefreshIndex=false` the parts of other files can still be shown.
