# Two viewers in one project do not lose each other's bookmarks

As a reader with several viewers open in a project
I want a bookmark set in one to be there after I have set another in the next
so that nothing I marked goes away.

## Refinement

* **Found 2026-12-31** by the implementer of damaged-state-is-kept, by reading; older (0.2.2 has it). Each session reads the file of the project's bookmarks once, holds the list in memory and writes the whole of it. Of two sessions the last to write wins, and what the other had set since is lost without a word. The visited files and the search history are written the same way.
* **Settled:** a write reads the file again and changes only what this session changed: a bookmark set or deleted, a visit or a search added. Of the same bookmark set in two sessions the last one stands. A session shows another's bookmarks when it reads or writes next; nobody is told while a list is open.
* Between the reading and the writing another session may write: a lock beside the file, held for that moment only, with a limit on the wait (a few tens of milliseconds) so that the main loop is never held; past it the write goes on without the lock. What pathlamp-platform already has for locks (`regular.rs`, the lease; the session files) is looked at first.
* A deleted bookmark must not come back from another session's memory.

## Acceptance criteria

- [x] Two sessions of one project: a bookmark set in each, in turn and at once, many times: both are there, in both sessions' lists and in the file. The same for visited files and searches, within the longest list.
- [x] A bookmark deleted in one is gone in the other at its next command, and stays gone.
- [x] A lock that is never let go holds no command longer than the limit.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-search, pathlamp-fs, pathlamp-platform. After damaged-state-is-kept. Test-first; a fresh reviewer.
* **Points:** 3. **Model:** sonnet.

**Verified 2026-12-31.** Shown first with two sessions on one state directory: each missed the other's bookmarks, visits and searches, and a deleted bookmark could still be jumped to.

* Every command reads the file anew. The lock is the operating system's, on `<state>/<kind>.lock`, for 50 ms at most; after that, and where locks are refused, the write goes on without it.
* A bookmark change whose write failed is kept with what the file held for that name then, and dropped when another session has changed the name since (found by the review).
* **Left, by choice:** another session that set a name and deleted it again is not seen by such a change; after a damaged file a session writes the list it has, which may bring back a bookmark deleted elsewhere. Failing writes of visits and searches are not in the property test.
* Not tried on Windows and macOS but by GitHub's jobs: see the first run after the push (`two_sessions.rs`).
