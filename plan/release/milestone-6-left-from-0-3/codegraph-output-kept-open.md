# A program that codegraph leaves behind does not hold the answer

As a reader who asks for a definition
I want the answer within the time promised
so that a stray program does not cost me the wait.

## Refinement

* **Found 2026-12-31** by a review, seen with a stand-in: one that leaves a `sleep 20` with its output open made `pathlamp run sym.definition` take 20 s; `docs/configuration.md` promises 5 s. Older. In a viewer it is a job, which holds no key.
* **Direction:** as git-child-keeps-the-output did for git (`crates/pathlamp-core/src/commands/providers/codegraph.rs`).

## Acceptance criteria

- [ ] With such a stand-in the answer comes when codegraph has ended, or by the time limit.

## Execution notes

* **Crates:** pathlamp-core
* **Depends on:** nothing
* **Points:** 1. **Model:** sonnet
