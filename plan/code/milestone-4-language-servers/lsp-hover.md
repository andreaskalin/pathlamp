# Hover

As a reader
I want a symbol's type signature and documentation shown without
leaving the line I am reading
so that I can understand a call without jumping to its definition and
back.

## Refinement

* New command `lsp.hover`, in the `lsp` namespace reserved for this
  track. Unlike the `sym.*` commands, hover has no Tier 0-2 answer at
  all — no lower tier has type or documentation information to offer
  — so it lives in `lsp`, not `sym`, and simply reports "unavailable"
  (error code 1004) when no server is attached, rather than being a
  tier in an upgrade chain with nothing beneath it.
* Sends `textDocument/hover` at a given location; the server's
  response (LSP's `MarkupContent`, typically markdown) is parsed as a
  small markdown document using the same `pathlamp-markdown` pipeline
  every other markdown document goes through, per the milestone's
  design notes' reuse principle — this story does not write a second
  markdown renderer for hover text.
* When a server returns plain text instead of markdown (LSP allows
  either), it is wrapped as a single paragraph block rather than
  parsed, so it still comes back as a valid document.
* A hover result includes the `Range` the server says the hover
  applies to (if given), so a client can highlight exactly what the
  hover describes, not just the cursor's single position.
* Out of scope: any caching of hover results across calls (hover is
  cheap enough, and specific enough to a location, that this story
  always asks the server fresh) and any key binding or widget showing
  hover text — those belong to a later track.

## Acceptance criteria

- [ ] Against a fixture server answering `textDocument/hover` with
      markdown content (a signature plus a doc comment),
      `pathlamp ctl lsp.hover path=src/main.rs line=10 col=5 --wait`
      returns a parsed markdown document with a heading or code block
      matching the fixture's content.
- [ ] Against a fixture server answering with plain text, the result
      is a document with one paragraph block containing that text.
- [ ] Against a fixture server answering with no hover information at
      that position (LSP's `null` result), the command returns error
      code 1002 (nothing to do), not an empty document.
- [ ] With no language server attached to the current document,
      `lsp.hover` returns error code 1004 (unavailable).
- [ ] A hover response carrying a `Range` is reflected in the result's
      own range field, distinct from the requested cursor position
      when the two differ (e.g. hovering mid-identifier still returns
      the whole identifier's range).

## Execution notes

* **Crates:** pathlamp-lsp, pathlamp-markdown.
* **Commands:** lsp.hover (new).
* **Depends on:** lsp-lifecycle.
* **Model:** sonnet.
