# `search.recall` runs the search that was listed

As a script author
I want an index of `search.history` to mean the search I was shown
so that another viewer in the project does not change what I run.

## Refinement

* **Found 2026-12-31** by a review, by reading; new with sessions-keep-each-others-state. `search.recall index=N` reads the file
  anew (`list` in `crates/pathlamp-core/src/commands/search_history.rs`), so a search made in another session in between moves the numbers. In 0.2.2
  a session kept its own list, so it is in 0.3 (P138).
* **Settled:** the index is one of the list that this session was last given by `search.history`; without one, of the list as it is now.

## Acceptance criteria

- [x] Session A lists, session B searches, A recalls index 1: A's second search as listed.
- [x] Without a listing before, the index is one of the present list.

## Execution notes

* **Crates:** pathlamp-core
* **Depends on:** nothing
* **Points:** 1. **Model:** sonnet

## Verification

* 2026-12-31: red `672ffbe35`. The session keeps the list that `search.history` last gave; its own search or recall ends it.
