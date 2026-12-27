# Asking git about a file runs nothing of the project's

As a reader of a repository I have just cloned
I want blame, diff and status to be safe to ask for
so that looking at code cannot run it.

## Refinement

* **Found 2026-12-27** by the review of project-files-looked-at-first, and confirmed by the orchestrator with a harmless
  command; 0.2.0 has it. **Security, first of all.** A directory of a repository can itself have the files of a bare
  repository (`HEAD`, `config`, `objects`, `refs`), which `git clone` brings. git takes it for the repository of a file
  in it, reads its `config`, and runs what that names: a `filter.<name>.clean`, and by the same way others
  (`core.fsmonitor`, which pathlamp sets already, `diff.external`, `textconv`, `core.hooksPath`, `gpg.program`,
  `core.sshCommand`, an alias, a pager).
* **Settled:**
  * Every git that pathlamp starts gets `safe.bareRepository=explicit` (git 2.38 and later). For an older git, and for
    a layout that the option lets through, pathlamp looks itself: git is started only for a repository that is
    found by a `.git` (a directory, or the file of a worktree or a submodule) at or above the file's directory,
    and git is held to that one. Otherwise the answer is that of a file in no repository.
  * What a repository's own config, one that the reader made or `git clone` wrote, says goes on to hold: it is the
    reader's. But nothing that shows text to the reader needs a program: `--no-ext-diff` and `--no-textconv`
    where a command takes them.
  * The reader's own user commands (`user.*`) that run git are theirs.

## Acceptance criteria

- [ ] `git.blame`, `git.diff`, `git.status`, `git.log`, the change marks and every other command or job that starts git run
      no program named by a bare repository inside a clone, whichever of the settings above names it, with the
      file at its root or below; also with a git that does not know `safe.bareRepository`.
- [ ] A worktree, a submodule, a repository whose `.git` is a file or a link of the reader's, a file in a directory below,
      and a bare repository that the reader names by `GIT_DIR` answer as they do now, or the story says why not.
- [ ] A test fails when a new call of git does not go through the one runner.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-git. **Split roles** (P100).
* **Points:** 3. **Model:** opus.
