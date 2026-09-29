# Events over the socket

As a script author
I want a connection I can subscribe on and read live events from
so that I can react to what happens in a codeless session — a file
being opened, navigation happening — without polling.

## Refinement

* `events.subscribe patterns=["nav.*","doc.reloaded"]` turns the
  calling connection into an event stream: after the command's own
  reply, that connection receives JSON-RPC notifications shaped per
  `docs/command-api.md`
  (`{"method":"event","params":{"name":...,"seq":...,"data":...}}`)
  for every published event whose name matches a given pattern.
* `events.unsubscribe`, with no patterns or a subset, ends or narrows
  the stream without closing the connection, so a script can
  unsubscribe and then issue an ordinary request on it.
* Per this milestone's design notes, a client is expected to use a
  dedicated connection for `events.subscribe`, since ordering between
  ordinary replies and events on one connection is not guaranteed;
  this story does not try to promise an order the design notes rule
  out.
* A client detects a missed event by a `seq` jump of more than one.
  This story only guarantees `seq` is always the bus's true sequence
  number, making that check possible; it does not implement replay.
* Subscribing a connection registers it with `event-bus`'s in-process
  delivery mechanism, translated into the wire notification shape by
  `codeless-rpc`; unsubscribing or the connection closing removes the
  registration so the bus never delivers to a dead connection.

## Acceptance criteria

- [ ] A connection subscribed to `patterns=["doc.*"]` receives a
      notification with `params.name: "doc.opened"` after a second
      connection triggers `doc.open`.
- [ ] A subscription for `nav.*` does not receive that `doc.opened`
      event, on the same fixture.
- [ ] `events.unsubscribe` stops further notifications, verified by
      triggering another `doc.open` and observing none within a
      bounded wait.
- [ ] Closing the subscribing connection does not error the server on
      the next published event, verified by a fresh `rpc.ping` on a
      new connection afterward.
- [ ] Two events published in sequence arrive with `seq` values one
      apart, and a subscriber registered after an earlier event can
      detect the gap from its first received `seq`.

## Execution notes

* **Crates:** codeless-rpc, codeless-command.
* **Commands:** events.subscribe, events.unsubscribe.
* **Depends on:** socket-server, event-bus.
* **Model:** sonnet.
