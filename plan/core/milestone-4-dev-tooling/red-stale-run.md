# A killed red check does not block the next one

As someone who runs `cargo xtask red` and sometimes interrupts it
I want the next run to clean up after a dead one by itself
so that I do not have to remove a directory and prune worktrees by
hand before every rerun.

## Refinement

* `cargo xtask red` checks each red commit in a git worktree at
  `target/xtask-red`. A run that is killed leaves the directory and
  the worktree entry, and the next run refuses to start until `rm -rf
  target/xtask-red && git worktree prune` (`plan/journal.md`, 2026-10-06; it
  happened to Andreas on the core 4 demo and is worked around in
  every session).
* The run writes its process id beside the worktree (a pid file under
  `target/`). A new run that finds the leftovers reads it: if no
  process with that id is running, it removes the worktree and its
  entry and starts; if one is, it refuses as today and names the id.
  A leftover with no pid file (from a version before this) is treated
  as dead.
* Whether a process is alive is asked without platform-specific code
  in `xtask` (the hard rule on `cfg(unix)` is about the product's
  crates, but keep to it): for instance through `kill -0` or `ps -p`
  where there is one, and otherwise the leftover is treated as live,
  which is today's behaviour.
* A run that ends, passing or failing, removes its pid file with the
  worktree, as it removes the worktree today.

## Acceptance criteria

- [x] With `target/xtask-red` left by a run that is no longer alive
      (a pid file naming a dead process, and the same with no pid
      file), `cargo xtask red <range>` starts, checks the range and
      leaves nothing behind.
- [x] With a pid file naming a live process, it refuses, names the
      process id, and removes nothing.
- [x] A run that passes and a run that fails both leave no worktree,
      no entry in `git worktree list` and no pid file.
- [x] The module comment and `docs/execution-guide.md` no longer tell
      the reader to clean up by hand.

## Execution notes

* **Crates:** xtask (`red.rs`).
* **Commands:** none.
* **Depends on:** xtask-red.
* **Model:** sonnet.
* **As built (2026-10-11):**
  * The pid file is `target/xtask-red.pid`, written after the leftovers
    are cleared and removed when the run ends (a guard, so also on a
    failing run).
  * Liveness is `kill -0 <pid>` run as a program; where `kill` cannot be
    started, the process counts as live. An unreadable pid file counts
    as no pid file: dead.
  * A leftover is the worktree directory or the pid file; a pid file
    alone (a kill between two commits) is cleared too.
  * The refusal reads "`<path>` exists and process `<pid>` is still
    running; another run is using it" and removes nothing.
  * The old test of a bare directory refused with a hint is gone: a
    directory without a pid file is now dead by the story.
