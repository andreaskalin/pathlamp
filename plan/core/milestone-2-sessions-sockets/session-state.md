# Session state

As a script author
I want a session that remembers which documents are open and which
one is current
so that I can issue several commands in a row without re-sending a
file path every time.

## Refinement

* `Session` gains a state slot (using the mechanism proven in
  `command-registry`): the open documents, keyed by **resolved
  absolute path** (`docs/decisions.md`, P4; there are no ids), plus a
  "current document" pointer. This is the first stateful (layer-2)
  state in the project, per the Layers table in
  `docs/command-api.md`.
* `doc.open path=...` parses the file (reusing `doc.parse`) and adds it
  to the open documents, making it current; `path=-` reads standard
  input. `doc.close path?` removes one (default: the current
  document); `doc.list` returns the open documents; `doc.info path?`
  returns `path`, `kind`, `revision` and block count; `session.info`
  returns the session name, the open documents and the current one.
* Opening a path that is already open returns the existing document
  rather than parsing it again.
* `doc.close` on the current document falls back to the most recently
  opened remaining one, or to no current document.
* `doc.outline`, `doc.links`, `doc.text` and `doc.blocks` take `path?` and default to
  the current document (they were `path`-only in milestone 1, "until
  sessions have a current document"). With no path and no current
  document they return 1001.
* The session holds the current location (P1, P16): `doc.open` sets
  it and raises its generation. The `Location` type is in
  `codeless-model`, using `codeless_text::Pos`; the generation counter
  is what `view-follows-session` reads. History, `nav.*` and
  `nav.update` belong to the nav track.
* State lives on the main thread: these are ordinary dispatched
  commands, executed one at a time.
* Out of scope: what a client shows; that is `view-follows-session`.

## Acceptance criteria

- [x] `dispatch("doc.open", {"path": "prompt.md"})` followed by
      `dispatch("session.info", {})` reports one open document and
      `prompt.md` (as an absolute path) as current.
- [x] Opening the same path twice, once relative and once absolute,
      leaves one entry in `doc.list`.
- [x] `doc.list` after opening two distinct files returns both, each
      with its path.
- [x] `doc.close` on the current document, with one other document
      still open, leaves `session.info` reporting the remaining one as
      current.
- [x] `doc.close` on the last open document leaves `session.info`
      reporting no current document, not an error.
- [x] `doc.info path=...` on a path that is not open returns error
      1001.
- [x] `doc.outline`, `doc.text` and `doc.blocks` without `path` act on the current
      document, and return 1001 when there is none.
- [x] `doc.open` raises the current location's generation; a second
      `doc.open` of the same path also does.
- [x] A property test: any sequence of `doc.open` and `doc.close` over
      a few fixture paths leaves a current document that is open, or
      none when nothing is open.

## Execution notes

* **Crates:** codeless-core, codeless-model (`Location`).
* **Commands:** doc.open, doc.close, doc.list, doc.info, session.info;
  `path?` on doc.outline, doc.links, doc.text, doc.blocks.
* **Depends on:** core/milestone-1.
* **Model:** sonnet.
