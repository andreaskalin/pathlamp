# Session state

As a script author
I want a session that remembers which documents are open and which
one is current
so that I can issue several commands in a row without re-sending a
file path every time.

## Refinement

* `Session` gains a state slot (using the mechanism proven in
  `command-registry`): a map of open documents keyed by an id, plus a
  "current document" pointer. This is the first stateful (layer-2)
  state in the project, per the Layers table in
  `docs/command-api.md`.
* `doc.open path=...` parses the file (reusing `doc.parse` from
  milestone 1) and adds it to the session's open documents, making it
  current; `doc.close` removes one; `doc.list` returns all open
  documents' ids and paths; `doc.info` returns metadata for one
  (path, kind, revision, block count); `session.info` returns the
  session's own state (session name, open document count, current
  document).
* Opening the same path twice returns the existing document rather
  than parsing it again, keyed by resolved absolute path, so a script
  that opens a file it already has open does not silently duplicate
  it.
* `doc.close` on the current document clears the "current" pointer,
  or, if other documents remain open, falls back to a well-defined
  choice (most recently opened) rather than an unspecified one.
* State lives entirely on the main thread, per the process model in
  `docs/architecture.md`: `doc.open` and friends are ordinary
  dispatched commands, executed one at a time.
* Out of scope in this story: any client/view concept (which document
  is "shown" on screen belongs to the view layer, in a later track);
  this story only tracks what is open in the session, not what is
  displayed.

## Acceptance criteria

- [ ] `dispatch("doc.open", {"path": "prompt.md"})` followed by
      `dispatch("session.info", {})` reports one open document and
      `prompt.md` as current.
- [ ] Opening the same path twice returns the same document id both
      times, verified by comparing the `id` field of both results.
- [ ] `doc.list` after opening two distinct files returns both, each
      with its own id and path.
- [ ] `doc.close` on the current document, with one other document
      still open, leaves `session.info`'s current document pointing
      at the remaining one.
- [ ] `doc.close` on the last open document leaves `session.info`
      reporting no current document, not an error.
- [ ] `doc.info` on an id that was never opened returns error code
      1001 (not found).

## Execution notes

* **Crates:** codeless-core.
* **Commands:** doc.open, doc.close, doc.list, doc.info, session.info.
* **Depends on:** core/milestone-1.
* **Model:** sonnet.
