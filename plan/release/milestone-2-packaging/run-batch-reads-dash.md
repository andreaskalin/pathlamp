# A request in run --batch that reads standard input does not hang

As a script author
I want `pathlamp run --batch` to answer every request
so that my script does not hang.

## Refinement

* **Found 2026-12-23** by the review of stdin-read-on-loop; older.
* `pathlamp run --batch` with a request that reads `path=-` hangs. `batch()`
  in `crates/pathlamp/src/main.rs` holds the lock of standard input, which
  the command then waits for (cause from reading). The requests themselves
  come on standard input, so there is no document there to read.
* **Settled (orchestrator, 2026-12-23):** the error is 1003 `doc.unreadable`,
  `data.path` `-`, saying that standard input holds the requests: the code
  that stdin-is-the-terminal gave to a standard input that cannot be a
  document. It is so for every command that takes `path=-`.

## Acceptance criteria

- [x] Such a request is answered with an error at once, and the requests
      after it are answered; `run` without `--batch` is unchanged.

## Execution notes

* **Crates:** pathlamp, pathlamp-core. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.

## Test writer's notes

* Tests: `crates/pathlamp/tests/run_batch_dash.rs`.
* Commands that hang today: `doc.open`, `nav.goto`, `doc.text`,
  `doc.parse`, `doc.blocks`, `doc.links`, `doc.outline`, `text.search`,
  `search.filter_lines`, `mark.set`, `sym.outline`, and `sym.definition`,
  `sym.references`, `sym.callers`, `sym.callees` at a position.
* The message must say both "standard input" and "requests".
* `doc.reload`, `doc.close` and `doc.info` with `path=-` read nothing and
  are not tested.

**Verified (orchestrator, 2026-12-23):** done together with its neighbour
(goto-open-generated and run-batch-reads-dash, one branch): `xtask red` 2 of
2; full `xtask ci` passed. The acceptance tests are unchanged by the
implementer; the diff was read by the orchestrator. The contract text is in
`docs/command-signatures.md`.
