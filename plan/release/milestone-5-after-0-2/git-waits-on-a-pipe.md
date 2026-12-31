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
* **Settled 2026-12-27:**
  * **The questions** (which repository, what is configured) end after 10 seconds. They take milliseconds.
  * **Every other call** ends when git has got no time on the processor for 30 seconds. A git that is slow gets some, also
    on a slow disk, since every read that ends is followed by work; one that waits for a pipe gets none. pathlamp-platform
    reads it for the program that was started (Linux: `/proc`; macOS: the system's call for it). Where the system does not
    tell, there is no such limit; Windows has no pipes in a directory.
  * **While git has a child running the limit is 10 minutes** without time on the processor for git itself: the project names no program,
    so it is one of the reader's own (Git LFS, a filter), which may take its time. When it ends, the 30 seconds count from there. Not
    without end: a filter that stays running (`filter.<name>.process`, as Git LFS sets itself up) lives as long as git does, and a project
    can ask for it by an attribute and have a pipe beside it.
  * The time on the processor is that of all threads of git, in nanoseconds (`/proc/<pid>/task/*/schedstat`): the ticks of `stat` show
    nothing for a git that has worked for 2 ms.
  * `run` ends by the signal itself, as now (a shell shows 130), and a signal that was ignored from the start stays so (`nohup`).
  * The error is 1005, `git.timeout`: it says how long git was waited for, and that a file of the project may be a pipe. Beforehand
    nothing is looked for: git reads `.gitattributes` and `.gitignore` in every directory.
  * **The change marks** say nothing, as with their other errors, and do not ask about that work tree again until a git
    command of the reader's has succeeded there.
  * **When pathlamp ends** by `q`, `session.close`, the end of a batch, SIGTERM, SIGHUP or, in `run`, SIGINT, in the viewer, `serve` and `run`, it ends the groups of the gits that still run,
    without waiting for them, and starts no other. SIGKILL is not covered. The reader's own user commands are as before.
  * The limits are given to the runner, so that the tests need not wait for them.

* **Settled while it is implemented:** gits are ended with a termination signal to the group and a kill at once to git itself; a filter of the
  reader's that ignores the request may stay. SIGINT in `serve` ends them as in `run`. Time in which pathlamp was stopped does not
  count. On a Linux that does not tell the children of a process, the limit is the 10 minutes. On Windows only the questions
  have a limit, and a git that runs is not ended with pathlamp.

* **Settled after the review, 2026-12-27** (some 6,650 random ends left no git; nothing of a project's runs). To mend before the merge:
  * `run` could end with a status of its own after a signal (3 of 472; none on `main`). A flag set in the handler, which main looks at when it ends, and
    a wait with an end; the last work may panic without a hang (`catch_unwind`). `run --batch` carries out no further request once a signal is heard, and a
    git that is refused since pathlamp is ending reports nothing.
  * The first signal decides the status, also when another comes during the last work: the flag holds its number. Of two sent at the same
    moment either may be the first (measured: the one sent first in 76 of 144 tries, on `main` always), since the system can give each to a thread of its own.
    Accepted: the process ends by one of the two and no git is left.
  * When no thread can be started for the last work, `run` goes on without it.
  * The user guide says that the viewer tells of a git that was ended; it does not: say what is true. A filter that leaves a program behind and ends is
    not seen as a child of git: a sentence in the documentation.
* **For the contract files, at the merge:** docs/command-api.md, at 1005: "A git that gets no further is ended, and its job fails with
  `git.timeout`." docs/command-signatures.md, at `git.status`, `git.diff`, `git.blame` and `git.show`: "1005 `git.timeout` when git got no
  further, for instance at a named pipe in the place of a file of the project."

## Acceptance criteria

- [x] With a pipe in each of the three places, `git.blame`, `git.diff`, `git.status`, `git.show` and the change marks end
      within the limit, with an error that says that git was waited for and ended.
- [x] After that, after a cancelled job, and after pathlamp is ended by `q`, SIGTERM or SIGHUP while git waits, no git of
      its is left.
- [x] A git that is slow but gets on is not cut off.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-platform. **Split roles** (P100). After git-runs-nothing-of-a-project.
* **Points:** 3. **Model:** opus.

**Verified 2026-12-27:** 13 red commits proven. The review: some 6,650 random ends, and 1,050 more after the mends: no git was left, and every run that got one signal ended by it. What a user of a Mac gets is linted and tested by CI only, not run yet. Full `ci` of the five joined (10daff0e): passed, 12,811 tests.

**On a Mac, 2026-12-31:** the job `macos` passed whole in run 52744429193 (12-30).
