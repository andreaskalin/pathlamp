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

* **Rule (P63, Andreas, 2026-10-18).** On a line of a `results`
  document that links to a file, take the project root of that file,
  as a document of that file would. A line with no target (a header)
  takes the session's last indexed root, else the working directory as
  today.

## Acceptance criteria

- [ ] A viewer started in `/tmp` on a file of a project, after
      `sym.index` of that project and `g r` to a results list, `g d` on
      a line of the list answers from that project's index and starts
      no other index.
- [ ] In one results list with lines from two projects, `g d` on a
      line of each answers from that line's project.
- [ ] On a results line with no target, the session's last indexed
      root is used; with none, the working directory as today.
- [ ] Outside a results list nothing changes.

## Execution notes

* **Crates:** codeless-core (`commands/sym.rs`). Tests:
  `crates/codeless-core/tests/` or the virtual client.
* **Model:** sonnet.
* **Points:** 2.
* **Split roles:** no.
