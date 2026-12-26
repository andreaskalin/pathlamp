# A name in an empty list is looked up in the list's project

As a reader with files of two projects open
I want `g d` in a list that found nothing to search the project I asked in
so that I do not get another project's answer.

## Refinement

* **Found 2026-12-26** by the second review of callers-list-fills-itself; older, proved on `main`. In
  project A `:sym.callers name=main` gives "no callers of main"; project B is indexed; then
  `:sym.references name=helper`, `g d` or `g r` in that list answers from B.
* `root_here` in `crates/pathlamp-core/src/commands/sym.rs`: a line with no link falls back to the
  project indexed last, not to the one the list was made for (`Open::project_of`), as
  `project_in_list` there does. The two should be one.
* **With it, the words of a list whose provider was cancelled:** an empty one says "no callers of X
  yet: an external index is still asked" when nobody asks any more
  (`crates/pathlamp-core/src/commands/sym/calls.rs`). Say that it was not answered.

## Acceptance criteria

- [ ] In a list with no entries, and on a notice line of one with entries, the four commands
      (`sym.definition`, `sym.references`, `sym.callers`, `sym.callees`) ask in the project the list
      was made for, also when another was indexed after it.
- [ ] A line that links to a file asks in the project of that file, as now.
- [ ] A list whose provider's job was cancelled does not say that it is still asked.

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100). After callers-list-fills-itself.
* **Points:** 2. **Model:** sonnet, both.
