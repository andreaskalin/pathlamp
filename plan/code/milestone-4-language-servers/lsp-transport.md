# Transport and process

As an implementer of a later story
I want a JSON-RPC transport over a spawned language server's stdio,
with requests, responses and notifications correlated correctly
so that the lifecycle and navigation stories can send and receive LSP
messages without each reimplementing framing and process management.

## Refinement

* New crate `pathlamp-lsp` (this track's third owned crate). Spawns a
  language server as a child process and frames JSON-RPC over its
  stdin/stdout using the LSP wire format (`Content-Length` header,
  blank line, then the JSON body) — standard LSP protocol knowledge,
  not independently re-verified in the research; re-checking it
  against the current specification is `lsp-lifecycle`'s job, where
  the first real handshake is exercised end to end.
* Types come from `gen-lsp-types` (generated from the official
  metamodel, so it does not go stale the way `lsp-types` already has —
  no release since 2024-06). `async-lsp` (MIT OR Apache-2.0, supports
  writing a client) is the framework this transport is built on. This
  choice is made and recorded here, per the milestone's design notes.
* The client owns its own thread (`docs/architecture.md`, Process
  model). Whatever async runtime `async-lsp` needs runs entirely
  inside that thread; requests and responses cross to the main thread
  only as plain channel messages, so the rest of pathlamp never
  touches an async runtime.
* Request/response correlation by JSON-RPC `id`; notifications (no
  `id`) are delivered separately, and a request that never gets a
  response times out rather than blocking forever.
* Process lifecycle: the child is spawned with the project root as its
  working directory, stderr captured for diagnostics, and killed on
  shutdown — no orphaned server process outlives its pathlamp session.
* Out of scope: which servers exist or where to find one
  (`server-table`), and the `initialize` handshake and read-only
  obligations (`lsp-lifecycle`) — this story is the wire underneath
  both.

## Acceptance criteria

- [ ] A test fixture server (a script echoing framed JSON-RPC back)
      started via this transport receives a request and the transport
      delivers the correctly correlated response.
- [ ] A notification from the fixture server (no `id`) is delivered to
      a separate handler, not mistaken for a pending request's reply.
- [ ] Two concurrent requests, replied to out of order, are each
      matched to the correct caller by `id`.
- [ ] A fixture server that never replies times the request out with
      an error, rather than hanging the calling test.
- [ ] Killing the transport terminates the spawned child process
      (the process is confirmed no longer running after shutdown).
- [ ] Malformed framing (a body shorter than its declared
      `Content-Length`) is handled without a panic in the transport
      thread.

## Execution notes

* **Crates:** pathlamp-lsp.
* **Commands:** none (internal transport, consumed by later stories).
* **Depends on:** none.
* **Model:** opus.
