# Sharing a session with the terminal

As a reviewer of agent-written code
I want the web client and my terminal to follow the same session
so that I can start reading at my desk and continue on my phone
without losing my place, or watch along in the browser while I drive
the terminal.

## Refinement

* Both clients attach to the same session over its control socket;
  navigation state — history, marks, search state, per-directory
  cursor memory — already lives in the session per
  `docs/architecture.md` ("Views and clients"), so this story adds no
  second store, only making live state visible to a client that did
  not cause the change.
* The web client subscribes to session events
  (`events.subscribe patterns=["nav.*","doc.*"]`) on a dedicated
  connection, matching `docs/command-api.md`'s guidance to keep events
  off the request/response connection.
* On `nav.moved` (or `doc.opened`/`doc.reloaded`), the browser
  re-renders the affected part of the page over the WebSocket, without
  a full page reload — the demo's "follows along" is read in both
  directions, terminal-to-browser and browser-to-terminal.
* View state (scroll position, open panes) stays per client, as
  established in `web-panes`; only session-level navigation state is
  shared. A browser tab scrolled differently from the terminal is
  expected, not a bug.
* `seq` on each event is checked for gaps; on a gap, the web client
  re-fetches current state via a normal request rather than trying to
  reconcile a partial event history.
* Out of scope: conflict resolution for simultaneous navigation from
  two clients — the dispatcher's single-threaded, arrival-order
  execution already makes the outcome deterministic; this story only
  has to display it correctly.

## Acceptance criteria

- [ ] With a web client and a headless terminal client (virtual
      client) attached to the same fixture session, calling
      `nav.follow` through the terminal client results in the web
      client's next render reflecting the new location.
- [ ] The web client's event subscription receives `nav.moved` with
      increasing `seq` values and no gap during a sequence of
      navigation commands issued from the other client.
- [ ] Simulating a dropped event (skipped `seq`) causes the web client
      to re-fetch and display the current location, not stale state.
- [ ] Scroll position set in the web client's view state does not
      change the terminal client's reported scroll position.
- [ ] `session.info` reports both the web and terminal connections as
      clients of the same session.

## Execution notes

* **Crates:** codeless-web.
* **Commands:** none (consumes `events.subscribe` and existing
  `nav.*`/`doc.*` commands).
* **Depends on:** web-keys, web-panes.
* **Model:** sonnet.
