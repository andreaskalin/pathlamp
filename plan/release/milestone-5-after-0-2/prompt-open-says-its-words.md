# `prompt.open` describes the words it takes

As the author of a script
I want the description of a command to name the values that it accepts
so that a check against it does not call a right command wrong.

## Refinement

* **Found 2026-12-26** by the tests of filter-key-asks. `prompt.open direction=backward` is what
  `docs/command-signatures.md` says and the shipped profiles use, but the schema that
  `rpc.discover` gives lists `forward` and `back`: `backward` is an alias in the code. So with
  `prev` and `next` for the finder's list (`up` and `down`).
* The contract is right: the schema is to say `backward`, and `back` may stay as an alias. Look for
  other commands whose aliases the schema hides.

* **Settled 2026-12-26, after the tests:** the schema of both commands lists every word that is accepted:
  `forward`, `backward`, `next`, `prev` and `back`. A script checks its call against the schema, so a word
  that works and is not listed is the fault itself. `up` and `down` are keys, not words of the command: they
  are refused, as before. The sweep over all commands found no other that hides a word of the contract.

## Acceptance criteria

- [ ] Every value that a shipped binding or `docs/command-signatures.md` uses is in the schema, and
      the list of aliases in `crates/pathlamp/tests/shipped_bindings.rs` is gone.
- [ ] What was accepted still is.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet (writer), sonnet (implementer).
