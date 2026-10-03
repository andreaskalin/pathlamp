# Main-loop seam

As the author of the socket server
I want one way for a request line from any thread to reach the main
loop and come back as a response line
so that `codeless-rpc` needs neither core nor tui, and the dispatcher
stays single-threaded.

## Refinement

* `docs/decisions.md`, P5: the socket server hands each line to a sink
  the binary supplies. `codeless-rpc` defines the sink as a trait or
  closure type (a line in, a response line or none out); it does not
  depend on core or tui.
* `codeless-tui`'s `Event` enum already has `Command{method, params,
  reply}`. It gains an event that carries a request line and a reply
  channel; the loop runs `codeless_core::wire::handle_line` on the
  session and sends the encoded response (or nothing, for a
  notification) back. Batch framing, parse errors and invalid requests
  are `wire`'s, already tested; this story does not redo them.
* After a line is handled the loop does what it does after a
  `Command` event today: it syncs the pending keys, marks the view as
  possibly changed, and honours `session.close`.
* The binary builds the sink from `EventLoop::sender()`; a caller that
  stopped waiting does not stop the loop.
* Out of scope: the socket itself, threads per connection, events to
  subscribers.

## Acceptance criteria

- [ ] A request line sent through the event from a second thread gets
      the same response line `handle_line` gives for it.
- [ ] A batch line gets a batch response, in order.
- [ ] A notification line gets no response and the loop goes on.
- [ ] A line that runs `session.close` still gets its response, and
      the loop's `turn` then reports `Closed`.
- [ ] A reply channel whose receiver is gone does not stop the loop.
- [ ] `codeless-rpc` has no dependency on `codeless-core`,
      `codeless-tui` or `codeless-term` (checked in a test of the
      crate's manifest, or by `cargo tree`).

## Execution notes

* **Crates:** codeless-tui (the event), codeless-rpc (the sink type;
  the crate is created here if it does not exist), codeless (the
  binding).
* **Commands:** none.
* **Depends on:** core/milestone-1.
* **Model:** sonnet.
