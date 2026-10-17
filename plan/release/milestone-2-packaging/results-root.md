# Symbols in a results list use the right project

As a reader
I want `g d` and `g r` on a line of a results list to look in the
project I am working in
so that a viewer started outside it does not throw away the project's
index and start indexing another directory.

Moved from the backlog on 2026-10-17 (Andreas: bugs are fixed before
the release). Found while reproducing code 2's demo: a `results`
document has no file, so `sym.definition`/`sym.references` there take
the project root of the working directory (`sym.rs::default_root`);
`start_index` cancels the running job and the session keeps one root.

## Refinement

* In a `results` document, take the root from the session's last
  indexed root when there is one, else from the root of the list's
  first target, else the working directory as today.
* Which of these is the rule is decided with Andreas before dispatch.

## Acceptance criteria

- [ ] A viewer started in `/tmp` on a file of a project, after
      `sym.index` of that project and `g r` to a results list, `g d` on
      a line of the list answers from that project's index and starts
      no other index.
- [ ] Outside a results list nothing changes.

## Execution notes

* **Crates:** codeless-core (`commands/sym.rs`). Tests:
  `crates/codeless-core/tests/` or the virtual client.
* **Model:** sonnet.
* **Points:** 2.
* **Split roles:** no.
