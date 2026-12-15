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

- [x] A lister holding a shared lock on a just-created lock file does
      not make the binder fail (a test that holds `LOCK_SH` across the
      binder's open).
- [x] A FIFO or any non-regular file at `NAME.lock` never blocks
      `live()`, listing or binding.
- [x] On a filesystem without `flock`, binding works as before (the
      connect probe), or the documented behaviour is tested.

## Execution notes

* **Files:** `crates/pathlamp-platform/src/ipc.rs`; tests in
  `crates/pathlamp-platform/tests/ipc_lock.rs`.
* **Depends on:** socket-lock-file (merged).

## As built

* **A lister's shared lock (criterion 1):** `take_lock` tries the lock
  file it has just created again while someone holds it, every
  millisecond for up to a quarter of a second, then gives up as for a
  live socket (`AddrInUse`). The binder holds the directory's lock
  meanwhile; a lister takes none, so it cannot wait on the binder. The
  test is deterministic: a unit test in `ipc.rs` creates the lock file,
  holds `LOCK_SH` on it across `take_lock`'s open, and lets go from
  the retry hook `take_lock` is given, so the first try always fails
  and the second always succeeds. Two more pin that the retries stop
  (`AddrInUse` once the hook says so) and that the real hook ends.
* **A non-regular file at `NAME.lock` (criterion 2):** `lock_state`
  opens with `O_NONBLOCK` (and `O_NOFOLLOW`, as before) and checks the
  file type: a FIFO, a directory, or a socket (whose open fails with
  `ENXIO`) is no lock file, and the socket beside it is judged by the
  connect probe, as one without a lock file is. `take_lock` opens
  without blocking too and refuses a file that is not regular
  (`AlreadyExists`; `clear` has removed whatever was there, so only a
  race reaches it). Tests in `tests/ipc_lock.rs`: a FIFO beside a
  stale and beside a listening socket (`live`, run on a thread with a
  ten-second bound; a blocked open is freed by opening the FIFO for
  writing), `bind` and `bind_first` over a stale socket with a FIFO
  lock file, a socket file at the lock path, and a directory at the
  lock path of a listening socket (live, where the old code took it
  for a free lock file and called the socket stale). A directory at the
  lock path of a stale socket still makes binding fail (removing it
  fails), as before.
* **No `flock` support (criterion 3):** a `flock` failing with
  `ENOLCK`, `EOPNOTSUPP`/`ENOTSUP` or `ENOSYS` means no support. Then
  nothing is locked: the directory lock does not exclude, the lock
  file is created and kept unlocked, and `live` judges a socket by the
  connect probe alone, as before there were locks. Documented in the
  module documentation of `ipc.rs`; `docs/command-api.md` (a contract)
  does not mention it. No filesystem without `flock` can be made in a
  test without root, so the tests (unit tests in `ipc.rs`) inject a
  `flock` that fails with `ENOLCK`: every lock function takes the
  `flock` to use, the system's in the product.
* Listing is `pathlamp-rpc`'s `ipc::live`, covered by the `live` tests.
* The mixed-versions and library-level findings stay noted, not fixed.
