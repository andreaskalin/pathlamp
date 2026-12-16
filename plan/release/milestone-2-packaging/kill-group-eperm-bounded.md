# Ending a group never waits forever

As a reader whose user command overran its time
I want pathlamp to end it, or say it could not, within a bound
so that a job and its cancel always finish.

## Refinement

* **Found 2026-12-16 by the day's review** (term 5 macos-kill-group's
  change): `group_already_gone` in `crates/pathlamp-platform/src/spawn.rs`
  takes `EPERM` as "the group is gone" on every Unix. On Linux
  `kill(-pgid)` is `EPERM` when the members left changed their real uid
  (`sudo`, `su`, a setuid program). Then `kill_group` counts both
  signals as done, the program has not ended, and `self.child.wait()`
  blocks with no bound: `user.*` jobs past their deadline
  (`crates/pathlamp-core/src/commands/user.rs`, `wait_for`) never
  finish, nor does their cancel.
* **Fix:** `EPERM` means gone only when the leader has been reaped
  (`try_wait` shows it ended), which is the macOS zombie-group case;
  otherwise it is the error it was. And `kill_group` never waits
  without a bound: after the insisting signal it waits at most the
  grace again and returns an error saying the program could not be
  ended (it names it, sanitised).

## Acceptance criteria

- [x] A unit test of the decision (leader reaped or not, ESRCH,
      EPERM) and a test where the signal is refused (a fake signal
      sender, no real setuid needed) shows `kill_group` returns an
      error within its bound instead of blocking.
- [x] macOS's case (EPERM after the leader is reaped) still counts as
      gone (`spawn_run.rs` `kill_group_ends_the_program…` on Linux).

## Execution notes

* **Crates:** pathlamp-platform (spawn). **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-16)

`kill_group_with` asks `try_wait` when a signal fails: EPERM is gone
only with the leader reaped; after the insisting signal it waits one
grace more, then returns "could not end the program (process N): …"
(by pid: `Running` does not know the command's name). Callers
(`user.*`, codegraph, git) end with an error instead of hanging.
Stress (pathlamp-platform, 5 runs pinned) and `ci --affected` passed.
