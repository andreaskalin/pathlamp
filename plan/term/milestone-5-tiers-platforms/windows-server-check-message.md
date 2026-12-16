# The server check says why it refused

As a script author on Windows
I want `ctl`'s refusal to say whether the server is another user's or
could not be asked
so that an elevated server of my own is not called someone else's.

## Refinement

* **Found 2026-12-16 by the day's review** (windows-pipe-server-check):
  a non-elevated `ctl` cannot open an elevated server's token
  (`OpenProcessToken`), gets no SID, and says "the pipe is not served
  by your own user", which is wrong for one's own elevated server. It
  fails closed, which stays.
* **Fix:** two messages: another user's server, and "could not tell
  which user serves the pipe (an elevated server?)". Docs: the
  scripting guide says an elevated server is refused by a
  non-elevated client, and that the check trusts the server's process
  id (a reused id is theoretical: the review found no way to steer it).

## Acceptance criteria

- [ ] The two refusals have distinct messages (a unit test of the
      message choice on Linux); the guide says both.

## Execution notes

* **Crates:** pathlamp-platform (ipc).
* **Depends on:** windows-session-rename (same file).
* **Points:** 1.
* **Model:** sonnet.
