# `session.rename` on Windows

As a script author on Windows
I want `session.rename` to work as it does on Linux and macOS
so that a viewer's name (P92, session-names) can be changed there too.

## Refinement

* **Found 2026-12-16** by windows-pipe: a pipe cannot be renamed;
  `Endpoint::rename` returns `Unsupported` unless the name is
  unchanged, so `session.rename` fails on Windows.
* **How:** bind the new name first (exclusive first instance, owner
  only); on success switch the listener's accept loop to it and close
  the old name's waiting instance; connected clients keep their
  instances, which belong to no name once connected. On failure the
  old name stays, as on Unix.

## Acceptance criteria

- [x] On Windows `session.rename` makes the session reachable under
      the new name and no longer under the old; a connected client
      stays connected; a name already served is refused as on Unix.
      A Windows-side test, and a step in `xtask smoke` on Windows.
- [x] `docs/command-api.md`'s Socket path row no longer says rename is
      unsupported on Windows.

## Execution notes

* **Crates:** pathlamp-platform (ipc, Windows `imp`), xtask (smoke).
* **Depends on:** windows-pipe.
* **Split roles** (P100). **Points:** 3. **Model:** sonnet (writer),
  opus (implementer).

## As built (2026-12-16)

* A pure `Names` module (`crates/pathlamp-platform/src/ipc/names.rs`,
  unit-tested on Linux) holds the current name, the pending instance,
  connected old-name instances and a generation; the Windows `imp`
  shares it between `Listener` and `Endpoint`. Rename binds the new
  name first (exclusive, owner-only), keeps a client already connected
  to the old instance, switches the name, signals the accept (which
  cancels its connect and takes the new name's instance) and waits up
  to 1 s until the old instance is closed. Dropping the listener
  closes every instance.
* The smoke on Windows renames `smoke` to `smoke2` and checks the old
  name is refused (exit 3). The Socket path row of
  `docs/command-api.md` says how rename works there (orchestrator).
* Merged after `ci --affected`; ticked once Windows CI runs the smoke
  and `ipc_pipe`.

GitHub run 49870571942 (2026-12-16): the Windows smoke renames
`smoke` to `smoke2`, pings the new name, is refused on the old and
closes; the `ipc_pipe` tests wait for the workflow push.

## Verified (2026-12-17)

* GitHub run 49880498835 on `main` (f244f9fa): the story's tests pass in the windows job. Ticked.
