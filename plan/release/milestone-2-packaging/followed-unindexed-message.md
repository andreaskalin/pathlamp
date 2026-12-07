# The status line says why more definitions may come

As a reader who jumped to a definition
I want the status line to say why the answer may still grow
so that it does not claim the project is not indexed when it is.

## Refinement

* **Found 2026-12-06** by code 3 later-answers' implementer: the tui's
  `FOLLOWED_UNINDEXED` message (`crates/codeless-tui/src/front_end.rs`,
  "not indexed yet: there may be more definitions") is also shown when
  the answer that was followed waits only for a provider's later job
  (codegraph), where the index is complete.
* The message names what is still running: the index ("not indexed
  yet") or the later provider ("<source> still looking"), from the
  result's `complete` and `job`. The frozen copy in
  `src/window_tests/oracle/` follows.
* **Contract, 2026-12-07 (orchestrator):** `sym.definition`'s result
  gains `waiting_for` (`docs/command-signatures.md`): `index` while
  `sym.index` runs, then the name of each provider whose later job
  runs; given whenever `complete` is false. The message reads it. So
  the story also touches `commands/sym.rs`; points went 1 → 2.
* **Split roles:** none. **Points:** 2 (1 before 2026-12-07). **Model:** sonnet.

## Acceptance criteria

- [x] With the index complete and a later job running, `g d` on a name
      with one tier 1 candidate jumps and the status line names the
      later provider, not the index.
- [x] With the index still running, the message is as before.

## Execution notes

* **Files:** `crates/codeless-tui/src/front_end.rs`, the oracle copy,
  `crates/codeless-core/src/commands/sym.rs`, tests.
* **Depends on:** code 3 later-answers.

## As built (2026-12-07)

* `sym.definition`'s result has `waiting_for` (contract row by the
  orchestrator, fccec092): `index`, then the later providers' names;
  absent when `complete`. The status line names the providers ("codegraph
  still looking: there may be more definitions") unless `index` is in it.
* `reask_later.rs`'s `fixture` became a call of `fixture_of(other,
  true)`, the same steps, so a test can start before indexing: an edit
  to an existing test helper with no change in effect.
* Verified by the orchestrator: ci, clippy (both feature sets), red 1
  of 1.
