# Unsubscribed event forwarders end

As a scripter
I want `events.unsubscribe`, and closing an event connection, to end
the thread that forwarded the events
so that a session that serves many scripts over a day does not pile
up threads and socket handles until `thread::spawn` fails.

Found by an external review on 2026-10-19, reproduced with a stress
program: thirty `events.subscribe` / `events.unsubscribe` cycles for
a pattern nobody publishes (`never.published`), then the client
disconnected and the server shut down, left **31 threads where there
had been 2**. Publishing the pattern afterwards released them all.

## Refinement

* **Why.** `codeless-rpc/src/lib.rs`, `Events::subscribe`: each
  pattern gets a thread that blocks in `receiver.recv()` on a
  `Bus::subscribe` receiver. `Events::unsubscribe` and the connection's
  teardown (`Events`'s `Drop`, through `Events::stop`) only store
  `false` in the subscription's `AtomicBool`; the thread reads the flag
  after the next matching event. The `Bus`
  (`codeless-command/src/bus.rs`) keeps the sender in `subscribers`
  until a publish finds the receiver gone, which cannot happen while
  the thread holds it. So the thread, its receiver and its clone of
  the connection's shared writer (an `Arc<Mutex<Stream>>`, so the
  socket handle too) live until an event of that pattern is published.
  A pattern subscribed again after unsubscribing starts a new thread
  beside the old one.
* **Fix (recommended): the bus removes the subscription.** `Bus`
  gains a way to take a subscription out: `subscribe` keeps its
  signature (the job runner, `codeless render` and many tests use it);
  a new method returns the receiver together with a handle (an id),
  and `Bus::unsubscribe(handle)` removes that subscriber, dropping its
  sender. An `mpsc` receiver whose every sender is gone returns `Err`
  from `recv()` as soon as its queue is drained, so the forwarder
  ends at once, without polling and without an event. The other option,
  `recv_timeout` in the forwarder with the flag checked every slice,
  is a poll per thread forever; not taken. Names are the implementer's.
* **The connection joins its forwarders.** `Events` keeps each
  forwarder's `JoinHandle` with its pattern. `Events::stop` removes the
  subscription from the bus and stores the flag as today, **releases
  the writer lock**, and then joins the thread. Joining under the
  writer lock would deadlock: a forwarder that has an event in hand
  waits for that lock before it reads the flag. With the join, "once
  `events.unsubscribe` has replied, nothing more is written for it"
  holds as before, and the reply also means the thread is gone, which
  is what the thread-count test below relies on. A forwarder blocked
  in a write to a client that stopped reading blocks `stop` at the
  writer lock today and at the join after the fix: no change.
* **The bus keeps forgetting dropped receivers** on publish (the
  in-process subscribers of `codeless render` and the job runner drop
  theirs); `unsubscribe` is in addition.
* **Not a contract change.** `docs/architecture.md` names
  `codeless-command` as the owner of the event bus and says nothing
  about its Rust API; `docs/command-api.md` describes events over the
  socket (`seq`, the 1024 bound, `events.subscribe` and
  `events.unsubscribe`), and nothing a client sees changes: the
  replies, the bound and the gap in `seq` are as before. So a `Bus`
  unsubscribe is an internal API, and this story may add it.
* **Counting threads, within the rules.** The honest measure is the
  number of OS threads, which Linux gives as the entries of
  `/proc/self/task`; other platforms have no portable equivalent.
  `cfg(unix)` and `cfg(windows)` belong to codeless-platform alone,
  and a `cfg(target_os = "linux")` on a test in codeless-rpc would be
  the same rule bent. Recommended default: codeless-platform's `host`
  module gains `thread_count() -> Option<usize>` (Linux: the entries
  of `/proc/self/task`; elsewhere `None`), and the thread-count test
  in codeless-rpc returns early, saying so, when it gets `None`. CI
  runs on Linux, so the test runs there. Alternative, cheaper: the
  test file itself is `#![cfg(target_os = "linux")]`, as several test
  files outside codeless-platform are already `#![cfg(unix)]`; the
  rule has been read as about crate code, not tests. The
  orchestrator's choice; not blocking.
