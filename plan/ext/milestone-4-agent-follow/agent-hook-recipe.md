# Recipe: an agent hook that drives codeless

As a reviewer of agent-written code
I want an agent that supports hooks to tell codeless directly where it
just edited
so that following is exact and immediate, without waiting on a
filesystem watcher.

## Refinement

* Documents and ships a recipe for agents with a hook mechanism (this
  track's research uses Claude Code as the running example throughout):
  a small script the agent runs after each file edit, calling
  `codeless ctl nav.goto path=<file> line=<line>` — an existing
  layer-2 command, not a new one.
* This is the alternative to change-feed/follow-mode for agents that
  cooperate directly: no filesystem watching, no debounce, and the jump
  lands exactly on the edited line rather than wherever the watcher's
  coarser location lands.
* The recipe script reads the agent's own hook payload (file path and,
  where the agent provides it, a line number) and resolves
  `$CODELESS_SOCKET`/`$CODELESS_SESSION` the same way any external
  command does, so it works whether the agent runs alongside codeless
  in the same shell session or in another pane of the same multiplexer.
* Out of scope: the hook payload format for any specific agent beyond
  what the documented recipe assumes; each agent's own hook system is
  called out in the docs as unverified beyond that assumption.

## Acceptance criteria

- [ ] The shipped recipe script, invoked with a fixture hook payload
      naming a file and line, calls `nav.goto` with that path and line
      over the socket.
- [ ] Running the recipe script against a running `codeless serve
      --headless` session moves the session's current location to the
      given file and line (`nav.history` shows the new entry),
      exercised through `codeless ctl`.
- [ ] The recipe script exits non-zero with no call to `nav.goto` when
      the hook payload names a file outside the session's project root
      (matches `nav.goto`'s existing 1003 "not permitted").
- [ ] The recipe works with no `user.follow`/`user.changes` state
      active, proving it needs neither of the other two stories at
      runtime.

## Execution notes

* **Crates:** none (a shipped script under scripts/, plus
  documentation).
* **Commands:** none (uses nav.goto, already in the catalogue).
* **Depends on:** none within this milestone; usable independently of
  change-feed and follow-mode.
* **Model:** sonnet.
