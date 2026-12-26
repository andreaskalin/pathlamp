# The symbol commands' candidate lookup is on its own

As a maintainer
I want the lookup of candidates in `sym.rs` as a module of its own
so that language servers can be added as one more source.

## Refinement

* Part of the refactoring review of 2026-12-05. The language servers
  (code 4, in 0.5) add a source of answers here.

## Acceptance criteria

- [ ] The lookup is a module with tests of its own, and the `sym` commands
      only call it.
- [ ] No behaviour changes: the suite passes unedited.

## Execution notes

* **Crates:** pathlamp-core.
* **Depends on:** nothing.
* **Model:** sonnet.
