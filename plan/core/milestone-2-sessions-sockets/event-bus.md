# Event bus

As an implementer of a later story
I want an in-process event bus with an increasing sequence number and
glob-matchable names
so that `events.subscribe` and, eventually, the terminal UI, can react
to what the session does without polling it.

## Refinement

* An in-process publish mechanism: `publish(name: &str, data: Value)`,
  callable from any command handler after it changes session state.
  This story builds the bus itself; wiring it onto the socket is
  `events-over-socket`, and the first publishers (`doc.opened`,
  `doc.closed`, from `session-state`) are added when this story
  lands, since the bus needs at least one real event to be tested
  honestly.
* `seq` increases by exactly one per event published in a session,
  starting from a fixed origin, matching `docs/command-api.md`'s
  statement that this is how a client detects a gap.
* Event names are past tense, namespaced like commands (`doc.opened`,
  `nav.moved`), per the Events section of `docs/command-api.md`; this
  story does not invent new namespaces, only the mechanism and the
  handful of `doc.*` events `session-state` already needs.
* Subscribers register a glob pattern (`doc.*`, `nav.*`, or an exact
  name); `matches(pattern, name)` is a small, separately tested
  function, since it is also what `events.subscribe`'s parameter
  validation relies on later.
* The bus lives in `codeless-command`, per the crate table in
  `docs/architecture.md` ("command registry, dispatcher, parameter
  schemas, errors, event bus"), not in `codeless-core`, so it has no
  dependency on `Session` and can be unit-tested on its own.
* Delivery within this story is in-process only (a subscriber is a
  Rust closure or channel sender); delivering events over the socket
  to an external client is `events-over-socket`'s job.
* Out of scope: back-pressure or bounded queues for slow subscribers;
  note the gap-detection mechanism (`seq`) exists precisely so a slow
  or dropped subscriber can be handled at the client level later.

## Acceptance criteria

- [ ] Publishing three events in a row assigns `seq` values that
      increase by exactly one each time.
- [ ] A subscriber registered for pattern `doc.*` receives an event
      named `doc.opened` and does not receive one named `nav.moved`.
- [ ] A subscriber registered for the exact name `doc.opened`
      receives only that name, not `doc.closed`.
- [ ] `dispatch("doc.open", {"path": "prompt.md"})` causes a
      `doc.opened` event to be published, observed by a test
      subscriber attached before the call.
- [ ] Two independent subscribers both receive the same event with
      the same `seq`, proving the bus fans out rather than consuming.

## Execution notes

* **Crates:** codeless-command, codeless-core (wiring `doc.opened`/
  `doc.closed` publication into the `session-state` handlers).
* **Commands:** none (the mechanism; `events.subscribe` and
  `events.unsubscribe` are `events-over-socket`).
* **Depends on:** core/milestone-1.
* **Model:** sonnet.
