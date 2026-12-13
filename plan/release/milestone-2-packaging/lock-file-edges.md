# The session lock file holds at its edges

As a reader starting viewers and listing sessions at the same time
I want a session's name never refused or moved by a race or an odd
file
so that the lock file is as dependable as the socket it guards.

## Refinement

* **Found 2026-12-12** by the review of the day's merges, in
  [socket-lock-file](socket-lock-file.md) (merged that day), all by
  reading (`crates/pathlamp-platform/src/ipc.rs`):
  * **A lister can make a binder fail:** a lister (`pathlamp list`,
    `ctl`, no directory lock) that read the directory while a stale
    `x.sock` existed can hold `LOCK_SH` on the new `x.lock` between
    the binder's `open(O_CREAT)` and its `flock(LOCK_EX|LOCK_NB)`
    (`take_lock`): the binder fails "already running" for `--session`,
    or `bind_free` takes `NAME-2`. A short retry on `EWOULDBLOCK` for a
    lock file just created closes it.
  * **A FIFO at the lock path hangs `live()`** (`lock_state` opens it
    read-only without `O_NONBLOCK`), and with it `list_sessions`, `ctl`
    and bind. Only the owner can put one there (the directory is
    0700); open with `O_NONBLOCK` and refuse what is not a regular
    file.
  * **No `flock` support** (a filesystem without it) now means no
    socket at all, where it worked before: fall back to the connect
    probe, or say so in the docs.
  * **Mixed versions:** a new session crashes and leaves a free
    `x.lock`; an old binary binds `x.sock` and leaves the lock alone;
    a new pathlamp then takes the old binary's live socket as stale.
    Before any release only Andreas runs pathlamp: noted, not fixed.
  * **Library level only** (not reachable from the CLI, whose paths
    are always `runtime_dir/NAME.sock`): `clear` removes `NAME.lock`
    beside any path without checking it; an unrelated unlocked
    `NAME.lock` makes a live socket look stale; `foo` and `foo.sock`
    map to the same lock file. Noted.
* **Points:** 3. **Model:** opus.

## Acceptance criteria

- [ ] A lister holding a shared lock on a just-created lock file does
      not make the binder fail (a test that holds `LOCK_SH` across the
      binder's open).
- [ ] A FIFO or any non-regular file at `NAME.lock` never blocks
      `live()`, listing or binding.
- [ ] On a filesystem without `flock`, binding works as before (the
      connect probe), or the documented behaviour is tested.

## Execution notes

* **Files:** `crates/pathlamp-platform/src/ipc.rs`; tests in
  `crates/pathlamp-platform/tests/ipc_lock.rs`.
* **Depends on:** socket-lock-file (merged).