* **The documentation** of `codeless-rpc` (module doc, "A forwarder
  ends when…") and of `Bus` (module doc, "a subscriber whose receiver
  was dropped is forgotten on the next publish") says what happens
  now: a forwarder ends when its subscription is removed or the
  connection closes, and the bus drops the sender then.

## Acceptance criteria

- [x] *Bus, unit level* (`bus.rs` tests): a subscription removed with
      the new method is gone from `subscribers` at once, without a
      publish; its receiver's `recv()` returns `Err` after the events
      already queued; other subscriptions, and a dropped receiver's
      removal on publish, are unchanged.
- [x] *Forwarders end, socket level* (`crates/codeless-rpc/tests/events.rs`):
      one client connected and its first reply received (so the
      connection thread exists; a count taken right after connecting
      could run before the accept), then the thread count taken;
      thirty `events.subscribe` / `events.unsubscribe` cycles of
      `never.published`, each reply awaited; the thread count is the
      same as before the cycles (today it is thirty more). No event
      of the pattern is published in the test.
- [x] *Teardown ends them too:* a client subscribes to
      `never.published` and disconnects; after `Server::shutdown`
      returns, the thread count is what it was before the client
      connected (the connection thread and its forwarder both ended).
- [x] *Still forwarding:* the existing events tests pass unchanged; a
      pattern unsubscribed and subscribed again on one connection
      forwards the next event once.
- [x] *Command level:* `codeless ctl --stream` with
      `events.subscribe`, ended by the client, against
      `serve --headless`: the session answers a `session.info` on a
      new connection afterwards, and the existing `ctl` tests pass.
      The thread count is not observed at this level (another
      process); the socket-level tests are the proof.

## Execution notes

* **Crates:** codeless-command (`src/bus.rs`: `Subscriber`, `Inner`,
  the new method pair, the module doc), codeless-rpc (`src/lib.rs`:
  `Events`, `Events::subscribe`, `Events::stop`, `Drop for Events`,
  the module doc; `tests/events.rs`), codeless-platform (`src/host.rs`:
  `thread_count`, under the recommended default).
* **Commands:** none new; `events.subscribe` and `events.unsubscribe`
  as they are.
* **Depends on:** nothing in the milestone. Serial with
  [job-wait-status](job-wait-status.md), which also edits
  codeless-rpc: this one first. Can run beside
  [socket-start](socket-start.md).
* **Model:** opus (threads, a lock order).
* **Points:** 3.
* **Split roles:** yes (threads). One agent writes the `red:` commits:
  the tests above, plus at most stubs so the crates compile (the new
  `Bus` method and `thread_count` as stubs are allowed); the
  orchestrator runs `cargo xtask red`; a second agent implements on
  the same branch and does not change those tests.
* **Open question (not blocking):** where the thread count comes from,
  `codeless_platform::host::thread_count` (recommended) or a
  Linux-only test file. The test writer needs the answer before the
  red commit; the default stands unless told otherwise.

## As built

* `Bus::subscribe_with_handle` returns the receiver and a
  `SubscriptionId`; every subscription gets the next id of a counter
  in the bus, so ids are never reused, also for one pattern.
  `Bus::subscribe` is now `subscribe_with_handle` without the id.
  `Bus::unsubscribe` removes the subscriber with that id under the bus
  lock, dropping its sender; an unknown id matches nothing.
* `Events` keeps a `Forwarder` per pattern: the pattern, its
  `SubscriptionId`, the flag and the thread's `JoinHandle`.
  `Events::stop` (used by `events.unsubscribe` and by `Drop for
  Events`) takes the stopped forwarders out of the list, clears their
  flags and unsubscribes them on the bus under the writer lock, then
  releases the lock and joins the threads. Lock order is writer, then
  bus; no thread takes them the other way round (a forwarder holds only
  the writer lock, `publish` only the bus lock and never blocks).
* The flag is still checked under the writer lock before each write,
  so a forwarder that had an event in hand when `stop` ran writes
  nothing for it.
