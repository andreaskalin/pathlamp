# Milestone 5 — Hardening

Goal: a long-running session cannot be made to grow without bound by
a client of its own socket. Found by an external review (Codex,
2026-10-06, `untracked/code-review-2026-10-06.md`): the trust model
is the same user (socket 0600 in a 0700 directory), so this is
robustness, not a security boundary.

Phase: 3
Depends on: core/milestone-2.

Demo (rehearsed 2026-10-11; about a minute and a half):
```
B=target/release/codeless; R=$PWD
$B serve --headless --size 80x24 --session h5 & SP=$!
sleep 1
# a subscriber to everything that does not read for 75 seconds
( $B ctl --session h5 --stream events.subscribe 'patterns=["*"]' \
    | (sleep 75; cat > /tmp/h5-events.txt) ) &
sleep 1
python3 -c "
import json
for i in range(6000):
    p = '$R/docs/architecture.md' if i % 2 else '$R/docs/command-api.md'
    print(json.dumps({'jsonrpc': '2.0', 'id': i, 'method': 'doc.open',
                      'params': {'path': p}}))" > /tmp/h5-reqs
echo "before: $(ps -o rss= -p $SP) kB"
$B ctl --session h5 --batch < /tmp/h5-reqs | tail -1 | cut -c1-60
echo "after:  $(ps -o rss= -p $SP) kB"
sleep 25; $B ctl --session h5 doc.open path=$R/docs/decisions.md > /dev/null
sleep 2; kill $SP
python3 -c "
import json
seqs = [json.loads(l)['params']['seq'] for l in open('/tmp/h5-events.txt') if '\"event\"' in l]
print(len(seqs), 'events read, first', seqs[0], 'last', seqs[-1])
print('gaps:', [(a, b) for a, b in zip(seqs, seqs[1:]) if b != a + 1])"
```
Each `doc.open` publishes one `doc.opened`. The server's memory stays
flat (it grows by a few MB for the two documents, then stops), and the
subscriber, once it reads, has a gap in `seq`: with 20 000 requests
and a longer stall the rehearsal read 5 227 events, with the gap
1752 to 16527.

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
* [x] [A headless session does not keep every redraw](milestone-5-hardening/bounded-redraws.md) — 3 pts (bug, 2026-10-11)

Total: 6 pts
