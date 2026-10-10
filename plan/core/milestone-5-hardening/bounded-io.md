# Bounded queues and requests

As a user who leaves a viewer open all day
I want a stalled script or an oversized request not to grow the
session's memory
so that my viewer stays responsive whatever the scripts around it do.

## Refinement

* Each event subscription (`Bus::subscribe`, `codeless-command`'s
  bus) gets a bounded queue. When it is full, new events for that
  subscriber are dropped, never queued; the subscriber notices from
  the gap in `seq`. Publishing never blocks.
* A request line on the control socket and on `codeless run --batch`
  has a maximum length. A longer line is answered with a JSON-RPC
  error (`-32600`, kind `rpc.request_too_large`) and the rest of the
  line is discarded without being buffered; the connection stays
  usable.
* Both values are recorded in `docs/command-api.md` ("Wire
  protocol", "Events", the error table): 1024 events per subscriber,
  1 MiB per line (orchestrator, 2026-10-10; the story's suggested
  values, for Andreas to revisit).

## Acceptance criteria

- [ ] A subscriber that stops reading while 10 000 events are
      published holds at most the queue bound; publishing does not
      block, and when it reads again it sees a gap in `seq`.
- [ ] Over the socket, a client subscribed to `*` that stops reading
      does not make the server's queued events grow past the bound
      (black-box test with `serve --headless`).
- [ ] A request line longer than the limit, on the socket and in
      `run --batch`, gets `rpc.request_too_large`, and the next
      request on the same connection is answered normally.
- [ ] Memory read for an over-long line stays bounded (the line is
      discarded in chunks, not collected).

## Execution notes

* **Crates:** codeless-command (bus), codeless-rpc, codeless.
* **Commands:** none new; error kind `rpc.request_too_large` (new,
  contract).
* **Depends on:** core/milestone-2.
* **Model:** sonnet.
