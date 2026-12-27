# A pipe in a project does not make git wait for ever

As a reader of a project I have just unpacked
I want an error when git gets no further
so that a file of the project's cannot hold my question, or leave a git behind.

## Refinement

* **Found 2026-12-27** by the work on git-runs-nothing-of-a-project; older. No program runs, but git waits for ever when
  it opens a named pipe that nobody writes to: one that `[include]` names in the project's `.git/config`, or one in the
  place of `.gitattributes` or `.mailmap` in the work tree. The included file is read already by the question
  what is configured, so looking at its answer is too late. An archive can bring a pipe; `git clone` cannot.
* The job can be cancelled, and ends git then. Nothing else ends it, and the change marks ask git unasked. When
  pathlamp was ended by SIGTERM, the waiting git stayed behind.
* The settings that name a file for git to read (`core.excludesFile` and the like) are looked at already, and
  left out when they lead to a pipe or a device.
* **To settle when it is adjusted:** how long the limit is, and what it counts. A blame of a large file, or a status of a
  large work tree on a slow disk, may take minutes and must not be cut off; the questions that pathlamp asks first take
  milliseconds. Whether to look for the pipes beforehand as well, for a better message.

## Acceptance criteria

- [ ] With a pipe in each of the three places, `git.blame`, `git.diff`, `git.status`, `git.show` and the change marks end
      within the limit, with an error that says that git was waited for and ended.
- [ ] After that, after a cancelled job, and after pathlamp is ended by `q`, SIGTERM or SIGHUP while git waits, no git of
      its is left.
- [ ] A git that is slow but gets on is not cut off.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-platform. **Split roles** (P100). After git-runs-nothing-of-a-project.
* **Points:** 3. **Model:** opus.
