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
  for every published event whose name matches.
* `events.*` are connection-level (`docs/decisions.md`, P7): the
  dispatcher does not know the connection, so `codeless-rpc` handles
  them on the connection thread. They are also registered in the
  registry, with schemas, so `rpc.discover` lists them; dispatched
  without a socket (`codeless run`, a key binding) they return 1004.
* `events.unsubscribe`, with no patterns or a subset, ends or narrows
  the stream without closing the connection.
* A client uses a dedicated connection for events; ordering between
  replies and events on one connection is not promised
  (`docs/command-api.md`, Events).
* A client detects a missed event by a `seq` jump; `seq` is always the
  bus's true number. No replay.
* Subscribing registers a channel sender with the `event-bus`; a
  closed connection is dropped on the next publish. Translation to the
  wire shape is `codeless-rpc`'s. Publishing goes from the main loop;
  writing to the socket is on the connection thread, so a slow reader
  never blocks the loop.
* The `--stream` side of `ctl` belongs to `ctl-client`.

## Acceptance criteria

- [ ] A connection subscribed to `patterns=["doc.*"]` receives a
      notification with `params.name: "doc.opened"` after a second
      connection triggers `doc.open`.
- [ ] A subscription for `nav.*` does not receive that event.
- [ ] `events.unsubscribe` stops further notifications, verified by
      another `doc.open` and a bounded wait.
- [ ] Closing the subscribing connection does not error the server on
      the next published event, verified by `rpc.ping` on a new
      connection.
- [ ] Two events arrive with `seq` values one apart, and a subscriber
      registered after an earlier event can detect the gap from its
      first `seq`.
- [ ] `codeless run events.subscribe patterns='["doc.*"]'` returns 1004.
- [ ] `events.subscribe` and `events.unsubscribe` are in
      `rpc.discover`.
- [ ] A subscriber that never reads does not delay `rpc.ping` on
      another connection.

## Execution notes

* **Crates:** codeless-rpc, codeless-command, codeless-core
  (registration with schemas).
* **Commands:** events.subscribe, events.unsubscribe.
* **Depends on:** socket-server, event-bus, session-state.
* **Model:** sonnet.
