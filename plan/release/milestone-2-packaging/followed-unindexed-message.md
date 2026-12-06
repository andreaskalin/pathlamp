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
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [ ] With the index complete and a later job running, `g d` on a name
      with one tier 1 candidate jumps and the status line names the
      later provider, not the index.
- [ ] With the index still running, the message is as before.

## Execution notes

* **Files:** `crates/codeless-tui/src/front_end.rs`, the oracle copy,
  tests.
* **Depends on:** code 3 later-answers.
