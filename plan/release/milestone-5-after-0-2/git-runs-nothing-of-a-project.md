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
  * **A folder unpacked from an archive** can have an ordinary `.git/config` of its author's, and hooks. No option
    of git tells it from the reader's own. So what a repository's own config (local, worktree, and what those
    include) names as a program is overridden for the calls that pathlamp makes: `filter.*.clean`, `smudge` and
    `process`, `diff.*.command` and `textconv`, `diff.external`, `core.fsmonitor`, `core.hooksPath` (the hooks in
    `.git/hooks` with it), `core.pager`, `core.sshCommand`, `gpg.*`, `credential.*`. They are asked for by name first,
    which runs nothing. What the reader's own global and system config names goes on to hold (Git LFS is
    there). A filter that is only in the repository's config then does not run: a diff may show a pointer
    file; the user guide says so.
  * `GIT_*` variables of the environment are the reader's: GIT_DIR and GIT_WORK_TREE hold as now; those that name a
    program (GIT_EXTERNAL_DIFF, GIT_PAGER, GIT_SSH_COMMAND …) are not passed on, since nothing here needs one.
  * Nothing that shows text to the reader needs a program: `--no-ext-diff` and `--no-textconv`
    where a command takes them.
  * The reader's own user commands (`user.*`) that run git are theirs.

* **Settled after the tests, 2026-12-27.** pathlamp starts git for `git.status`, `git.diff`, `git.blame`, `git.show` and the job
  of the change marks, all by `run` in `commands/git.rs`; there is no `git.log`. **The marks run unasked**, at every open
  and reload, once a git command has succeeded in that work tree.
  * More settings of a repository can run a program than the list above has, and are covered: `remote.*.uploadpack`, an
    `ext::` address, `core.gitProxy`, `core.askPass`, `filter.*.required`, and a submodule's own filter.
  * **Nothing is fetched**, ever: an object that a partial clone misses is an error that says so (`GIT_NO_LAZY_FETCH`, an
    empty `GIT_ALLOW_PROTOCOL`), also in the reader's own.
  * **Submodules** are listed when they are at another commit (`--ignore-submodules=dirty`), not for changes inside them.
  * Standing in a bare repository without GIT_DIR is standing in no repository.
  * git's refusal of a repository that belongs to somebody else ("dubious ownership") goes on to hold. When the repository's
    settings cannot be asked for, git is not run.

## Acceptance criteria

- [x] `git.blame`, `git.diff`, `git.status`, `git.log`, the change marks and every other command or job that starts git run
      no program named by a bare repository inside a clone, whichever of the settings above names it, with the
      file at its root or below; also with a git that does not know `safe.bareRepository`.
- [x] A worktree, a submodule, a repository whose `.git` is a file or a link of the reader's, a file in a directory below,
      and a bare repository that the reader names by `GIT_DIR` answer as they do now, or the story says why not.
- [x] A test fails when a new call of git does not go through the one runner.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-git. **Split roles** (P100).
* **Points:** 3. **Model:** opus.

**Verified 2026-12-27** by the orchestrating session: 8 red commits proven. An independent opus review found one way through, the inside of a submodule in the diff call; it is mended, with six layouts as tests. Full `ci` of the joined branch at 74b758ec: 12,144 tests passed, none failed. Not tried: Windows, macOS, a really old git. Left as stories: git-waits-on-a-pipe, git-in-a-name-not-utf8, diff-of-a-renamed-file-only.
