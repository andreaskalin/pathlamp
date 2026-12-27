# The viewer says why a git command gave nothing

As a reader who asks git in the viewer
I want to be told when git failed
so that I do not wait for something that will not come.

## Refinement

* **Found 2026-12-27** by the review of git-waits-on-a-pipe; older. `:git.show id=nonesuch`, or a git that is ended with `git.timeout`,
  leaves the message line as it was: the job ends with its error, and nobody shows it. `run` prints it.
* **Settled:** when a job that the reader started in the viewer ends with an error, its message is on the message line, as for a command that fails at
  once. Not for jobs that nobody asked for (change marks, indexing), nor for one that was cancelled.
* **Settled 2026-12-27, when the tests were written:**
  * The rule is for every job that the reader started, by a key or at `:`; also `git.marks` when it is typed. Outside git no job was found that ends in
    silence and can be made to fail. Those that tell in their own words already (user commands, searches, symbols) keep them.
  * A job that another client started says nothing in the viewer. `git.timeout` has the code of a cancelled job, so the code does not tell the two apart.

## Acceptance criteria

- [ ] A failed `git.status`, `git.diff`, `git.blame` and `git.show` show their message in the viewer.
- [ ] The change marks and a cancelled job show nothing.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** opus.
