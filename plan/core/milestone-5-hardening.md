# Milestone 5 — Hardening

Goal: a long-running session cannot be made to grow without bound by
a client of its own socket. Found by an external review (Codex,
2026-10-06, `untracked/code-review-2026-10-06.md`): the trust model
is the same user (socket 0600 in a 0700 directory), so this is
robustness, not a security boundary.

Phase: 3
Depends on: core/milestone-2.

Demo:
```
codeless serve --headless --size 80x24 --session h &
codeless ctl --session h --stream events.subscribe patterns='["*"]' | sleep 600 &
# drive many events; the server's memory stays flat, and the
# subscriber, once it reads again, sees a gap in `seq`
```

## Design notes (apply to all stories)

* The bus's `seq` already lets a client detect a gap (event-bus
  story); this milestone makes the server drop rather than queue, so
  the gap is the documented slow-consumer behaviour.
* The limits are a contract: they go into `docs/command-api.md`
  (orchestrator), with their values, before the story is dispatched.
* Out of scope: limits on the number of connections or threads. Any
  process that can connect can already kill the session.

## Stories

* [x] [Bounded queues and requests](milestone-5-hardening/bounded-io.md) — 3 pts
* [ ] [A headless session does not keep every redraw](milestone-5-hardening/bounded-redraws.md) — 3 pts (bug, 2026-10-11)

Total: 6 pts
