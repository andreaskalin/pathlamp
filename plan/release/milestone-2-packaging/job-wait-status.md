# `job.wait` asks again when its event may be lost

As a scripter
I want `job.wait` to answer with the job's result whenever the job
has finished
so that a script never gets `job.timeout`, or waits for ever, for a
job that is done.

Found by an external review on 2026-10-19, reproduced with a program
whose sink forced the order: the main loop answered the waiter's
`job.status` with `running`, but before that reply reached the
connection thread it published 1 024 unrelated `job.finished` events
and then the target's. The answer was
`{"error":{"code":1005,"data":{"job":"target","kind":"job.timeout"},…}}`
for a job that had finished; without `timeout_ms` the wait would have
lasted until the server shut down. Rare in practice (a thousand jobs
finishing while one reply is in flight), and cheap to close.

## Refinement

* **Why.** `codeless-rpc/src/wait.rs`, `wait()`: it subscribes to
  `job.finished`, asks `job.status` once, and when that says `running`
  relies on the event alone. A `Bus::subscribe` queue holds
  `MAX_QUEUED_EVENTS` (1 024) events and drops the newest while it is
  full (`bus.rs`, `Queue::deliver`), which is by design for a
  connection's subscription: a client that does not read must not hold
  the session. The waiter is not reading while it waits for the
  status reply, so a burst can push the target's event out. Draining
  the queue afterwards does not bring it back, and the waiter never
  asks again. Subscribing before asking closes the gap between the
  two only when the event cannot be lost.
* **Fix.** Ask `job.status` again, through the sink as the first time
  (`wait.rs::status`):
  1. when a `STOP_CHECK` slice (50 ms) ends without an event — this
     covers the endless wait, and the slice before a deadline, so a
     timeout is answered only after a fresh `running`;
  2. when a received event's `seq` is not the previous one plus one:
     a gap means events were dropped, and the target's may be among
     them; the first event received sets the baseline.
  An event of the target still answers at once, as today. A re-ask
  that says `done`, `error` or `cancelled` answers from the status
  (`wait.rs::outcome`, unchanged). Cost: one `job.status`, a lookup
  in the main loop, per 50 ms per waiting connection while nothing
  happens; none while events flow without a gap.
* **Not taken:** a per-job completion channel from the job runner. It
  would be a second notification path for one event and a change in
  `codeless-core`; the re-ask uses what exists.
* **The documentation** of `wait.rs` (module doc, "Subscribing first
  means the event cannot slip between the two") says that the event
  can be lost to the bound and that the status is asked again.
  `docs/command-api.md` and P19 (`job.wait` waits in the connection
  thread, never in the main loop) are unchanged; this is no contract
  change.

## Acceptance criteria

- [x] *Forced order, socket level* (`crates/codeless-rpc/tests/jobs.rs`,
      a `Server::bind_with_events` with a sink closure of the test's,
      as the review's program): on the first `job.status` the sink
      publishes 1 024 unrelated `job.finished` events and then the
      target's (`state: done`, `result: 42`) and only then replies
      `running`; on the next `job.status` it replies `done` with the
      result. `job.wait job=target timeout_ms=2000` answers
      `result: 42` (today: `job.timeout`). The sink counts its calls;
      no sleeps.
- [x] *The same with no `timeout_ms`:* the wait answers `result: 42`
      (today: never; the test's own read has a bound of seconds as a
      harness limit, not as synchronisation).
- [x] *A gap re-asks at once:* as above, but the sink's first reply is
      `running` after publishing the 1 024 fillers and the target's
      event, and the test then publishes one more unrelated
      `job.finished` on the bus; the waiter answers `result: 42` from
      its re-ask. Whether the re-ask came from the gap or from the
      slice cannot be told apart from outside; the gap rule itself
      (previous `seq`, this `seq`, dropped or not) is a unit test in
      `wait.rs` of the function that decides.
- [x] *A running job is still waited for:* a job that finishes after
      several slices with no event in between (the sink answers
      `running` to the first re-asks, then `done`) answers its result;
      `job_wait_timeout_is_1005_before_completion` and the other
      existing `job.wait` tests pass unchanged.
- [x] *Command level:* `codeless ctl --wait` and `codeless run --wait`
      behave as before (the existing tests); the forced order cannot
      be made through a real session, so the socket level is the
      proof.

## Execution notes

* **Crates:** codeless-rpc (`src/wait.rs`: `wait`, the module doc, a
  small gap function; `tests/jobs.rs`). `bus.rs` is read, not
  changed.
* **Commands:** `job.wait`, unchanged on the wire.
* **Depends on:** [event-forwarders](event-forwarders.md) first, since
  both edit codeless-rpc; this one after it, on its own branch.
* **Model:** sonnet.
* **Points:** 2.
* **Split roles:** no (the connection thread, not the main loop; no
  socket code).

## As built

* `wait.rs::wait` asks `job.status` again whenever a `STOP_CHECK`
  slice ends without an event (so also before a timeout is answered)
  and when `gap(previous_seq, seq)` says events were dropped; the
  first event received sets the baseline. An event of the target still
  answers at once.
* Tests: `crates/codeless-rpc/tests/jobs.rs` (a scripted sink counting
  its calls; no sleeps) and the `gap` unit tests in `wait.rs`.
* The red commit's gap test polled with `Client::pending`, which
  consumes a line; the fix commit corrects the test to poll the line
  channel directly.
