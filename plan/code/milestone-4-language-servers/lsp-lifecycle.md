# Lifecycle of a read-only client

As an implementer of a later story
I want a correctly initialized, correctly shut down language server
session that never claims to edit anything
so that navigation and symbol stories can send capability requests to
a server that is actually ready for them, and every session cleans up
after itself.

## Refinement

* Implements the read-only client's protocol obligations, per the
  milestone's design notes: `initialize` (advertising only read-only
  capabilities — no `textDocument/didChange`, no `workspace/applyEdit`
  support), `initialized`, `didOpen` with full text, `didClose` when a
  document is no longer needed, `shutdown` then `exit` on session end.
* Also answers the server's own unprompted requests:
  `workspace/configuration` (an empty or minimal object, since
  codeless has no server-specific settings), `client/registerCapability`
  (acknowledged), and `window/workDoneProgress/create` (acknowledged,
  tracked for `progress-and-upgrade`). A server left unanswered can
  stall, so answering promptly matters even where no data is acted on.
* This obligation list is from knowledge of the specification, not
  re-fetched during research (flagged in the milestone header); this
  story checks it against the current LSP specification and files a
  follow-up for any gap found.
* One client instance per running server process, one process per
  (language, project root) in use; whether it is reused across
  codeless invocations (the warm-daemon idea) stays in the backlog —
  for now the server starts when first needed and stops at session end.
* `didOpen` sends full text, never incremental sync — correctness over
  bandwidth for a read-only, single-reader tool, avoiding
  `textDocument/didChange` entirely.
* Out of scope: any actual navigation or symbol request
  (`lsp-navigation`, `lsp-symbols`, `lsp-hover`); this story only gets
  a session to the point a server is ready to receive them.

## Acceptance criteria

- [ ] Against a fixture server that logs every message it receives,
      opening a document produces exactly the sequence `initialize`,
      `initialized`, `didOpen`, in that order.
- [ ] Closing the document, then ending the session, produces
      `didClose`, `shutdown`, `exit`, in that order.
- [ ] A fixture server sending `workspace/configuration` mid-session
      receives a reply without the client blocking on anything else.
- [ ] A fixture server sending `client/registerCapability` receives an
      acknowledgement and the session continues normally.
- [ ] The client's `initialize` request never advertises
      `textDocument/didChange` or `workspace/applyEdit` support,
      checked against the actual capabilities object sent.
- [ ] A checklist comparing this story's message list against the
      current LSP specification is completed, with any discrepancy
      recorded rather than silently reconciled.

## Execution notes

* **Crates:** codeless-lsp.
* **Commands:** none (internal session state, consumed by later
  stories).
* **Depends on:** lsp-transport.
* **Model:** opus.
