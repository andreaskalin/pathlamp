# Reloading key bindings

As a keyboard user
I want a config file edit to take effect on the running session
so that I can fix a binding without losing my place in the document
I'm reading.

## Refinement

* `config.reload` (already in the catalogue) re-reads the config file
  and re-applies the `user` keymap layer without restarting the
  process or losing navigation state (open document, history, marks).
* Reload replaces the whole `user` layer atomically, per context: a
  binding removed from the file disappears from the effective map, one
  added the same way appears, with no stale entry left from the
  previous version.
* A key that is mid-sequence (a pending prefix, per the milestone-1
  `sequences` story) at the moment of reload is not affected
  retroactively — the in-flight sequence resolves against the layer
  state it started with; only the next key press sees the new map.
  This keeps a reload from racing the user's own typing.
* Reload problems (unknown command, bad notation) surface the same way
  as initial load in the `user-keymap` story: in the `config.reload`
  result itself, not only a log line, so a script driving reload can
  detect them.
* Out of scope: watching the file for changes automatically. There is
  no filesystem watch on the config file in v1 — reload is always
  explicit, matching `config.reload`'s existing contract.

## Acceptance criteria

- [x] Editing the config file to add a binding, then running
      `codeless ctl config.reload`, makes the new key dispatch its
      command on the next `keys.feed`, without restarting the session.
- [x] Removing a binding from the file and reloading makes
      `keys.effective` no longer list it.
- [x] Reloading a file with one bad entry reports the problem in the
      `config.reload` result and still applies the file's other valid
      bindings.
- [x] A two-key sequence with its first key fed just before a reload,
      and its second key fed after, resolves against the pre-reload
      map (the old command fires, not a new one bound to the same
      prefix by the reload).
- [x] `codeless run nav.history` before and after a `config.reload`
      returns the same entries — reload does not clear navigation
      state.

## Execution notes

* **Crates:** codeless-config, codeless-core.
* **Commands:** config.reload (existing; extended to cover keymaps).
* **Depends on:** user-keymap.
* **Model:** sonnet.
