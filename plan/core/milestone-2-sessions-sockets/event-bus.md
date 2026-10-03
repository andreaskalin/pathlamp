# Event bus

As an implementer of a later story
I want an in-process event bus with an increasing sequence number and
glob-matchable names
so that `events.subscribe` and, eventually, the terminal UI, can react
to what the session does without polling it.

## Refinement

* An in-process publish mechanism: `publish(name: &str, data: Value)`,
  callable from any command handler after it changes session state.
  The bus is a `Send` value that a handler reaches without breaking the
  one-state-slot rule of `register_with_state`: it is held in the
  registry and reached through `Context` (or cloned into the handler
  at registration); the story chooses and records which. This story
  builds the bus itself; wiring it onto the socket is
  `events-over-socket`. The first publishers (`doc.opened`,
  `doc.closed`, from `session-state`) are added here, since the bus
  needs at least one real event to be tested honestly.
* `seq` increases by exactly one per event published in a session,
  starting from a fixed origin, as `docs/command-api.md` says.
* Event names are past tense, namespaced like commands (`doc.opened`,
  `nav.moved`); this story invents no namespaces beyond the `doc.*`
  events `session-state` needs.
* Subscribers register a glob pattern (`doc.*`, `nav.*`, or an exact
  name); `matches(pattern, name)` is a small, separately tested
  function, also used to validate `events.subscribe` parameters later.
* The bus lives in `codeless-command` (crate table: "event bus"), not
  in `codeless-core`, so it has no dependency on `Session`. Subscribers
  are `Send` (a closure or channel sender); a subscriber whose channel
  has closed is dropped on the next publish.
* Delivery here is in-process only; the socket is `events-over-socket`.
* Out of scope: back-pressure or bounded queues. `seq` exists so a
  slow or dropped subscriber is handled at the client.

## Acceptance criteria

- [x] Publishing three events in a row assigns `seq` values that
      increase by exactly one each time.
- [x] A subscriber registered for pattern `doc.*` receives an event
      named `doc.opened` and does not receive one named `nav.moved`.
- [x] A subscriber registered for the exact name `doc.opened`
      receives only that name, not `doc.closed`.
- [x] `dispatch("doc.open", {"path": "prompt.md"})` causes a
      `doc.opened` event to be published, observed by a test
      subscriber attached before the call; `doc.close` publishes
      `doc.closed`.
- [x] Two independent subscribers both receive the same event with
      the same `seq`, proving the bus fans out rather than consuming.
- [x] A subscriber whose receiver was dropped does not make a later
      publish fail, and receives nothing afterwards.
- [x] A property test: for any pattern built from a name by replacing
      a suffix with `*`, `matches` agrees with a plain prefix check.

## Execution notes

* **Crates:** codeless-command, codeless-core (wiring `doc.opened`/
  `doc.closed` publication into the `session-state` handlers).
* **Commands:** none (the mechanism).
* **Depends on:** session-state.
* **Model:** sonnet.
